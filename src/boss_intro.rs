//! CINEMATIC_BOSS_ENTRY: hold Ready/GO while the bosses play their whole entry,
//! with the featured boss's own entry camera, as in the game's boss battles.
//! The game's boss-battle start does the same: it plays the boss kind's entry
//! camera (START_ENTRY_CAMERA), waits for it (ENTRY_CAMERA_DONE), goes back to
//! the battle camera (MELEE_CAMERA), then counts down. 13.0.5 offsets only.
use crate::config::CONFIG;
use skyline::hooks::{getRegionAddress, A64InlineHook, InlineCtx, Region};
use smash::app::{lua_bind::*, sv_battle_object};
use smash::lib::lua_const::*;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

// The normal battle's Ready/GO sequence: set up once a battle, then each frame.
const SEQ_INIT: usize = 0x156bb00;
const SEQ_UPDATE: usize = 0x156be30;
// Its vtable (init at +0x28, update at +0x30). Boss battles and some other modes count
// down with their own variants, which call SEQ_INIT too but never SEQ_UPDATE.
const SEQ_VTABLE: usize = 0x5070528;
const START_ENTRY_CAMERA: usize = 0x4eb940;
const ENTRY_CAMERA_DONE: usize = 0x4ec3b0;
const MELEE_CAMERA: usize = 0x4ec510;
const SET_ANIM_FRAME: usize = 0x3674f00;
// Camera controller singleton: its active camera at +0x130, that camera's animation at +0x60.
const CAMERA_CONTROLLER: usize = 0x52b8f00;
// Boss manager singleton; its data (+8) holds the battle's boss kind and variation at +0x128.
const BOSS_MANAGER: usize = 0x52b8ef8;
const SIGNATURE: [(usize, u32); 6] = [
    (SEQ_INIT, 0xd10143ff),
    (SEQ_UPDATE, 0xd10543ff),
    (START_ENTRY_CAMERA, 0xd10283ff),
    (ENTRY_CAMERA_DONE, 0xfc1d0fe8),
    (MELEE_CAMERA, 0xd10183ff),
    (SET_ANIM_FRAME, 0xfc1c0fe8),
];

/// Frames to wait for a boss to start its entry before the countdown goes ahead without one.
const GRACE: u32 = 5;
/// Longest hold, in case an entry never ends.
const LIMIT: u32 = 60 * 20;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
// 0 = countdown runs, 1 = waiting for a boss's entry, 2 = holding for the entries.
static PHASE: AtomicU32 = AtomicU32::new(0);
// This battle counts down with the normal Ready/GO, so it can wait for full-length entries.
static OURS: AtomicBool = AtomicBool::new(true);
static FRAMES: AtomicU32 = AtomicU32::new(0);
// We put up the boss camera; the manager's boss kind/variation before we set them.
static CAMERA: AtomicBool = AtomicBool::new(false);
static SAVED_KIND: AtomicU64 = AtomicU64::new(0);
// Each boss item's first motion in its entry status (sequence thread only).
static mut FIRST_MOTION: std::collections::BTreeMap<u32, u64> = std::collections::BTreeMap::new();

fn at(off: usize) -> usize {
    BASE.load(Relaxed) + off
}

/// Bosses whose entry the camera follows, most wanted first. Galeem and Dharkon
/// start their entry at GO, so they never hold the countdown.
fn featured_order() -> [i32; 7] {
    [
        *ITEM_KIND_DRACULA,
        *ITEM_KIND_GANONBOSS,
        *ITEM_KIND_LIOLEUSBOSS,
        *ITEM_KIND_GALLEOM,
        *ITEM_KIND_MARX,
        *ITEM_KIND_MASTERHAND,
        *ITEM_KIND_CRAZYHAND,
    ]
}

/// The boss the camera follows: the first of `order` among `bosses`.
fn featured(bosses: &[(u32, i32)], order: &[i32]) -> Option<(u32, i32)> {
    bosses.iter().copied().min_by_key(|(_, kind)| order.iter().position(|k| k == kind))
}

/// Entry speed for a boss's entry: full length while this battle's countdown waits for it.
/// A boss that respawns after GO enters through the same status, and keeps the quick entry.
pub(crate) fn entry_rate(fast: f32) -> f32 {
    let before_go = unsafe { !smash::app::sv_information::is_ready_go() };
    if ARMED.load(Relaxed) && OURS.load(Relaxed) && before_go { 1.0 } else { fast }
}

/// Every boss item that is playing its entry: (object id, kind).
unsafe fn entering() -> Vec<(u32, i32)> {
    let manager = crate::boss_helpers::item_manager();
    let mut out = Vec::new();
    if manager.is_null() {
        return out;
    }
    let order = featured_order();
    for i in 0..ItemManager::get_num_of_active_item_all(manager).min(256) {
        let item = ItemManager::get_active_item(manager, i) as *mut smash::app::Item;
        if item.is_null() {
            continue;
        }
        let id = Item::get_battle_object_id(item) as u32;
        if id == 0 || !sv_battle_object::is_active(id) {
            continue;
        }
        let boma = sv_battle_object::module_accessor(id);
        let kind = smash::app::utility::get_kind(&mut *boma);
        if !order.contains(&kind) {
            continue;
        }
        let status = StatusModule::status_kind(boma);
        let motion = MotionModule::motion_kind(boma);
        let entry2 = motion == smash::hash40("entry2");
        if status != *ITEM_STATUS_KIND_ENTRY && !entry2 {
            continue;
        }
        // The entry status keeps the boss in it after its entry motion (until the battle starts):
        // the entry is over once the first motion seen in it ends or changes.
        let first = *(*&raw mut FIRST_MOTION).entry(id).or_insert(motion);
        // First seen after its entry motion already ended: nothing left to wait for.
        if first == smash::hash40("wait") {
            continue;
        }
        let (frame, end) = (MotionModule::frame(boma), MotionModule::end_frame(boma));
        if FRAMES.load(Relaxed) % 60 == 1 {
            crate::boss_log!("[PB][Intro] item {id:#x} kind {kind} status {status} motion {motion:#x} frame {frame:.1}/{end:.1}");
        }
        if (motion == first || entry2) && frame < end - 1.0 {
            out.push((id, kind));
        }
    }
    out
}

unsafe fn manager_data() -> usize {
    let manager = (at(BOSS_MANAGER) as *const usize).read();
    if manager == 0 { 0 } else { ((manager + 8) as *const usize).read() }
}

unsafe fn start_camera(kind: i32, frame: f32) {
    let data = manager_data();
    if data == 0 {
        crate::boss_log!("[PB][Intro] no boss manager; entry plays without its camera");
        return;
    }
    let slot = (data + 0x128) as *mut u64;
    SAVED_KIND.store(slot.read(), Relaxed);
    crate::boss_log!("[PB][Intro] manager kind/variation was {:#x}; camera for kind {kind}", slot.read());
    slot.write(kind as u32 as u64);
    let start: unsafe extern "C" fn() = std::mem::transmute(at(START_ENTRY_CAMERA));
    start();
    CAMERA.store(true, Relaxed);
    // The entry began before the countdown's first frame: start the camera where the boss already is.
    let holder = (at(CAMERA_CONTROLLER) as *const usize).read();
    let controller = if holder == 0 { 0 } else { (holder as *const usize).read() };
    let camera = if controller == 0 { 0 } else { ((controller + 0x130) as *const usize).read() };
    let anim = if camera == 0 { 0 } else { ((camera + 0x60) as *const usize).read() };
    if anim != 0 {
        let set_frame: unsafe extern "C" fn(usize, f32) = std::mem::transmute(at(SET_ANIM_FRAME));
        set_frame(anim, frame);
    }
    crate::boss_log!("[PB][Intro] boss camera animation {anim:#x} from frame {frame:.1}");
}

unsafe fn camera_done() -> bool {
    let done: unsafe extern "C" fn() -> bool = std::mem::transmute(at(ENTRY_CAMERA_DONE));
    done()
}

unsafe fn end_camera() {
    if !CAMERA.swap(false, Relaxed) {
        return;
    }
    let melee: unsafe extern "C" fn() = std::mem::transmute(at(MELEE_CAMERA));
    melee();
    let data = manager_data();
    if data != 0 {
        ((data + 0x128) as *mut u64).write(SAVED_KIND.load(Relaxed));
    }
}

/// True while the countdown must wait.
unsafe fn hold() -> bool {
    let phase = PHASE.load(Relaxed);
    if phase == 0 {
        return false;
    }
    let frames = FRAMES.fetch_add(1, Relaxed) + 1;
    let bosses = entering();
    if phase == 1 {
        let Some((id, kind)) = featured(&bosses, &featured_order()) else {
            if frames > GRACE {
                crate::boss_log!("[PB][Intro] no boss entry after {frames} frames; countdown goes on");
                PHASE.store(0, Relaxed);
                return false;
            }
            return true;
        };
        crate::boss_log!("[PB][Intro] frame {frames}: featuring item {id:#x} kind {kind} of {}", bosses.len());
        start_camera(kind, MotionModule::frame(sv_battle_object::module_accessor(id)));
        PHASE.store(2, Relaxed);
        return true;
    }
    let camera = !CAMERA.load(Relaxed) || camera_done();
    if (!bosses.is_empty() || !camera) && frames < LIMIT {
        return true;
    }
    crate::boss_log!("[PB][Intro] released at frame {frames} (entries left {}, camera done {camera})", bosses.len());
    end_camera();
    PHASE.store(0, Relaxed);
    false
}

unsafe extern "C" fn seq_init(ctx: &mut InlineCtx) {
    let ours = (ctx.registers[0].x() as *const usize).read() == at(SEQ_VTABLE);
    OURS.store(ours, Relaxed);
    PHASE.store(ours as u32, Relaxed);
    crate::boss_log!("[PB][Intro] countdown set up; normal Ready/GO: {ours}");
    FRAMES.store(0, Relaxed);
    CAMERA.store(false, Relaxed);
    (*&raw mut FIRST_MOTION).clear();
}

#[skyline::hook(offset = SEQ_UPDATE)]
unsafe fn seq_update(this: usize) {
    if !hold() {
        call_original!(this);
    }
}

pub(super) fn install() {
    if !CONFIG.options.cinematic_boss_entry.unwrap_or(false) {
        return;
    }
    if *crate::selection::TITLE_VERSION != (13, 0, 5) {
        println!("[PB][Intro] CINEMATIC_BOSS_ENTRY needs game version 13.0.5; off");
        return;
    }
    unsafe {
        let text = getRegionAddress(Region::Text) as usize;
        let vtable = |slot: usize| ((text + SEQ_VTABLE + slot * 8) as *const usize).read();
        if !SIGNATURE.iter().all(|&(off, word)| ((text + off) as *const u32).read() == word)
            || vtable(5) != text + SEQ_INIT
            || vtable(6) != text + SEQ_UPDATE
        {
            println!("[PB][Intro] native boss intro code differs; CINEMATIC_BOSS_ENTRY off");
            return;
        }
        BASE.store(text, Relaxed);
        if !crate::boss_bar::open_manager(text) {
            println!("[PB][Intro] no boss manager; entries play without their camera");
        }
        A64InlineHook((text + SEQ_INIT) as _, seq_init as _);
        skyline::install_hook!(seq_update);
        ARMED.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn camera_follows_the_first_boss_in_the_order() {
        let order = [5, 3, 9];
        assert_eq!(super::featured(&[(1, 9), (2, 3)], &order), Some((2, 3)));
        assert_eq!(super::featured(&[(1, 9)], &order), Some((1, 9)));
        assert_eq!(super::featured(&[], &order), None);
    }
}
