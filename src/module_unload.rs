//! Lets walks of the loaded-module list leave a fighter's code before it is unmapped. Smashline
//! (1.6.x and 2.0.x) walks that list, without a lock, from move scripts, status scripts and
//! param lookups on the main and worker threads. All-Star unloads fighters it is done with on
//! another thread, and `nn::ro::UnloadModule` unlinks the module by pointing it at itself, so a
//! walk standing on it went round it until the unmap and then read unmapped memory (smashline +
//! 0x70b0 or + 0x2cd68 in 1.6.8, after a few hundred KOs; the same on a Switch and in Ryujinx).
//! Here the unloaded module points on to the module that followed it, and the unmap waits a
//! moment so a walk on it can go on through the rest of the list. (Sending it to the list's end
//! cut those walks short: Smashline then took a fighter's vtable it hadn't found for one it had
//! moved itself and read a null pointer, smashline 2.0.1 + 0x191e0.)
use skyline::hooks::{getRegionAddress, Region};
use skyline::nn::ro;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

const UNLOAD_MODULE: &[u8] = b"_ZN2nn2ro12UnloadModuleEPNS0_6ModuleE";
/// In `UnloadModule`, the call that unmaps the module (13.0.5 SDK):
/// adrp x8, page; ldr x0, [x8, #off]; ldr x8, [x19]; ldr x2, [x8, #0x20]; ldr x8, [x0];
/// ldr x8, [x8, #0x28]; mov x1, xzr; blr x8
const UNMAP_CALL: [(u32, u32); 8] = [
    (0x9f00001f, 0x90000008),
    (0xffc003ff, 0xf9400100),
    (!0, 0xf9400268),
    (!0, 0xf9401102),
    (!0, 0xf9400008),
    (!0, 0xf9401508),
    (!0, 0xaa1f03e1),
    (!0, 0xd63f0100),
];
/// The module's `next` is already read before a walk checks it, so one check later (a few
/// system calls) it has left. The wait is on the unloading thread, not the game's.
const WALK_GRACE_NS: u64 = 10_000_000;

static ORIGINAL_UNLOAD: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_UNMAP: AtomicUsize = AtomicUsize::new(0);
/// The module being unloaded, and the one after it in the list before the unlink.
static UNLOADING: AtomicUsize = AtomicUsize::new(0);
static UNLOADING_NEXT: AtomicUsize = AtomicUsize::new(0);
static ONE_AT_A_TIME: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

unsafe extern "C" fn unload_module(module: *mut ro::Module) -> u32 {
    let original: extern "C" fn(*mut ro::Module) -> u32 = std::mem::transmute(ORIGINAL_UNLOAD.load(SeqCst));
    let _one = ONE_AT_A_TIME.lock();
    let object = (module as *const usize).read();
    UNLOADING_NEXT.store((object as *const usize).read(), SeqCst);
    UNLOADING.store(object, SeqCst);
    let result = original(module);
    UNLOADING.store(0, SeqCst);
    result
}

/// The loader call that unmaps a module, made after it is off the list.
unsafe extern "C" fn unmap(service: usize, process: u64, base: usize) -> u32 {
    let object = UNLOADING.load(SeqCst);
    let next = UNLOADING_NEXT.load(SeqCst);
    // rtld leaves an unlinked module pointing at itself; a walk on it would never leave.
    if object != 0 && next != 0 && next != object && ((object + 0x20) as *const usize).read() == base && (object as *const usize).read() == object {
        (object as *mut usize).write_volatile(next);
        skyline::nn::os::SleepThread(skyline::nn::TimeSpan { nanoseconds: WALK_GRACE_NS });
        crate::boss_log!("[PB][ModuleUnload] {base:#x} unmapped after walks could leave it");
    }
    let original: extern "C" fn(usize, u64, usize) -> u32 = std::mem::transmute(ORIGINAL_UNMAP.load(SeqCst));
    original(service, process, base)
}

/// The page an `adrp` at `pc` points to.
fn adrp_page(insn: u32, pc: usize) -> usize {
    let pages = (((insn >> 5) & 0x7ffff) << 2 | (insn >> 29) & 3) as i64;
    ((pc as i64 & !0xfff) + ((pages << 43 >> 43) << 12)) as usize
}

/// The global `UnloadModule` loads the loader's service object from, found by its unmap call.
unsafe fn service_global(function: usize) -> Option<usize> {
    let code = std::slice::from_raw_parts(function as *const u32, 0x100);
    let at = code.windows(UNMAP_CALL.len()).position(|w| UNMAP_CALL.iter().zip(w).all(|(&(mask, want), &i)| i & mask == want))?;
    Some(adrp_page(code[at], function + at * 4) + ((code[at + 1] >> 10) & 0xfff) as usize * 8)
}

/// Where the module at `base` keeps the address of its import `name` (offset from `base`), from
/// its import relocations. The slot is bound on first call, so it can't be found by its value.
/// Only a slot before the module's .bss counts.
unsafe fn import_slot(base: usize, name: &[u8]) -> Option<usize> {
    let mod0 = base + ((base + 4) as *const u32).read() as usize;
    if (mod0 as *const [u8; 4]).read() != *b"MOD0" {
        return None;
    }
    let bss = (mod0 as isize + ((mod0 + 8) as *const i32).read() as isize) as usize - base;
    let mut entry = (mod0 as isize + ((mod0 + 4) as *const i32).read() as isize) as *const [u64; 2];
    let (mut relocs, mut relocs_size, mut symbols, mut names) = (0, 0, 0, 0);
    loop {
        match entry.read() {
            [0, _] => break,
            [23, v] => relocs = v as usize, // DT_JMPREL
            [2, v] => relocs_size = v as usize, // DT_PLTRELSZ
            [6, v] => symbols = v as usize, // DT_SYMTAB
            [5, v] => names = v as usize, // DT_STRTAB
            _ => {}
        }
        entry = entry.add(1);
    }
    if relocs == 0 || symbols == 0 || names == 0 {
        return None;
    }
    let relocs = std::slice::from_raw_parts((base + relocs) as *const [u64; 3], relocs_size / 24);
    relocs.iter().find_map(|&[slot, info, _]| {
        let name_at = ((base + symbols + (info >> 32) as usize * 24) as *const u32).read() as usize;
        let symbol = std::ffi::CStr::from_ptr((base + names + name_at) as *const _);
        (symbol.to_bytes() == name && slot as usize + 8 <= bss).then_some(slot as usize)
    })
}

fn lookup(name: &[u8]) -> usize {
    let mut address = 0usize;
    unsafe { ro::LookupSymbol(&mut address, name.as_ptr()) };
    address
}

pub fn install() {
    unsafe {
        let text = getRegionAddress(Region::Text) as usize;
        let code_end = getRegionAddress(Region::Rodata) as usize - text;
        // The SDK's own address: naming the function here would give this plugin's import stub.
        let unload = lookup(&[UNLOAD_MODULE, b"\0"].concat());
        // Import slots sit after the code. (ozone has no Bss region; the bound is from MOD0.)
        let slot = import_slot(text, UNLOAD_MODULE).filter(|&s| code_end <= s);
        let service = (unload != 0).then(|| service_global(unload)).flatten().map(|g| (g as *const usize).read());
        let (Some(slot), Some(service)) = (slot, service.filter(|&s| s != 0)) else {
            println!("[PB][ModuleUnload] SDK not as expected (slot {slot:?}, service {service:?}); unloads unchanged");
            return;
        };
        let unmap_fn = ((service as *const usize).read() + 0x28) as *const usize;
        let mut original = std::ptr::null_mut();
        skyline::hooks::A64HookFunction(unmap_fn.read() as _, unmap as _, &mut original);
        if original.is_null() {
            println!("[PB][ModuleUnload] unmap hook failed; unloads unchanged");
            return;
        }
        ORIGINAL_UNMAP.store(original as usize, SeqCst);
        ORIGINAL_UNLOAD.store(unload, SeqCst);
        if skyline::patching::Patch::in_text(slot).data(unload_module as *const () as u64).is_err() {
            println!("[PB][ModuleUnload] import slot not writable; unloads unchanged");
            return;
        }
        crate::boss_log!("[PB][ModuleUnload] UnloadModule slot {slot:#x}, unmap {:#x}", unmap_fn.read());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_an_import_slot_by_name() {
        // A module: MOD0 at 0x10, its dynamic table at 0x20, two import relocations at 0x80,
        // three symbols at 0xb0 and their names at 0x100.
        let mut m = vec![0u8; 0x140];
        let put = |m: &mut Vec<u8>, at: usize, v: &[u8]| m[at..at + v.len()].copy_from_slice(v);
        put(&mut m, 4, &0x10u32.to_le_bytes());
        put(&mut m, 0x10, b"MOD0");
        put(&mut m, 0x14, &0x10i32.to_le_bytes());
        put(&mut m, 0x18, &0x5f0i32.to_le_bytes()); // .bss at 0x600
        for (i, (tag, v)) in [(23u64, 0x80u64), (2, 48), (6, 0xb0), (5, 0x100), (0, 0)].iter().enumerate() {
            put(&mut m, 0x20 + i * 16, &tag.to_le_bytes());
            put(&mut m, 0x28 + i * 16, &v.to_le_bytes());
        }
        for (i, (slot, sym)) in [(0x500u64, 1u64), (0x508, 2)].iter().enumerate() {
            put(&mut m, 0x80 + i * 24, &slot.to_le_bytes());
            put(&mut m, 0x88 + i * 24, &(sym << 32 | 1026).to_le_bytes());
        }
        put(&mut m, 0xb0 + 24, &1u32.to_le_bytes());
        put(&mut m, 0xb0 + 48, &6u32.to_le_bytes());
        put(&mut m, 0x100, b"\0open\0close\0");
        let base = m.as_ptr() as usize;
        unsafe {
            assert_eq!(import_slot(base, b"close"), Some(0x508));
            assert_eq!(import_slot(base, b"open"), Some(0x500));
            assert_eq!(import_slot(base, b"read"), None);
        }
        m[0x18..0x1c].copy_from_slice(&0x4f8i32.to_le_bytes()); // .bss at 0x508
        let base = m.as_ptr() as usize;
        unsafe {
            assert_eq!(import_slot(base, b"open"), Some(0x500));
            assert_eq!(import_slot(base, b"close"), None);
        }
    }

    #[test]
    fn finds_the_service_global_from_the_13_0_5_unmap_call() {
        // nn::ro::UnloadModule + 0x140 on 13.0.5 (at 0x103c59e0 in that run), behind other code.
        let mut code = vec![0xd503201fu32; 0x100];
        let call = [0xb0004c28, 0xf9464d00, 0xf9400268, 0xf9401102, 0xf9400008, 0xf9401508, 0xaa1f03e1, 0xd63f0100];
        code[0x50..0x58].copy_from_slice(&call);
        let function = code.as_ptr() as usize;
        let page = adrp_page(call[0], function + 0x140);
        assert_eq!(adrp_page(call[0], 0x103c59e0), 0x10d4a000);
        assert_eq!(unsafe { service_global(function) }, Some(page + 0xc98));
        code[0x55] = 0;
        assert_eq!(unsafe { service_global(code.as_ptr() as usize) }, None);
    }
}
