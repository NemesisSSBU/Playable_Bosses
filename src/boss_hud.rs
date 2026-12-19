//! The fighter thread publishes numbers only. The UI thread owns all layout access.
use crate::{boss_helpers, config::CONFIG, MAX_FIGHTERS};
use smash::app::{
    lua_bind::{FighterEntry, FighterManager},
    BattleObjectModuleAccessor as Host, FighterUtil,
};
use smash::lua2cpp::L2CFighterCommon;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

const NONE: u32 = u32::MAX;
static ENABLED: AtomicBool = AtomicBool::new(false);
static HEALTH: [AtomicU64; MAX_FIGHTERS] = [const { AtomicU64::new(u64::MAX) }; MAX_FIGHTERS];
// Max HP in tenths, by HUD slot, published alongside HEALTH for the colour.
static CAP: [AtomicU32; MAX_FIGHTERS] = [const { AtomicU32::new(0) }; MAX_FIGHTERS];

fn pack(owner: u32, value: u32) -> u64 {
    ((owner as u64) << 32) | value as u64
}

fn publish(slot: &AtomicU64, owner: u32, value: u32) {
    let _ = slot.fetch_update(Relaxed, Relaxed, |old| {
        (old >> 32 == owner as u64).then_some(pack(owner, value))
    });
}

fn slot_health(health: &[AtomicU64; 8], slot: usize) -> u32 {
    health
        .iter()
        .map(|h| h.load(Relaxed) as u32)
        .find(|&v| v != NONE && v >> 16 == slot as u32)
        .map_or(NONE, |v| v & 0xffff)
}

// Values are stored in tenths. A living boss must never display zero, and a
// custom four-digit pool must not silently saturate the native three-digit art.
fn health_tenths(cap: f32, damage: f32) -> Option<u32> {
    if !cap.is_finite() || !(0.0 < cap && cap <= 999.0) || !damage.is_finite() {
        return None;
    }
    Some(((cap - damage.max(0.0)).max(0.0) * 10.0).ceil() as u32)
}

pub(super) fn start_entry(entry: usize, owner: u32) {
    if let Some(slot) = HEALTH.get(entry) {
        slot.store(pack(owner, NONE), Relaxed);
    }
}

pub(super) fn clear_entry(entry: usize) {
    if let Some(slot) = HEALTH.get(entry) {
        let _ = slot.fetch_or(NONE as u64, Relaxed);
    }
}

pub(super) unsafe extern "C" fn fighter_end(fighter: &mut L2CFighterCommon) {
    let host = fighter.module_accessor;
    if !host.is_null() {
        if let Some(slot) = HEALTH.get(boss_helpers::entry_id(host)) {
            publish(slot, (*host).battle_object_id, NONE);
        }
    }
}

pub(super) unsafe fn tracked_cap(
    ids: *const [u32; 8],
    entry: usize,
    kind: i32,
    cap: f32,
) -> Option<f32> {
    boss_helpers::tracked_item_by_kind(ids, entry, kind).map(|(id, item)| {
        crate::boss_bar::seen(entry, id, item, kind);
        cap
    })
}

pub(super) struct Frame {
    slot: Option<usize>,
    owner: u32,
    value: u32,
}

impl Frame {
    pub(super) unsafe fn new(host: *mut Host) -> Self {
        let active = (ENABLED.load(Relaxed) || crate::boss_bar::armed()) && !host.is_null();
        Self {
            slot: active
                .then(|| boss_helpers::entry_id(host))
                .filter(|&e| e < MAX_FIGHTERS),
            owner: if active { (*host).battle_object_id } else { 0 },
            value: NONE,
        }
    }

    /// The match is over and its boss frames no longer run: the last number stays up.
    pub(super) fn keep(&mut self) {
        self.slot = None;
    }

    pub(super) unsafe fn observe(&mut self, host: *mut Host, cap: Option<f32>, damage: f32) {
        if let Some(e) = self.slot.filter(|_| !FighterUtil::is_hp_mode(host)) {
            let Some((cap, hp)) =
                cap.and_then(|cap| Some((cap, health_tenths(cap, damage)?)))
            else {
                return;
            };
            let manager = boss_helpers::fighter_manager();
            if manager.is_null() {
                return;
            }
            let entry_id = smash::app::FighterEntryID(e as i32);
            let no = FighterManager::get_entry_no(manager, entry_id) as u32;
            if no >= MAX_FIGHTERS as u32 {
                return;
            }
            self.value = (no << 16) | hp;
            CAP[no as usize].store((cap * 10.0) as u32, Relaxed);
            // Pause -> Retry can replace the host without a matching on_start.
            // Only the fighter actually occupying the entry can take it back.
            let slot = &HEALTH[e];
            let old = slot.load(Relaxed);
            if old >> 32 != self.owner as u64 {
                let entry = FighterManager::get_fighter_entry(
                    manager,
                    smash::app::FighterEntryID(e as i32),
                ) as *mut smash::app::FighterEntry;
                if !entry.is_null() && FighterEntry::current_fighter_id(entry) == self.owner as u64
                {
                    let _ =
                        slot.compare_exchange(old, pack(self.owner, self.value), Relaxed, Relaxed);
                }
            }
        }
    }

    pub(super) unsafe fn observe_mario(&mut self, host: *mut Host, stage: i32) {
        let Some(e) = self.slot else { return };
        if boss_helpers::is_boss_nonbattle_stage(stage)
            || boss_helpers::is_classic_staffroll_stage(stage)
            || stage == boss_helpers::STAGE_ID_RESULT
            || !boss_helpers::is_hidden_host(host)
        {
            return;
        }
        let o = &CONFIG.options;
        let cap = crate::mastercrazy::hud_cap(e, o)
            .or_else(|| crate::playable_masterhand::hud_cap(e, o))
            .or_else(|| crate::galleom::hud_cap(e, o))
            .or_else(|| crate::marx::hud_cap(e, o))
            .or_else(|| crate::ganon::hud_cap(e, o))
            .or_else(|| crate::dracula::hud_cap(e, o))
            .or_else(|| crate::rathalos::hud_cap(e, o))
            .or_else(|| crate::galeem::hud_cap(e, o))
            .or_else(|| crate::dharkon::hud_cap(e, o));
        boss_helpers::sudden_death(e, host, cap);
        let damage = crate::boss_bar::observe(host, e, cap);
        if ENABLED.load(Relaxed) {
            self.observe(host, cap, damage);
        }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        if let Some(e) = self.slot {
            publish(&HEALTH[e], self.owner, self.value);
        }
    }
}

// 13.0.4 and .5: the last instruction in the per-slot update loop, after
// the stock damage/heal animation callbacks. Layouts and panes are never
// dereferenced outside this callback or retained across layout rebuilds.
const SLOT_END: usize = 0x139e0cc;
const LAYOUT_READY: usize = 0x139b79c;
const WRITE_DIGITS: usize = 0x1b7cab0;
// Where the three native readout updates (per frame, and two resets) have just
// looked up the number's base colour from the damage gradient: w0 holds the
// packed RGBA, and the paired register holds the HUD slot. The hit flash is
// blended on top afterwards, so replacing w0 keeps it.
const BASE_COLOUR: [(usize, usize); 3] = [(0x141c2d4, 21), (0x141c820, 23), (0x141ce0c, 23)];
const SIGNATURE: &[(usize, u32)] = &[
    (LAYOUT_READY - 4, 0x941f373a),
    (LAYOUT_READY, 0xf94006e8),
    (0x139d8b8, 0xf9400768),
    (0x139d8bc, 0xf9400508),
    (0x139d8c0, 0xf9400108),
    (SLOT_END - 4, 0xb5ffff74),
    (SLOT_END, 0x910b439c),
    (SLOT_END + 8, 0x54ffc721),
    (WRITE_DIGITS, 0x6dbc2beb),
    (0x1b7cac4, 0x1e380008),
    (0x1b7cb94, 0x5281b209),
    (0x1b6cf54, 0xf9013909),
    (0x1b6cfbc, 0xf9014109),
    (0x1b6d008, 0xf9400668),
    (0x1b6d00c, 0xf9403d00),
    (0x1b6d024, 0xf9413a80),
    (0x1b6d048, 0xf9414280),
    (0x1395e2c, 0xbd41490a),
    (0x141bfd8, 0x2a0003f5),
    (0x141c2d0, 0x947bd474),
    (0x141c2d4, 0x12001c08),
    (0x141c7fc, 0x2a0003f7),
    (0x141c81c, 0x947bd321),
    (0x141c820, 0x12001c08),
    (0x141cde8, 0x2a0003f7),
    (0x141ce08, 0x947bd1a6),
    (0x141ce0c, 0x12001c08),
];

#[derive(Clone, Copy, Default)]
struct Units {
    percent: usize,
}
// Only accessed by the game's HUD update/initialization thread.
static mut UNDO: [Option<Units>; 8] = [None; 8];

unsafe fn ptr(base: *const u8, offset: usize) -> Option<*mut u8> {
    if base.is_null() {
        return None;
    }
    let p = base.add(offset).cast::<*mut u8>().read();
    (!p.is_null()).then_some(p)
}

type LookupUnit = unsafe extern "C" fn(*mut u8, *const u8, u32) -> *const u8;
type SetUnit = unsafe extern "C" fn(*mut u8, *const u8);
static LABEL_API: std::sync::OnceLock<(LookupUnit, SetUnit)> = std::sync::OnceLock::new();

// Resolve the two native calls shared by both localized unit labels. Do not
// assume that the callees have the same address on both game versions.
unsafe fn shared_call(text: usize, len: usize, a: usize, b: usize) -> Option<usize> {
    let decode = |off: usize| {
        let ins = *((text + off) as *const u32);
        if ins >> 26 != 0x25 {
            return None;
        }
        let displacement = ((ins << 6) as i32 >> 4) as isize;
        let target = off.checked_add_signed(displacement)?;
        (target < len).then_some(text + target)
    };
    let target = decode(a)?;
    (decode(b)? == target).then_some(target)
}

unsafe extern "C" fn reset_layout(_: &skyline::hooks::InlineCtx) {
    UNDO = [None; 8];
}

/// Packed RGBA (red in the low byte) for a boss with `frac` of its HP left.
/// The game's own damage colours, but spread over the HP fraction: white down
/// to half, then orange, red, and its 170%+ dark red at zero.
fn health_colour(frac: f32) -> u32 {
    const STOPS: [(f32, [f32; 3]); 5] = [
        (0.5, [255., 255., 255.]),
        (0.35, [255., 155., 0.]),
        (0.2, [255., 80., 0.]),
        (0.1, [255., 0., 0.]),
        (0.0, [102., 0., 8.]),
    ];
    let frac = if frac.is_finite() { frac.clamp(0.0, 1.0) } else { 1.0 };
    let i = STOPS.iter().position(|s| frac >= s.0).unwrap_or(STOPS.len() - 1);
    let rgb = if i == 0 {
        STOPS[0].1
    } else {
        let ((hi, a), (lo, b)) = (STOPS[i - 1], STOPS[i]);
        let t = (frac - lo) / (hi - lo);
        [0, 1, 2].map(|c| b[c] + (a[c] - b[c]) * t)
    };
    0xff00_0000 | rgb.iter().rev().fold(0, |acc, &c| (acc << 8) | c.round() as u32)
}

unsafe fn recolour(ctx: &mut skyline::hooks::InlineCtx, slot_reg: usize) {
    let slot = ctx.registers[slot_reg].w() as usize;
    if slot >= MAX_FIGHTERS {
        return;
    }
    let (hp, cap) = (slot_health(&HEALTH, slot), CAP[slot].load(Relaxed));
    if hp != NONE && cap != 0 {
        ctx.registers[0].set_x(health_colour(hp as f32 / cap as f32) as u64);
    }
}

unsafe extern "C" fn colour_w21(ctx: &mut skyline::hooks::InlineCtx) {
    recolour(ctx, 21)
}

unsafe extern "C" fn colour_w23(ctx: &mut skyline::hooks::InlineCtx) {
    recolour(ctx, 23)
}

unsafe extern "C" fn after_slot(ctx: &skyline::hooks::InlineCtx) {
    let draw =
        (skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize) + WRITE_DIGITS;
    let draw: unsafe extern "C" fn(*mut u8, i32, f32) = std::mem::transmute(draw);
    update_slot(
        ctx.registers[28].x() as *mut u8,
        ctx.registers[24].x() as *mut u8,
        &HEALTH,
        &mut *(&raw mut UNDO),
        |slots, wrapper, hp| {
            let Some(db) = ptr(slots, 8).and_then(|p| ptr(p, 0x78)) else {
                return false;
            };
            let Some(&(lookup, set)) = LABEL_API.get() else {
                return false;
            };
            let key: &[u8] = if hp {
                b"info_melee_num_hp\0"
            } else {
                b"info_melee_num_p\0"
            };
            let label = lookup(db, key.as_ptr(), 0);
            if label.is_null() {
                return false;
            }
            set(wrapper, label);
            true
        },
        |layout, slot, value| draw(layout, slot, value),
    );
}

unsafe fn update_slot(
    state: *mut u8,
    layout: *mut u8,
    health: &[AtomicU64; 8],
    undo: &mut [Option<Units>; 8],
    change_unit: impl FnOnce(*mut u8, *mut u8, bool) -> bool,
    draw: impl FnOnce(*mut u8, i32, f32),
) {
    if state.is_null() || layout.is_null() || *state.add(4) == 0 {
        return;
    }
    let slot = state.cast::<i32>().read() as usize;
    if slot >= MAX_FIGHTERS {
        return;
    }
    let hp = slot_health(health, slot);
    if hp == NONE && undo[slot].is_none() {
        return;
    }
    let Some(slots) = ptr(layout, 0x80) else {
        return;
    };
    let widgets = slots.add(slot * 0xd90);
    let Some(wrapper) = ptr(widgets, 0x270) else {
        return;
    };
    let Some(p) = ptr(wrapper, 0) else {
        return;
    };
    if [0x418, 0x518, 0x528, 0x538, 0x548]
        .iter()
        .any(|&off| ptr(widgets, off).is_none())
    {
        return;
    }
    let saved = undo[slot].take().filter(|s| s.percent == p as usize);
    let value = if hp != NONE {
        // The HP pane's parent is hidden in Stock. Use the visible textbox
        // rather than toggling a child of an invisible pane.
        if saved.is_none() && !change_unit(slots, wrapper, true) {
            return;
        }
        undo[slot] = Some(Units {
            percent: p as usize,
        });
        // Native splits the fraction with truncation, so avoid e.g. 62.3 -> 62.2.
        (hp as f32 + 0.001) / 10.0
    } else {
        let Some(s) = saved else { return };
        if !change_unit(slots, wrapper, false) {
            undo[slot] = Some(s);
            return;
        }
        // Same native display value the game uses when mirroring this slot.
        let Some(records) = ptr(state, 0x10).and_then(|v| ptr(v, 0x28)) else {
            return;
        };
        records.add(slot * 0x6e0 + 0x148).cast::<f32>().read()
    };
    if value.is_finite() {
        draw(layout, slot as i32, value);
    }
}

pub(super) fn install() {
    if !CONFIG.options.boss_hp_hud.unwrap_or(true)
        || !matches!(*crate::selection::TITLE_VERSION, (13, 0, 4 | 5))
    {
        return;
    }
    unsafe {
        use skyline::hooks::{getRegionAddress, A64InlineHook, Region};
        let text = getRegionAddress(Region::Text) as usize;
        let end = getRegionAddress(Region::Rodata) as usize;
        if !SIGNATURE.iter().all(|&(off, word)| {
            off + 4 <= end.saturating_sub(text) && ((text + off) as *const u32).read() == word
        }) {
            println!("[PB][BossHP] native HUD mismatch; keeping original display");
            return;
        }
        let len = end - text;
        let (Some(lookup), Some(set)) = (
            shared_call(text, len, 0x1b6d01c, 0x1b6d040),
            shared_call(text, len, 0x1b6d028, 0x1b6d04c),
        ) else {
            return;
        };
        let _ = LABEL_API.set((
            std::mem::transmute::<usize, LookupUnit>(lookup),
            std::mem::transmute::<usize, SetUnit>(set),
        ));
        A64InlineHook((text + LAYOUT_READY) as _, reset_layout as _);
        A64InlineHook((text + SLOT_END) as _, after_slot as _);
        for (off, reg) in BASE_COLOUR {
            let hook = if reg == 21 { colour_w21 as usize } else { colour_w23 as usize };
            A64InlineHook((text + off) as _, hook as _);
        }
        ENABLED.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_colour_stays_white_until_half_then_reddens() {
        use super::health_colour;
        assert_eq!(health_colour(1.0), 0xffff_ffff);
        assert_eq!(health_colour(0.5), 0xffff_ffff);
        assert_eq!(health_colour(0.35), 0xff00_9bff);
        assert_eq!(health_colour(0.1), 0xff00_00ff);
        assert_eq!(health_colour(0.0), 0xff08_0066);
        assert_eq!(health_colour(f32::NAN), 0xffff_ffff);
        // Green fades as HP drops, and stays full red until the last tenth.
        let g = |f: f32| (health_colour(f) >> 8) & 0xff;
        assert!(g(0.45) > g(0.35) && g(0.35) > g(0.25) && g(0.25) > g(0.15) && g(0.15) > g(0.1));
        assert!((10..=100).all(|i| health_colour(i as f32 / 100.0) & 0xff == 0xff));
    }

    #[test]
    fn reads_remaining_health_not_damage_or_max_hp() {
        assert_eq!(health_tenths(700.0, 11.0), Some(6890));
        assert_eq!(health_tenths(400.0, 399.98), Some(1));
        assert_eq!(health_tenths(400.0, 600.0), Some(0));
        assert_eq!(health_tenths(400.0, -2.0), Some(4000));
        assert_eq!(health_tenths(160.0, 160.0), Some(0));
        assert_eq!(health_tenths(500.0, 0.0), Some(5000));
        for cap in [0.0, -1.0, f32::INFINITY, f32::NAN, 60_000.0] {
            assert_eq!(health_tenths(cap, 11.0), None);
        }
        assert_eq!(health_tenths(700.0, f32::NAN), None);
    }

    #[test]
    fn previous_fighter_cannot_republish_or_clear_its_replacement() {
        let slot = AtomicU64::new(pack(7, 5123));
        slot.store(pack(19, NONE), Relaxed);
        publish(&slot, 19, 4000);
        publish(&slot, 7, 0);
        publish(&slot, 7, NONE);
        assert_eq!(slot.load(Relaxed), pack(19, 4000));
    }

    // Aligned mock layout memory; the callback is identical to the one in game.
    // Only the native text and digit setters are substituted.
    #[test]
    fn mapped_boss_slots_replace_only_their_own_readout_then_restore() {
        let mut blocks: Vec<Box<[usize]>> = (0..13).map(|_| vec![0usize; 0x800].into()).collect();
        let b: Vec<_> = blocks
            .iter_mut()
            .map(|block| block.as_mut_ptr().cast::<u8>())
            .collect();
        let health = std::array::from_fn(|_| AtomicU64::new(u64::MAX));
        let mut undo = [None; 8];
        unsafe {
            let link = |base: *mut u8, off, dest| base.add(off).cast::<*mut u8>().write(dest);
            link(b[4], 0x80, b[5]);
            let state = b[6];
            *state.add(4) = 1;
            link(state, 0x10, b[7]);
            link(b[7], 0x28, b[8]);
            let mut renders = Vec::new();
            let mut labels = Vec::new();
            for (slot, entry, value) in [(0, 5, 6890), (1, 3, 2971), (2, 7, NONE)] {
                let widget = b[5].add(slot * 0xd90);
                for off in [0x418, 0x518, 0x528, 0x538, 0x548] {
                    link(widget, off, b[0]);
                }
                let p = b[9].add(slot * 0x80);
                let h = b[10].add(slot * 0x80);
                let wp = b[11].add(slot * 8);
                let wh = b[12].add(slot * 8);
                link(widget, 0x270, wp);
                link(wp, 0, p);
                link(widget, 0x280, wh);
                link(wh, 0, h);
                *p.add(0x58) = 0x11;
                *h.add(0x58) = 0x20;
                health[entry].store(pack(entry as u32, value | (slot as u32) << 16), Relaxed);
                state.cast::<i32>().write(slot as i32);
                update_slot(
                    state,
                    b[4],
                    &health,
                    &mut undo,
                    |_, w, hp| {
                        assert_eq!(w, wp);
                        labels.push((slot, hp));
                        true
                    },
                    |_, i, v| renders.push((i, (v * 10.0) as u32)),
                );
                assert_eq!((*p.add(0x58), *h.add(0x58)), (0x11, 0x20));
            }
            assert_eq!(renders, [(0, 6890), (1, 2971)]);
            assert_eq!(labels, [(0, true), (1, true)]);
            state.cast::<i32>().write(0);
            health[5].store(pack(99, NONE), Relaxed);
            b[8].add(0x148).cast::<f32>().write(54.125);
            update_slot(
                state,
                b[4],
                &health,
                &mut undo,
                |_, _, hp| {
                    assert!(!hp);
                    true
                },
                |_, i, v| assert_eq!((i, v), (0, 54.125)),
            );
            assert_eq!((*b[9].add(0x58), *b[10].add(0x58)), (0x11, 0x20));
            assert!(undo[0].is_none());
            assert!(undo[1].is_some());
            health[5].store(pack(100, 3000), Relaxed);
            update_slot(
                state,
                b[4],
                &health,
                &mut undo,
                |_, _, hp| {
                    assert!(hp);
                    true
                },
                |_, i, v| {
                    assert_eq!((i, (v * 10.0) as u32), (0, 3000));
                },
            );
            undo = [None; 8]; // Retry reinitializes even a reused layout address.
            update_slot(
                state,
                b[4],
                &health,
                &mut undo,
                |_, _, hp| {
                    assert!(hp);
                    true
                },
                |_, _, _| {},
            );
            undo = [None; 8];
            link(b[5], 0x270, std::ptr::null_mut());
            update_slot(
                state,
                b[4],
                &health,
                &mut undo,
                |_, _, _| panic!(),
                |_, _, _| panic!("missing visible unit pane"),
            );
            assert_eq!(*b[9].add(0x58), 0x11);
            assert!(undo[0].is_none());
        }
    }
}
