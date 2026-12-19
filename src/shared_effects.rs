//! One effect file, one effect resource. World of Light's hand (item kind 422) plays Master
//! Hand's effect file (`effect/boss/masterhand/ef_masterhand.eff`), so a match with both hands
//! registered that file twice in the effect system, and both registrations finalized the same
//! textures inside the file when the battle's effects were cleared: the game crashed or froze
//! on the way to or out of results. A second registration of a file now shares the first one's
//! resource, and only the last slot holding it frees it.
use parking_lot::Mutex;
use skyline::hooks::{getRegionAddress, Region};

/// Effect system: registers a loaded effect file in a resource slot (system, heap, file, slot,
/// flags, extra) -> registered. The slots are the table at system +0x98.
const ENTRY_RESOURCE: usize = 0xa4d90;
const ENTRY_CODE: [u32; 8] =
    [0xd101c3ff, 0xa90267fa, 0xa9035ff8, 0xa90457f6, 0xa9054ff4, 0xa9067bfd, 0x910183fd, 0xf9404c08];
/// Effect system: finalizes and frees the resource in a slot (system, heap, slot).
const CLEAR_RESOURCE: usize = 0xa4d10;
const CLEAR_CODE: [u32; 8] =
    [0xf81d0ff5, 0xa9014ff4, 0xa9027bfd, 0x910083fd, 0xf9404c08, 0xaa0003f3, 0xf862d900, 0xb4000220];

#[derive(Clone, Copy)]
struct Slot {
    table: usize,
    slot: usize,
    resource: usize,
    file: usize,
}

static SLOTS: Mutex<Vec<Slot>> = Mutex::new(Vec::new());

/// Empties `slot` when another slot still holds its resource; true if it did. Forgets `slot`.
unsafe fn let_go_if_shared(slots: &mut Vec<Slot>, table: *mut usize, slot: usize) -> bool {
    let resource = *table.add(slot);
    let shared = resource != 0
        && slots.iter().any(|s| s.table == table as usize && s.slot != slot && s.resource == resource && *table.add(s.slot) == resource);
    slots.retain(|s| !(s.table == table as usize && s.slot == slot));
    if shared {
        *table.add(slot) = 0;
    }
    shared
}

/// The live resource of `table` registered from `file`.
unsafe fn registered(slots: &[Slot], table: *mut usize, file: usize) -> Option<usize> {
    slots
        .iter()
        .find(|s| s.table == table as usize && s.file == file && s.resource != 0 && *table.add(s.slot) == s.resource)
        .map(|s| s.resource)
}

unsafe fn table(system: usize) -> *mut usize {
    ((system + 0x98) as *const *mut usize).read()
}

#[skyline::hook(offset = ENTRY_RESOURCE)]
unsafe fn entry_resource(system: usize, heap: usize, file: usize, slot: i32, flags: u32, extra: usize) -> bool {
    let table = table(system);
    if slot < 0 || table.is_null() {
        return call_original!(system, heap, file, slot, flags, extra);
    }
    let index = slot as usize;
    let mut slots = SLOTS.lock();
    // The game frees what a slot holds before registering into it; a shared resource is not its to free.
    let_go_if_shared(&mut slots, table, index);
    if let Some(resource) = registered(&slots, table, file) {
        *table.add(index) = resource;
        slots.push(Slot { table: table as usize, slot: index, resource, file });
        crate::boss_log!("[PB][SharedEffects] slot {slot} shares the resource of file {file:#x}");
        return true;
    }
    drop(slots);
    let registered = call_original!(system, heap, file, slot, flags, extra);
    let resource = *table.add(index);
    if registered && resource != 0 {
        SLOTS.lock().push(Slot { table: table as usize, slot: index, resource, file });
    }
    registered
}

#[skyline::hook(offset = CLEAR_RESOURCE)]
unsafe fn clear_resource(system: usize, heap: usize, slot: i32) {
    let table = table(system);
    if slot >= 0 && !table.is_null() && let_go_if_shared(&mut SLOTS.lock(), table, slot as usize) {
        crate::boss_log!("[PB][SharedEffects] slot {slot} let go of a shared resource");
        return;
    }
    call_original!(system, heap, slot);
}

/// Installs only while both functions are the code this was written against (13.0.4 and 13.0.5
/// share it).
pub(crate) fn install() {
    let matches = |offset: usize, code: &[u32]| unsafe {
        let at = (getRegionAddress(Region::Text) as usize + offset) as *const u32;
        code.iter().enumerate().all(|(i, &word)| at.add(i).read() == word)
    };
    if !matches(ENTRY_RESOURCE, &ENTRY_CODE) || !matches(CLEAR_RESOURCE, &CLEAR_CODE) {
        println!("[PB][SharedEffects] effect system code differs; off");
        return;
    }
    skyline::install_hooks!(entry_resource, clear_resource);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_resource_is_freed_by_its_last_slot_only() {
        let mut table = [0usize; 4];
        let t = table.as_mut_ptr();
        let mut slots = Vec::new();
        unsafe {
            // Slot 1 registers the file; slot 2 registers it again and shares the resource.
            table[1] = 0xa0;
            slots.push(Slot { table: t as usize, slot: 1, resource: 0xa0, file: 0xf0 });
            assert_eq!(registered(&slots, t, 0xf0), Some(0xa0));
            assert_eq!(registered(&slots, t, 0xf1), None);
            table[2] = 0xa0;
            slots.push(Slot { table: t as usize, slot: 2, resource: 0xa0, file: 0xf0 });
            // The first clear only empties its slot; the last one frees.
            assert!(let_go_if_shared(&mut slots, t, 1));
            assert_eq!(table, [0, 0, 0xa0, 0]);
            assert!(!let_go_if_shared(&mut slots, t, 2));
            assert!(slots.is_empty());
        }
    }
}
