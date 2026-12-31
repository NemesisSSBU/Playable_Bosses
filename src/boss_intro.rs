//! CINEMATIC_BOSS_ENTRY: hold Ready/GO while the bosses play their whole entry,
//! with the longest entry's own camera, then start the fight with no countdown.
//! The game's boss battles do the same: they play the boss kind's entry camera
//! (START_ENTRY_CAMERA), wait for it (ENTRY_CAMERA_DONE), go back to the battle
//! camera (MELEE_CAMERA), and start the fight at once. 13.0.5 offsets only.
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
// Item kind table (0xf0 per kind, up to 0x1b0 kinds): the kind's loaded files at +0x38, null when
// this battle never loaded the kind. START_ENTRY_CAMERA reads them without checking.
const ITEM_KINDS: usize = 0x52c4498;
const SIGNATURE: [(usize, u32); 6] = [
    (SEQ_INIT, 0xd10143ff),
    (SEQ_UPDATE, 0xd10543ff),
    (START_ENTRY_CAMERA, 0xd10283ff),
    (ENTRY_CAMERA_DONE, 0xfc1d0fe8),
    (MELEE_CAMERA, 0xd10183ff),
    (SET_ANIM_FRAME, 0xfc1c0fe8),
];

/// Frames to wait for every boss to start its entry (a CPU's boss can appear a few frames
/// late) before picking the camera's boss, or going ahead with the countdown without one.
const GRACE: u32 = 10;
/// Longest waits for Galeem and Dharkon's joint entrance camera: for the game to load their
/// manager's files, which hold it, then for it to show.
const PAIR_FILES_WAIT: u32 = 300;
const PAIR_CAMERA_WAIT: u32 = 480;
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
// Galeem and Dharkon's joint entrance waits at its first frame until its camera shows, and since when.
static PAIR_HOLD: AtomicBool = AtomicBool::new(false);
// Seen from the bosses' own frame, which runs after the camera has picked what the screen shows.
static PAIR_SHOWN: AtomicBool = AtomicBool::new(false);
static PAIR_SINCE: AtomicU32 = AtomicU32::new(0);
// Each boss item's first motion in its entry status (sequence thread only).
static mut FIRST_MOTION: std::collections::BTreeMap<u32, u64> = std::collections::BTreeMap::new();

extern "C" {
    /// The game's own BGM ducking (an item uses it): volume 0..1, fade in frames.
    #[link_name = "\u{1}_ZN3app13kozukatasight14set_bgm_volumeEfj"]
    fn set_bgm_volume(volume: f32, fade_frames: u32);
}
/// The stage music is silenced for the entries.
static MUTED: AtomicBool = AtomicBool::new(false);
const MUSIC_FADE_IN: u32 = 15;

/// The game's boss battles keep the music silent through their entry and start it at GO.
unsafe fn music(on: bool) {
    if MUTED.swap(!on, Relaxed) != on {
        return;
    }
    set_bgm_volume(if on { 1.0 } else { 0.0 }, if on { MUSIC_FADE_IN } else { 0 });
    crate::boss_log!("[PB][Intro] stage music {}", if on { "back on" } else { "silent for the entries" });
}

fn at(off: usize) -> usize {
    BASE.load(Relaxed) + off
}

/// Boss items whose entry holds the countdown. Galeem and Dharkon only in their joint
/// entrance (entry2); alone they start their entry at GO.
fn boss_kinds() -> [i32; 9] {
    [
        *ITEM_KIND_KIILA,
        *ITEM_KIND_DARZ,
        *ITEM_KIND_DRACULA,
        *ITEM_KIND_GANONBOSS,
        *ITEM_KIND_LIOLEUSBOSS,
        *ITEM_KIND_GALLEOM,
        *ITEM_KIND_MARX,
        *ITEM_KIND_MASTERHAND,
        *ITEM_KIND_CRAZYHAND,
    ]
}

/// The boss the camera follows: the one with the most entry left (frames), so the
/// camera lasts until every boss has entered. The first listed wins a tie.
fn featured(bosses: &[(u32, i32, f32)]) -> Option<(u32, i32)> {
    let best = bosses.iter().copied().reduce(|best, b| if b.2 > best.2 { b } else { best })?;
    Some((best.0, best.1))
}

/// Bosses entering together use the game's pair entry camera: for Master and Crazy Hand
/// Crazy Hand's variation 1 (entry2.nuanmb), for Galeem and Dharkon their manager's.
fn camera_kind(kind: i32, entry2: bool, hands: [i32; 2], light_dark: [i32; 3]) -> (i32, u32) {
    match () {
        _ if entry2 && hands.contains(&kind) => (hands[1], 1),
        _ if entry2 && light_dark[..2].contains(&kind) => (light_dark[2], 0),
        _ => (kind, 0),
    }
}

/// Whether this battle loaded the kind's files, so its entry camera can play.
unsafe fn camera_loaded(kind: i32) -> bool {
    let holder = (at(ITEM_KINDS) as *const usize).read();
    let table = if holder == 0 { 0 } else { (holder as *const usize).read() };
    table != 0
        && (0..0x1b0).contains(&kind)
        && ((table + kind as usize * 0xf0 + 0x38) as *const usize).read() != 0
}

/// The cinematic entry is on and its hooks are in.
pub(crate) fn armed() -> bool {
    ARMED.load(Relaxed)
}

/// Entry speed for a boss's entry: full length while this battle's countdown waits for it.
/// A boss that respawns after GO enters through the same status, and keeps the quick entry.
pub(crate) fn entry_rate(fast: f32) -> f32 {
    let before_go = unsafe { !smash::app::sv_information::is_ready_go() };
    if ARMED.load(Relaxed) && OURS.load(Relaxed) && before_go { 1.0 } else { fast }
}

/// An entry's one sound track starts with it, then plays on through the battle's loading
/// stall; a quick entry also runs several times faster than it. Stop the track as an entry
/// starts, unless the countdown has already started it over at full length (`restart_entries`).
pub(crate) unsafe fn quiet_entries() {
    if entry_rate(2.0) == 1.0 && PHASE.load(Relaxed) != 0 && FRAMES.load(Relaxed) > 0 {
        return;
    }
    for (_, boma, _) in boss_items() {
        let rate = MotionModule::rate(boma).max(1.0);
        if StatusModule::status_kind(boma) == *ITEM_STATUS_KIND_ENTRY
            && MotionModule::frame(boma) < 15.0 * rate
        {
            SoundModule::stop_all_sound(boma);
        }
    }
}

/// Every active boss item: (object id, module accessor, kind).
pub(crate) unsafe fn boss_items() -> Vec<(u32, *mut smash::app::BattleObjectModuleAccessor, i32)> {
    let manager = crate::boss_helpers::item_manager();
    let mut out = Vec::new();
    if manager.is_null() {
        return out;
    }
    let kinds = boss_kinds();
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
        if kinds.contains(&kind) {
            out.push((id, boma, kind));
        }
    }
    out
}

/// Giga Bowser is a fighter, not a boss item, and as a fighter starts the battle standing or
/// walking in. While the countdown waits he plays his boss entry (Classic mode's) instead, with either
/// GIGA_BOWSER_NORMAL rule set; it counts under his boss item's kind.
unsafe fn fighter_bosses() -> Vec<(u32, *mut smash::app::BattleObjectModuleAccessor, i32)> {
    let manager = crate::boss_helpers::fighter_manager();
    let mut out = Vec::new();
    if manager.is_null() {
        return out;
    }
    for entry in 0..FighterManager::entry_count(manager).clamp(0, 8) {
        let fe = FighterManager::get_fighter_entry(manager, smash::app::FighterEntryID(entry))
            as *mut smash::app::FighterEntry;
        if fe.is_null() {
            continue;
        }
        let id = FighterEntry::current_fighter_id(fe) as u32;
        if !sv_battle_object::is_active(id) {
            continue;
        }
        let boma = sv_battle_object::module_accessor(id);
        if !boma.is_null() && smash::app::utility::get_kind(&mut *boma) == *FIGHTER_KIND_KOOPAG {
            // A player's Giga Bowser stands from the first frame; a CPU's walks in (ENTRY).
            let status = StatusModule::status_kind(boma);
            if PHASE.load(Relaxed) == 1
                && (status == *FIGHTER_STATUS_KIND_WAIT || status == *FIGHTER_STATUS_KIND_ENTRY)
                && (*&raw mut FIRST_MOTION).insert(id, smash::hash40("boss_entry")).is_none()
            {
                StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_BOSS_ENTRY, false);
                crate::boss_log!("[PB][Intro] Giga Bowser {id:#x} plays his boss entry");
            }
            out.push((id, boma, *ITEM_KIND_KOOPAG));
        }
    }
    out
}

/// Giga Bowser's boss entry is half of Classic's transformation: Bowser crouches in the purple
/// lightning while Giga Bowser's own entry, unseen until `REVEAL`, builds up around him, then
/// shows Giga Bowser. A regular battle has no Bowser, so a hidden Ditto brings one in.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Transform {
    Idle,
    /// Waiting for Ditto's files (since frame).
    Files(u32),
    /// Ditto thrown (its id, since frame), waiting for its Bowser.
    Ditto(u32, u32),
    /// Bowser is out (his id), going into his boss entry.
    Bowser(u32),
    /// Both entries play; Bowser leaves at the reveal.
    Playing(u32),
    Off,
}
const DITTO_FILES_WAIT: u32 = 240;
const DITTO_WAIT: u32 = 480;
/// Frame of Giga Bowser's entry where his body first shows.
const REVEAL: f32 = 390.0;
static mut TRANSFORM: [Transform; 8] = [Transform::Idle; 8];
// Giga Bowser's color is lent to his Bowser while the Ditto loads him.
static mut LENT: [bool; 8] = [false; 8];

unsafe fn give_color_back(n: usize) {
    if std::mem::take(&mut (*&raw mut LENT)[n]) {
        crate::gigabowser::lend_bowser_color(n, false);
    }
}

/// A picked boss makes an entrance in this battle: any boss, but Galeem and Dharkon only as
/// a pair on one team.
unsafe fn boss_battle() -> bool {
    use crate::selection::{is_selected_css_boss, selected_css_boss_selector_id};
    let manager = crate::boss_helpers::fighter_manager();
    if manager.is_null() {
        return false;
    }
    // One bit per team.
    let (mut light, mut dark) = (0u32, 0u32);
    for entry in 0..FighterManager::entry_count(manager).clamp(0, 8) {
        let fe = FighterManager::get_fighter_entry(manager, smash::app::FighterEntryID(entry))
            as *mut smash::app::FighterEntry;
        if fe.is_null() {
            continue;
        }
        let Some(boma) = fighter(FighterEntry::current_fighter_id(fe) as u32) else {
            continue;
        };
        let kind = smash::app::utility::get_kind(&mut *boma);
        if kind == *FIGHTER_KIND_KOOPAG {
            return true;
        }
        if kind != *FIGHTER_KIND_MARIO || selected_css_boss_selector_id(boma).is_none() {
            continue;
        }
        let team = 1u32.wrapping_shl(TeamModule::team_no(boma) as u32);
        if is_selected_css_boss(boma, *ITEM_KIND_KIILA) {
            light |= team;
        } else if is_selected_css_boss(boma, *ITEM_KIND_DARZ) {
            dark |= team;
        } else {
            return true;
        }
    }
    light & dark != 0
}

/// Holds an entry on its first frame, silent.
unsafe fn pause_entry(boma: *mut smash::app::BattleObjectModuleAccessor) {
    MotionModule::set_frame(boma, 0.0, false);
    MotionModule::set_rate(boma, 0.0);
    SoundModule::stop_all_sound(boma);
}

/// Starts a fighter's entry motion over at its first frame, at full speed, with its sound.
unsafe fn replay_entry(boma: *mut smash::app::BattleObjectModuleAccessor) {
    SoundModule::stop_all_sound(boma);
    let motion = smash::phx::Hash40 { hash: MotionModule::motion_kind(boma) };
    MotionModule::change_motion(boma, motion, 0.0, 1.0, false, 0.0, false, false);
}

/// Bowser stands where Giga Bowser does, facing the same way.
unsafe fn stand_with(bowser: *mut smash::app::BattleObjectModuleAccessor, giga: *mut smash::app::BattleObjectModuleAccessor) {
    let pos = smash::phx::Vector3f { x: PostureModule::pos_x(giga), y: PostureModule::pos_y(giga), z: 0.0 };
    PostureModule::set_pos(bowser, &pos);
    PostureModule::set_lr(bowser, PostureModule::lr(giga));
    PostureModule::update_rot_y_lr(bowser);
}

unsafe fn fighter(id: u32) -> Option<*mut smash::app::BattleObjectModuleAccessor> {
    if !sv_battle_object::is_active(id) {
        return None;
    }
    let boma = sv_battle_object::module_accessor(id);
    (!boma.is_null()).then_some(boma)
}

/// One step of each Giga Bowser's transformation. His entry waits on its first frame (unseen)
/// until his Bowser is in, then both start together; if no Bowser comes, his entry plays alone.
unsafe fn transform(frames: u32) {
    let boss_entry = *FIGHTER_STATUS_KIND_BOSS_ENTRY;
    for (_, giga, _) in fighter_bosses() {
        let n = crate::boss_helpers::entry_id(giga);
        if n >= 8 || StatusModule::status_kind(giga) != boss_entry {
            continue;
        }
        let ditto = *ITEM_KIND_METAMON;
        let koopa = *FIGHTER_KIND_KOOPA;
        let state = (*&raw mut TRANSFORM)[n];
        let next = match state {
            Transform::Idle if crate::roster_summon::stand_in_room() => {
                if !camera_loaded(ditto) {
                    crate::roster_summon::preload_item(ditto);
                }
                Transform::Files(frames)
            }
            Transform::Files(_) if camera_loaded(ditto) => {
                // A Bowser copied from a record on a slot he lacks (c08+, c120+) loads files that never come.
                match crate::gigabowser::lend_bowser_color(n, true) {
                    Some(lent) => {
                        (*&raw mut LENT)[n] = lent;
                        crate::roster_summon::throw_stand_in(giga, koopa).map_or(Transform::Off, |item| Transform::Ditto(item, frames))
                    }
                    None => Transform::Off,
                }
            }
            Transform::Files(since) if frames - since < DITTO_FILES_WAIT => state,
            Transform::Ditto(item, since) => match crate::roster_summon::stand_in_fighter(item, koopa) {
                Some(bowser) => {
                    stand_with(bowser, giga);
                    StatusModule::change_status_request_from_script(bowser, boss_entry, false);
                    Transform::Bowser((*bowser).battle_object_id)
                }
                None if frames - since < DITTO_WAIT => state,
                None => {
                    crate::roster_summon::remove_stand_in(n, None);
                    Transform::Off
                }
            },
            Transform::Bowser(id) => match fighter(id) {
                Some(bowser) if StatusModule::status_kind(bowser) == boss_entry => {
                    stand_with(bowser, giga);
                    replay_entry(bowser);
                    Transform::Playing(id)
                }
                Some(bowser) => {
                    stand_with(bowser, giga);
                    StatusModule::change_status_request_from_script(bowser, boss_entry, false);
                    state
                }
                None => Transform::Off,
            },
            Transform::Playing(id) if MotionModule::frame(giga) < REVEAL && fighter(id).is_some() => state,
            Transform::Playing(id) => {
                crate::roster_summon::remove_stand_in(n, Some(id));
                Transform::Off
            }
            _ => Transform::Off,
        };
        let waits = |t: Transform| matches!(t, Transform::Files(_) | Transform::Ditto(..) | Transform::Bowser(_));
        if waits(next) {
            pause_entry(giga);
        } else if waits(state) {
            replay_entry(giga);
        }
        if !matches!(next, Transform::Ditto(..)) {
            give_color_back(n);
        }
        if next != state {
            crate::boss_log!("[PB][Intro] Giga Bowser entry {n} transformation {state:?} -> {next:?} at frame {frames}");
            (*&raw mut TRANSFORM)[n] = next;
        }
    }
}

/// The intro ends: no stand-in Bowser stays in the fight.
unsafe fn end_transforms() {
    for n in 0..8 {
        match (*&raw mut TRANSFORM)[n] {
            Transform::Ditto(..) => crate::roster_summon::remove_stand_in(n, None),
            Transform::Bowser(id) | Transform::Playing(id) => crate::roster_summon::remove_stand_in(n, Some(id)),
            _ => {}
        }
        give_color_back(n);
        (*&raw mut TRANSFORM)[n] = Transform::Off;
    }
}

/// Speed for Galeem's or Dharkon's entry before GO. Their joint entrance runs full length
/// while the countdown waits, and the one created first holds its first frame until the
/// other has started it too, so the two play it in step. Alone they keep `fast`.
pub(crate) unsafe fn light_dark_entry_rate(boss: *mut smash::app::BattleObjectModuleAccessor, fast: f32) -> f32 {
    let entry2 = smash::hash40("entry2");
    if MotionModule::motion_kind(boss) != entry2 {
        return fast;
    }
    if PAIR_HOLD.load(Relaxed) {
        if CAMERA.load(Relaxed) && camera_shows() {
            PAIR_SHOWN.store(true, Relaxed);
        }
        MotionModule::set_frame(boss, 0.0, false);
        SoundModule::stop_all_sound(boss);
        return 0.0;
    }
    let rate = entry_rate(fast);
    if rate != 1.0 || MotionModule::frame(boss) > 1.0 {
        return rate;
    }
    let partner = if smash::app::utility::get_kind(&mut *boss) == *ITEM_KIND_KIILA { *ITEM_KIND_DARZ } else { *ITEM_KIND_KIILA };
    if boss_items().iter().any(|&(_, b, k)| k == partner && MotionModule::motion_kind(b) == entry2) {
        return rate;
    }
    MotionModule::set_frame(boss, 0.0, false);
    0.0
}

/// Every boss item that is playing its entry: (object id, kind, frames left).
unsafe fn entering() -> Vec<(u32, i32, f32)> {
    let mut out = Vec::new();
    for (id, boma, kind) in boss_items().into_iter().chain(fighter_bosses()) {
        let status = StatusModule::status_kind(boma);
        let motion = MotionModule::motion_kind(boma);
        let entry2 = motion == smash::hash40("entry2");
        let entry_status = if kind == *ITEM_KIND_KOOPAG { *FIGHTER_STATUS_KIND_BOSS_ENTRY } else { *ITEM_STATUS_KIND_ENTRY };
        if status != entry_status && !entry2 {
            continue;
        }
        if !entry2 && (kind == *ITEM_KIND_KIILA || kind == *ITEM_KIND_DARZ) {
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
            out.push((id, kind, end - frame));
        }
    }
    out
}

/// The bosses start their entry while the battle is still loading, which then stalls for
/// seconds; the entry's sound, one track from its first frame, ran that far ahead of the
/// animation. Start each entry over once the countdown is up and the battle runs.
unsafe fn restart_entries() {
    for (id, boma, kind) in boss_items() {
        let motion = MotionModule::motion_kind(boma);
        let entry2 = motion == smash::hash40("entry2");
        let alone = kind == *ITEM_KIND_KIILA || kind == *ITEM_KIND_DARZ;
        if !entry2 && (alone || StatusModule::status_kind(boma) != *ITEM_STATUS_KIND_ENTRY) {
            continue;
        }
        let frame = MotionModule::frame(boma);
        SoundModule::stop_all_sound(boma);
        let entry = smash::phx::Hash40 { hash: motion };
        MotionModule::change_motion(boma, entry, 0.0, 1.0, false, 0.0, false, false);
        crate::boss_log!("[PB][Intro] item {id:#x} kind {kind} restarts its entry from frame {frame:.0}");
    }
}

unsafe fn manager_data() -> usize {
    let manager = (at(BOSS_MANAGER) as *const usize).read();
    if manager == 0 { 0 } else { ((manager + 8) as *const usize).read() }
}

unsafe fn start_camera(kind: i32, variation: u32, frame: f32) {
    let data = manager_data();
    if data == 0 {
        crate::boss_log!("[PB][Intro] no boss manager; entry plays without its camera");
        return;
    }
    let slot = (data + 0x128) as *mut u64;
    SAVED_KIND.store(slot.read(), Relaxed);
    crate::boss_log!("[PB][Intro] manager kind/variation was {:#x}; camera for kind {kind} variation {variation}", slot.read());
    slot.write(((variation as u64) << 32) | kind as u32 as u64);
    let start: unsafe extern "C" fn() = std::mem::transmute(at(START_ENTRY_CAMERA));
    start();
    CAMERA.store(true, Relaxed);
    // The entry began before the countdown's first frame: start the camera where the boss already is.
    let anim = set_camera_frame(frame);
    crate::boss_log!("[PB][Intro] boss camera animation {anim:#x} from frame {frame:.1}");
}

/// The camera controller and its active camera, or 0s.
unsafe fn active_camera() -> (usize, usize) {
    let holder = (at(CAMERA_CONTROLLER) as *const usize).read();
    let controller = if holder == 0 { 0 } else { (holder as *const usize).read() };
    let camera = if controller == 0 { 0 } else { ((controller + 0x130) as *const usize).read() };
    (controller, camera)
}

/// Puts the active camera's animation at `frame`; returns the animation, or 0 without one.
unsafe fn set_camera_frame(frame: f32) -> usize {
    let (_, camera) = active_camera();
    let anim = if camera == 0 { 0 } else { ((camera + 0x60) as *const usize).read() };
    if anim != 0 {
        let set_frame: unsafe extern "C" fn(usize, f32) = std::mem::transmute(at(SET_ANIM_FRAME));
        set_frame(anim, frame);
    }
    anim
}

/// The screen shows an animated camera: early in a battle the game keeps the battle camera on
/// screen for a few seconds, whatever camera runs. The battle camera looks at a point about 100
/// away; an animated camera's target is 1 in front of its eye (eye at +0xd30, target at +0xd20).
unsafe fn camera_shows() -> bool {
    let (controller, _) = active_camera();
    if controller == 0 {
        return false;
    }
    let eye = ((controller + 0xd30) as *const [f32; 3]).read();
    let target = ((controller + 0xd20) as *const [f32; 3]).read();
    let gap = eye.iter().zip(target).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
    gap < 2.0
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

/// Start the fight the way the game's boss battles do once their entry camera ends:
/// no Ready/3-2-1/GO, the sequence reports the battle started (+0x2c) and done (state 4 at +0x1c).
unsafe fn start_fight(seq: usize) {
    ((seq + 0x2c) as *mut u8).write(1);
    ((seq + 0x20) as *mut f32).write(0.0);
    ((seq + 0x1c) as *mut u32).write(4);
}

/// True while the countdown must wait.
unsafe fn hold(seq: usize) -> bool {
    let phase = PHASE.load(Relaxed);
    if phase == 0 {
        return false;
    }
    let frames = FRAMES.fetch_add(1, Relaxed) + 1;
    if frames == 1 {
        restart_entries();
    }
    transform(frames);
    let bosses = entering();
    if phase == 1 {
        // Galeem and Dharkon's joint entrance (only it lists them in `entering`) holds at its first
        // frame until its camera, their manager's, shows.
        let manager = *ITEM_KIND_KIILADARZMANAGER;
        if !PAIR_HOLD.load(Relaxed) && bosses.iter().any(|&(_, kind, _)| kind == *ITEM_KIND_KIILA || kind == *ITEM_KIND_DARZ) {
            PAIR_HOLD.store(true, Relaxed);
            // A regular battle doesn't always load the manager: ask for its files.
            if !camera_loaded(manager) && crate::roster_summon::preload_item(manager) {
                crate::boss_log!("[PB][Intro] loading Galeem and Dharkon's manager for their entrance camera");
            }
        }
        if frames < GRACE {
            return true;
        }
        let Some((id, kind)) = featured(&bosses) else {
            crate::boss_log!("[PB][Intro] no boss entry after {frames} frames; countdown goes on");
            PAIR_HOLD.store(false, Relaxed);
            PHASE.store(0, Relaxed);
            end_transforms();
            music(true);
            return false;
        };
        if PAIR_HOLD.load(Relaxed) && !camera_loaded(manager) && frames < GRACE + PAIR_FILES_WAIT {
            return true;
        }
        crate::boss_log!("[PB][Intro] frame {frames}: featuring item {id:#x} kind {kind}; entries (id, kind, frames left): {bosses:?}");
        let boma = sv_battle_object::module_accessor(id);
        let entry2 = MotionModule::motion_kind(boma) == smash::hash40("entry2");
        let (camera, variation) = camera_kind(
            kind,
            entry2,
            [*ITEM_KIND_MASTERHAND, *ITEM_KIND_CRAZYHAND],
            [*ITEM_KIND_KIILA, *ITEM_KIND_DARZ, *ITEM_KIND_KIILADARZMANAGER],
        );
        // Giga Bowser's camera is Classic's, fixed to that arena, so on other stages it shows
        // empty floor; his entry plays with the battle camera, which follows him.
        if kind != *ITEM_KIND_KOOPAG && camera_loaded(camera) {
            start_camera(camera, variation, MotionModule::frame(boma));
        } else {
            crate::boss_log!("[PB][Intro] kind {camera}: entries play with the battle camera");
        }
        if PAIR_HOLD.load(Relaxed) && !(CAMERA.load(Relaxed) && camera == *ITEM_KIND_KIILADARZMANAGER) {
            PAIR_HOLD.store(false, Relaxed);
            restart_entries();
        }
        PAIR_SINCE.store(frames, Relaxed);
        PHASE.store(2, Relaxed);
        return true;
    }
    if PAIR_HOLD.load(Relaxed) {
        let waited = frames - PAIR_SINCE.load(Relaxed);
        // In a team battle the partner's fighter joins a little later than the first.
        let both = [*ITEM_KIND_KIILA, *ITEM_KIND_DARZ].iter().all(|k| bosses.iter().any(|&(_, kind, _)| kind == *k));
        if !(PAIR_SHOWN.load(Relaxed) && both) && waited < PAIR_CAMERA_WAIT {
            set_camera_frame(0.0);
            return true;
        }
        crate::boss_log!("[PB][Intro] after {waited} frames (camera shows {}, both in {both}); their entrance starts", PAIR_SHOWN.load(Relaxed));
        PAIR_HOLD.store(false, Relaxed);
        restart_entries();
        set_camera_frame(0.0);
    }
    let camera = !CAMERA.load(Relaxed) || camera_done();
    if (!bosses.is_empty() || !camera) && frames < LIMIT {
        return true;
    }
    crate::boss_log!("[PB][Intro] released at frame {frames} (entries left {}, camera done {camera}); fight starts", bosses.len());
    end_camera();
    end_transforms();
    PHASE.store(0, Relaxed);
    start_fight(seq);
    music(true);
    false
}

unsafe extern "C" fn seq_init(ctx: &mut InlineCtx) {
    let ours = (ctx.registers[0].x() as *const usize).read() == at(SEQ_VTABLE);
    OURS.store(ours, Relaxed);
    PHASE.store(ours as u32, Relaxed);
    crate::boss_log!("[PB][Intro] countdown set up; normal Ready/GO: {ours}");
    FRAMES.store(0, Relaxed);
    CAMERA.store(false, Relaxed);
    PAIR_HOLD.store(false, Relaxed);
    PAIR_SHOWN.store(false, Relaxed);
    (*&raw mut FIRST_MOTION).clear();
    *&raw mut TRANSFORM = [Transform::Idle; 8];
    *&raw mut LENT = [false; 8];
    crate::roster_summon::forget_stand_ins();
    // Silencing it with no entrance to come cut the music for a moment before every battle.
    music(!(ours && boss_battle()));
}

#[skyline::hook(offset = SEQ_UPDATE)]
unsafe fn seq_update(this: usize) {
    if !hold(this) {
        call_original!(this);
    }
}

pub(super) fn install() {
    if !CONFIG.options.cinematic_boss_entry.unwrap_or(true) {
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
    fn camera_follows_the_longest_entry() {
        assert_eq!(super::featured(&[(1, 9, 100.), (2, 3, 250.)]), Some((2, 3)));
        assert_eq!(super::featured(&[(1, 9, 100.), (2, 3, 100.)]), Some((1, 9)));
        assert_eq!(super::featured(&[(1, 9, 40.)]), Some((1, 9)));
        assert_eq!(super::featured(&[]), None);
    }

    #[test]
    fn bosses_entering_together_use_the_pair_camera() {
        let cam = |kind, entry2| super::camera_kind(kind, entry2, [10, 11], [20, 21, 22]);
        assert_eq!(cam(10, true), (11, 1));
        assert_eq!(cam(11, true), (11, 1));
        assert_eq!(cam(10, false), (10, 0));
        assert_eq!(cam(21, true), (22, 0));
        assert_eq!(cam(20, false), (20, 0));
        assert_eq!(cam(5, true), (5, 0));
    }
}
