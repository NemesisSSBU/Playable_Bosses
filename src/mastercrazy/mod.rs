use crate::boss_helpers;
use crate::boss_runtime::{
    self, CRAZY_HAND_RUNTIME as CRAZY_STATE, MASTER_HAND_RUNTIME as MASTER_STATE,
};
use crate::config::CONFIG;
use crate::selection;
use skyline::hooks::InlineCtx;
use skyline::nn::ro::LookupSymbol;
use smash::app::lua_bind;
use smash::app::lua_bind::*;
use smash::app::sv_battle_object;
use smash::app::sv_information;
use smash::app::BattleObjectModuleAccessor;
use smash::app::FighterUtil;
use smash::app::ItemKind;
use smash::hash40;
use smash::lib::{lua_const::*, L2CValue};
use smash::lua2cpp::{L2CAgentBase, L2CFighterCommon};
use smash::phx::Hash40;
use smash::phx::{Vector3f, Vector4f};
use std::arch::asm;
use std::sync::Once;
use std::u32;

// Global
static mut BARK: [bool; 8] = [false; 8];
static mut PUNCH: [bool; 8] = [false; 8];
static mut SHOCK: [bool; 8] = [false; 8];
static mut LASER: [bool; 8] = [false; 8];
static mut SCRATCH_BLOW: [bool; 8] = [false; 8];
static mut FINDER: bool = false;
static mut MASTER_FINDER_ACTIVE: bool = false;
static mut CRAZY_FINDER_ACTIVE: bool = false;
static mut FINDER_SYNC_FRAMES: i32 = 0;
static mut FINDER_CAMERA_APPLIED: bool = false;
static mut FINDER_DEAD_RANGE_APPLIED: bool = false;
static mut FINDER_BASE_RANGE_CAPTURED: bool = false;
static mut FINDER_NATIVE_ACTIVE_SEEN: bool = false;
static mut FINDER_COOLDOWN_FRAMES: i32 = 0;
static mut FINDER_MASTER_ENTRY: usize = 8;
static mut FINDER_CRAZY_ENTRY: usize = 8;
static mut FINDER_BASE_RANGE: Vector4f = Vector4f {
    x: 0.0,
    y: 0.0,
    z: 0.0,
    w: 0.0,
};
static mut CONTROL_SPEED_MUL: f32 = 2.0;
static mut CONTROL_SPEED_MUL_2: f32 = 0.05;

static mut MASTER_X_POS: [f32; 8] = [0.0; 8];
static mut MASTER_Y_POS: [f32; 8] = [0.0; 8];
static mut MASTER_Z_POS: [f32; 8] = [0.0; 8];
static mut MASTER_USABLE: [bool; 8] = [false; 8];
static mut MASTER_FACING_LEFT: [bool; 8] = [true; 8];
static mut CONTROLLER_X_MASTER: [f32; 8] = [0.0; 8];
static mut CONTROLLER_Y_MASTER: [f32; 8] = [0.0; 8];

static mut CRAZY_X_POS: [f32; 8] = [0.0; 8];
static mut CRAZY_Y_POS: [f32; 8] = [0.0; 8];
static mut CRAZY_Z_POS: [f32; 8] = [0.0; 8];
static mut CRAZY_USABLE: [bool; 8] = [false; 8];
static mut CRAZY_FACING_RIGHT: [bool; 8] = [true; 8];
static mut CONTROLLER_X_CRAZY: [f32; 8] = [0.0; 8];
static mut CONTROLLER_Y_CRAZY: [f32; 8] = [0.0; 8];

// Master Hand
static mut ENTRY_ID: usize = 0;
static mut BOSS_ID: [u32; 8] = [0; 8];
pub static mut FIGHTER_MANAGER: usize = 0;
static mut MULTIPLE_BULLETS: [usize; 8] = [0; 8];
static mut MASTER_EXISTS: [bool; 8] = [false; 8];
static mut Y_POS: [f32; 8] = [0.0; 8];
static mut MASTER_TEAM: [u64; 8] = [99; 8];
static mut MASTER_LAST_IRON_BALL_ID: [u32; 8] = [0; 8];
static mut MASTER_IRON_BALL_IDS: [[u32; 4]; 8] = [[0; 4]; 8];
static mut MASTER_IRON_BALL_OFFSTAGE_FRAMES: [i32; 8] = [0; 8];
static mut MASTER_IRON_BALL_SMOOTH_CANCEL: [bool; 8] = [false; 8];
static mut MASTER_IRON_BALL_PURGE_LEFT: [i32; 8] = [0; 8];
static mut ITEM_MANAGER_ADDR: usize = 0;
static mut MASTER_KENZAN_SPAWNED: [bool; 8] = [false; 8];

// Crazy Hand
static mut ENTRY_ID_2: usize = 0;
static mut BOSS_ID_2: [u32; 8] = [0; 8];
pub static mut FIGHTER_MANAGER_2: usize = 0;
static mut CRAZY_EXISTS: [bool; 8] = [false; 8];
static mut Y_POS_2: [f32; 8] = [0.0; 8];
static mut CRAZY_TEAM: [u64; 8] = [98; 8];
static mut CRAZY_KUMO_ACTIVE: [bool; 8] = [false; 8];
static mut CRAZY_KUMO_START_Y: [f32; 8] = [0.0; 8];
static mut CRAZY_KUMO_ENDING: [bool; 8] = [false; 8];
static mut CRAZY_FIRE_CHARIOT_PINKY_LATCH: [bool; 8] = [false; 8];
static mut CRAZY_FIRE_CHARIOT_THUMB_LATCH: [bool; 8] = [false; 8];

// A paired hand move is a short-lived ownership window.  It prevents the
// normal CPU recovery/status correction code from changing one hand while the
// other hand is in the synchronized native move, then restores each item's
// prior owner flag when the window closes.
// shortcut: one compound pair at a time; use per-pair authority if simultaneous pairs are needed.
static mut HAND_TEAM_AUTHORITY_ACTIVE: bool = false;
static mut HAND_TEAM_ACTION: i32 = 0;
static mut HAND_TEAM_INITIATOR_ENTRY: usize = usize::MAX;
static mut HAND_TEAM_MASTER_ENTRY: usize = usize::MAX;
static mut HAND_TEAM_CRAZY_ENTRY: usize = usize::MAX;
static mut HAND_TEAM_MASTER_ID: u32 = 0;
static mut HAND_TEAM_CRAZY_ID: u32 = 0;
static mut HAND_TEAM_MASTER_PLAYER_WAS_SET: bool = false;
static mut HAND_TEAM_CRAZY_PLAYER_WAS_SET: bool = false;
static mut HAND_TEAM_REQUESTED_MASTER_STATUS: i32 = -1;
static mut HAND_TEAM_REQUESTED_CRAZY_STATUS: i32 = -1;
static mut HAND_TEAM_LAST_STATUS_SIGNATURE: u64 = u64::MAX;

// Entrance is separate from the normal paired-attack authority. The native
// entry2 animation is a short pre-Ready-Go window, so it needs its own
// ownership barrier when one hand is an operation CPU.
static mut HAND_ENTRANCE_AUTHORITY_ACTIVE: bool = false;
static mut HAND_ENTRANCE_MASTER_ENTRY: usize = usize::MAX;
static mut HAND_ENTRANCE_CRAZY_ENTRY: usize = usize::MAX;
static mut HAND_ENTRANCE_MASTER_ID: u32 = 0;
static mut HAND_ENTRANCE_CRAZY_ID: u32 = 0;
static mut HAND_ENTRANCE_MASTER_PLAYER_WAS_SET: bool = false;
static mut HAND_ENTRANCE_CRAZY_PLAYER_WAS_SET: bool = false;
static mut HAND_ENTRANCE_MASTER_SEEN: bool = false;
static mut HAND_ENTRANCE_CRAZY_SEEN: bool = false;
static mut HAND_ENTRANCE_MASTER_STATUS_ACCEPTED: bool = false;
static mut HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED: bool = false;
static mut HAND_ENTRANCE_TICKS: i32 = 0;
static mut HAND_ENTRANCE_LAST_SIGNATURE: u64 = u64::MAX;
static mut HAND_ENTRANCE_RESET_SUPPRESSION_LOGGED: bool = false;
static mut HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK: i32 = -1;
// Entry2 is requested from both hidden-host callbacks.  Keep one stable
// stage-local anchor instead of allowing the second callback to move the pair
// toward a different host or the dead-area midpoint.
static mut HAND_ENTRANCE_ANCHOR_VALID: bool = false;
static mut HAND_ENTRANCE_ANCHOR_X: f32 = 0.0;
static mut HAND_ENTRANCE_ANCHOR_Y: f32 = 0.0;
static mut HAND_ENTRANCE_ANCHOR_Z: f32 = 0.0;
// A completed or failed entrance is terminal for the current pre-Ready-Go
// lifecycle. Without this latch, a hand that remains in the native wait state
// can satisfy the discovery predicate again and re-request Entry2 every frame.
static mut HAND_ENTRANCE_DONE: bool = false;
// Keep the authority claim separate from live-object validation. Spawn
// bookkeeping can observe a transient native state while the item objects are
// still valid; only the entrance coordinator may release this claim.
const HAND_ENTRANCE_PHASE_IDLE: u8 = 0;
const HAND_ENTRANCE_PHASE_REQUESTED: u8 = 1;
const HAND_ENTRANCE_PHASE_ACTIVE: u8 = 2;
static mut HAND_ENTRANCE_PHASE: u8 = HAND_ENTRANCE_PHASE_IDLE;
const HAND_ENTRANCE_TIMEOUT: i32 = 180;
const HAND_ENTRANCE_ANCHOR_FRAMES: i32 = 60;
static mut FINDER_LAST_STATUS_SIGNATURE: u64 = u64::MAX;
static mut FINDER_TRIGGER_LATCH: [bool; 8] = [false; 8];
static mut FINDER_LAST_REQUEST_SIGNATURE: u64 = u64::MAX;

// Logging snapshots copy mutable static state before formatting. Apart from
// avoiding mutable-static references in the formatter, this makes one log
// line describe a single coherent authority state.
#[derive(Copy, Clone)]
struct HandTeamLogSnapshot {
    action: i32,
    initiator_entry: usize,
    master_entry: usize,
    crazy_entry: usize,
    master_id: u32,
    crazy_id: u32,
    requested_master_status: i32,
    requested_crazy_status: i32,
}

#[inline(always)]
unsafe fn hand_team_log_snapshot() -> HandTeamLogSnapshot {
    HandTeamLogSnapshot {
        action: HAND_TEAM_ACTION,
        initiator_entry: HAND_TEAM_INITIATOR_ENTRY,
        master_entry: HAND_TEAM_MASTER_ENTRY,
        crazy_entry: HAND_TEAM_CRAZY_ENTRY,
        master_id: HAND_TEAM_MASTER_ID,
        crazy_id: HAND_TEAM_CRAZY_ID,
        requested_master_status: HAND_TEAM_REQUESTED_MASTER_STATUS,
        requested_crazy_status: HAND_TEAM_REQUESTED_CRAZY_STATUS,
    }
}

#[derive(Copy, Clone)]
struct HandEntranceLogSnapshot {
    master_entry: usize,
    crazy_entry: usize,
    master_id: u32,
    crazy_id: u32,
    phase: u8,
    master_seen: bool,
    crazy_seen: bool,
}

#[inline(always)]
unsafe fn hand_entrance_log_snapshot() -> HandEntranceLogSnapshot {
    HandEntranceLogSnapshot {
        master_entry: HAND_ENTRANCE_MASTER_ENTRY,
        crazy_entry: HAND_ENTRANCE_CRAZY_ENTRY,
        master_id: HAND_ENTRANCE_MASTER_ID,
        crazy_id: HAND_ENTRANCE_CRAZY_ID,
        phase: HAND_ENTRANCE_PHASE,
        master_seen: HAND_ENTRANCE_MASTER_SEEN,
        crazy_seen: HAND_ENTRANCE_CRAZY_SEEN,
    }
}

const HAND_TEAM_ACTION_BARK: i32 = 1;
const HAND_TEAM_ACTION_PUNCH: i32 = 2;
const HAND_TEAM_ACTION_SHOCK: i32 = 3;
const HAND_TEAM_ACTION_LASER: i32 = 4;
const HAND_TEAM_ACTION_SCRATCH: i32 = 5;
const HAND_TEAM_ACTION_FINDER: i32 = 6;

extern "C" {
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10dead_rangeEP9lua_State"]
    pub fn dead_range(lua_state: u64) -> smash::phx::Vector4f;
}

extern "C" {
    #[link_name = "\u{1}_ZN3app9crazyhand14set_dead_rangeERKN3phx8Vector4fE"]
    pub fn crazyhand_set_dead_range(range: *const Vector4f);
}

extern "C" {
    #[link_name = "\u{1}_ZN3app9crazyhand13revert_cameraEv"]
    pub fn crazyhand_revert_camera();
}

extern "C" {
    #[link_name = "\u{1}_ZN3app10item_other6actionEPNS_26BattleObjectModuleAccessorEif"]
    pub fn action(module_accessor: *mut BattleObjectModuleAccessor, action: i32, unk: f32);
}

extern "C" {
    #[link_name = "\u{1}_ZN3app4item8owner_idEP9lua_State"]
    pub fn owner_id(lua_state: u64) -> u32;
}

extern "C" {
    #[link_name = "\u{1}_ZN3app10item_other6removeEPNS_26BattleObjectModuleAccessorE"]
    pub fn remove(module_accessor: *mut BattleObjectModuleAccessor);
}

const ITEM_INSTANCE_WORK_FLAG_PLAYER: i32 = 0x20000033;
const ITEM_INSTANCE_WORK_INT_ENTRY_ID: i32 = 0x20000036;

static mut MH_CHAKRAM_THROW_SUB: usize = 0x5643f0;
static mut MH_IRON_BALL_THROW_SUB: usize = 0x569d50;
static mut MH_KENZAN_NEEDLE_SUB: usize = 0x56e7f0;
static mut MH_WAIT_TIME_SETTING: usize = 0x54cd90;
static mut CH_FIRE_CHARIOT_MOTION: usize = 0x36ba10;
static mut CH_CHARIOT_SPEED: usize = 0x36c038;
static mut CH_CHARIOT_RADIUS_MIN: usize = 0x36c0fc;
static mut CH_CHARIOT_RADIUS_MAX: usize = 0x36c0fc;

static MASTERCRAZY_ITEM_HOOKS_ONCE: Once = Once::new();
static MASTERCRAZY_NRO_HOOK_ONCE: Once = Once::new();

// The local 13.0.4 and 13.0.5 item modules have identical contents.
const HAND_ITEM_BUILD_ID: [u8; 32] = [
    0x6a, 0x46, 0x7d, 0x27, 0x97, 0xfe, 0x8f, 0xe8, 0x5e, 0xb4, 0xf3, 0xb7, 0xf9, 0x9e, 0x70, 0x0a,
    0x9d, 0x37, 0xaa, 0x83, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

fn supports_master_item_hooks(version: (u16, u16, u16), build_id: &[u8; 32]) -> bool {
    selection::supports_legacy_fixed_offsets(version)
        || (version == (13, 0, 5) && build_id == &HAND_ITEM_BUILD_ID)
}

fn master_chakram_positions(pos: Vector3f) -> [Vector3f; 2] {
    [
        Vector3f {
            x: pos.x,
            y: pos.y + 20.0,
            z: pos.z,
        },
        Vector3f {
            x: pos.x,
            y: pos.y + 10.0,
            z: pos.z,
        },
    ]
}

unsafe fn spawn_master_chakram(
    host: *mut BattleObjectModuleAccessor,
    pos: &Vector3f,
    lr: f32,
    shoot_action: i32,
) {
    ItemModule::have_item(
        host,
        ItemKind(*ITEM_KIND_MASTERHANDCHAKRAM),
        0,
        0,
        false,
        false,
    );
    SoundModule::stop_se(host, Hash40::new("se_item_item_get"), 0);
    let id = ItemModule::get_have_item_id(host, 0) as u32;
    if !sv_battle_object::is_active(id) {
        return;
    }
    let chakram = sv_battle_object::module_accessor(id);
    if chakram.is_null() {
        return;
    }
    LinkModule::remove_model_constraint(chakram, true);
    PostureModule::set_pos(chakram, pos);
    PostureModule::set_lr(chakram, lr);
    action(chakram, shoot_action, 0.0);
}

fn take_master_bullet_followup(remaining: &mut usize, status: i32) -> bool {
    if status == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END {
        if *remaining > 0 {
            *remaining -= 1;
            return true;
        }
    } else if status != *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING
        && status != *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU
    {
        *remaining = 0;
    }
    false
}

const MASTER_FLOAT_FLOOR_CLEARANCE: f32 = 0.1;
const CRAZY_FLOAT_FLOOR_CLEARANCE: f32 = 0.1;
const MASTER_KENZAN_GROUND_CLEARANCE: f32 = 0.5;
const MASTER_KENZAN_SPAWN_X_OFFSET: f32 = 18.5;
const CRAZY_KUMO_ASCENT: f32 = 70.0;
const CRAZY_KUMO_DESCEND_FRAME: f32 = 110.0;
const CRAZY_KUMO_GROUND_CLEARANCE: f32 = 0.1;
const CRAZY_KUMO_VERTICAL_STEP_PER_MOTION_FRAME: f32 = 6.0;
const CRAZY_KUMO_HITBOX_EARLY_CLEAR_FRAMES: f32 = 6.0;
const CRAZY_NOTAUTSU_GROUND_CLEARANCE: f32 = 10.0;
const MASTER_IRON_BALL_OFFSTAGE_LIMIT: i32 = 30;
const MASTER_IRON_BALL_END_TAIL_FRAMES: f32 = 40.0;
const MASTER_IRON_BALL_TRACK_MAX: usize = 4;
const MASTER_IRON_BALL_PURGE_DURATION: i32 = 12;
const CRAZY_KUMO_END_TAIL_FRAMES: f32 = 45.0;
const FINDER_HAND_SPACING: f32 = 24.0;
const FINDER_HAND_HEIGHT: f32 = 10.0;
const FINDER_MASTER_HEIGHT_OFFSET: f32 = 70.0;
const FINDER_COOLDOWN_DURATION: i32 = 240;
const HAND_TEAM_BARK_FRAME_EPSILON: f32 = 0.01;

#[inline(always)]
fn bark_partner_frame_correction(
    master_frame: f32,
    crazy_frame: f32,
    crazy_end_frame: f32,
) -> Option<f32> {
    if !master_frame.is_finite()
        || !crazy_frame.is_finite()
        || !crazy_end_frame.is_finite()
        || crazy_end_frame <= 0.0
    {
        return None;
    }

    let target = master_frame.clamp(
        0.0,
        (crazy_end_frame - HAND_TEAM_BARK_FRAME_EPSILON).max(0.0),
    );
    if (crazy_frame - target).abs() > HAND_TEAM_BARK_FRAME_EPSILON {
        Some(target)
    } else {
        None
    }
}

#[inline(always)]
fn bark_partner_should_finish(
    paired_bark_active: bool,
    shared_bark_active: bool,
    crazy_frame: f32,
    crazy_end_frame: f32,
) -> bool {
    if paired_bark_active {
        !shared_bark_active
    } else {
        crazy_frame >= crazy_end_frame - 10.0
    }
}

#[inline(always)]
fn crazy_kumo_y_for_motion_frame(start_y: f32, floor_y: f32, motion_frame: f32) -> f32 {
    let frame = if motion_frame.is_finite() {
        motion_frame.max(0.0)
    } else {
        0.0
    };
    let top_y = start_y + CRAZY_KUMO_ASCENT;

    if frame < CRAZY_KUMO_DESCEND_FRAME {
        let ascent =
            ((frame + 1.0) * CRAZY_KUMO_VERTICAL_STEP_PER_MOTION_FRAME).min(CRAZY_KUMO_ASCENT);
        start_y + ascent
    } else {
        let descent =
            (frame - CRAZY_KUMO_DESCEND_FRAME + 1.0) * CRAZY_KUMO_VERTICAL_STEP_PER_MOTION_FRAME;
        (top_y - descent).max(floor_y + CRAZY_KUMO_GROUND_CLEARANCE)
    }
}

#[inline(always)]
fn crazy_kumo_should_clear_attack(motion_frame: f32, end_frame: f32) -> bool {
    if !motion_frame.is_finite() || !end_frame.is_finite() || end_frame <= 0.0 {
        return false;
    }
    let tail_start = (end_frame - CRAZY_KUMO_END_TAIL_FRAMES).max(0.0);
    motion_frame >= (tail_start - CRAZY_KUMO_HITBOX_EARLY_CLEAR_FRAMES).max(0.0)
}

#[inline(always)]
unsafe fn boss_floor_y(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
) -> Option<f32> {
    if module_accessor.is_null() || boss_boma.is_null() {
        return None;
    }
    let boss_pos = Vector3f {
        x: PostureModule::pos_x(boss_boma),
        y: PostureModule::pos_y(boss_boma),
        z: PostureModule::pos_z(boss_boma),
    };
    let probe_pos = Vector3f {
        x: boss_pos.x,
        y: boss_pos.y + 60.0,
        z: boss_pos.z,
    };
    let probe_dist =
        GroundModule::get_distance_to_floor(module_accessor, &probe_pos, probe_pos.y, true);
    if probe_dist > 0.0 && probe_dist < 400.0 {
        Some(probe_pos.y - probe_dist)
    } else {
        None
    }
}

#[inline(always)]
unsafe fn boss_floor_dist(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
) -> f32 {
    if module_accessor.is_null() || boss_boma.is_null() {
        return -1.0;
    }
    let boss_pos = Vector3f {
        x: PostureModule::pos_x(boss_boma),
        y: PostureModule::pos_y(boss_boma),
        z: PostureModule::pos_z(boss_boma),
    };
    GroundModule::get_distance_to_floor(module_accessor, &boss_pos, boss_pos.y, true)
}

#[inline(always)]
unsafe fn reset_crazy_fire_chariot_latches(entry_id: usize) {
    if entry_id < 8 {
        CRAZY_FIRE_CHARIOT_PINKY_LATCH[entry_id] = false;
        CRAZY_FIRE_CHARIOT_THUMB_LATCH[entry_id] = false;
    }
}

#[inline(always)]
unsafe fn master_cpu_wait_family_status(status: i32) -> bool {
    status == *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE
        || status == *ITEM_MASTERHAND_STATUS_KIND_WAIT_FEINT
        || status == *ITEM_MASTERHAND_STATUS_KIND_WAIT_TIME
        || status == *ITEM_MASTERHAND_STATUS_KIND_COMPOUND_ATTACK_WAIT
        || status == *ITEM_MASTERHAND_STATUS_KIND_PH_RANDOM_TIME_WAIT
        || status == *ITEM_MASTERHAND_STATUS_KIND_RND_WAIT
        || status == *ITEM_MASTERHAND_STATUS_KIND_WAIT_TO_POINT
        || status == *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
        || status == *ITEM_STATUS_KIND_WAIT
}

#[inline(always)]
unsafe fn crazy_cpu_wait_family_status(status: i32) -> bool {
    status == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE
        || status == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_FEINT
        || status == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TIME
        || status == *ITEM_CRAZYHAND_STATUS_KIND_COMPOUND_ATTACK_WAIT
        || status == *ITEM_CRAZYHAND_STATUS_KIND_PH_RANDOM_TIME_WAIT
        || status == *ITEM_CRAZYHAND_STATUS_KIND_RND_WAIT
        || status == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TO_POINT
        || status == *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT
        || status == *ITEM_STATUS_KIND_WAIT
}

#[inline(always)]
unsafe fn current_master_boma() -> *mut BattleObjectModuleAccessor {
    if ENTRY_ID < 8 {
        let object_id = BOSS_ID[ENTRY_ID];
        if object_id != 0 && sv_battle_object::is_active(object_id) {
            return sv_battle_object::module_accessor(object_id);
        }
    }
    core::ptr::null_mut()
}

#[inline(always)]
unsafe fn current_crazy_boma() -> *mut BattleObjectModuleAccessor {
    if ENTRY_ID_2 < 8 {
        let object_id = BOSS_ID_2[ENTRY_ID_2];
        if object_id != 0 && sv_battle_object::is_active(object_id) {
            return sv_battle_object::module_accessor(object_id);
        }
    }
    core::ptr::null_mut()
}

unsafe fn hand_host_team(entry: usize) -> Option<u64> {
    let manager = boss_helpers::fighter_manager();
    if entry >= 8 || manager.is_null() {
        return None;
    }
    let fighter_entry =
        FighterManager::get_fighter_entry(manager, smash::app::FighterEntryID(entry as i32))
            as *mut smash::app::FighterEntry;
    if fighter_entry.is_null() {
        return None;
    }
    let id = FighterEntry::current_fighter_id(fighter_entry) as u32;
    if !sv_battle_object::is_active(id) {
        return None;
    }
    let host = sv_battle_object::module_accessor(id);
    (!host.is_null()).then(|| TeamModule::team_no(host))
}

fn hand_partner_allowed(
    entry: usize,
    candidate: usize,
    team: Option<u64>,
    candidate_team: Option<u64>,
    active_pair: Option<(usize, usize)>,
) -> bool {
    entry < 8
        && candidate < 8
        && entry != candidate
        && team.is_some()
        && team == candidate_team
        && active_pair.map_or(true, |(a, b)| {
            (entry == a && candidate == b) || (entry == b && candidate == a)
        })
}

unsafe fn refresh_hand_partner(host: *mut BattleObjectModuleAccessor, entry: usize, crazy: bool) {
    let team = Some(TeamModule::team_no(host));
    let active_pair = if HAND_TEAM_AUTHORITY_ACTIVE {
        Some((HAND_TEAM_MASTER_ENTRY, HAND_TEAM_CRAZY_ENTRY))
    } else if HAND_ENTRANCE_AUTHORITY_ACTIVE {
        Some((HAND_ENTRANCE_MASTER_ENTRY, HAND_ENTRANCE_CRAZY_ENTRY))
    } else {
        None
    };
    let mut partner = None;
    let mut nearest = f32::INFINITY;
    for candidate in 0..8 {
        if !hand_partner_allowed(
            entry,
            candidate,
            team,
            hand_host_team(candidate),
            active_pair,
        ) {
            continue;
        }
        let id = if crazy {
            BOSS_ID[candidate]
        } else {
            BOSS_ID_2[candidate]
        };
        if id == 0 || !sv_battle_object::is_active(id) {
            continue;
        }
        let boma = sv_battle_object::module_accessor(id);
        let expected = if crazy {
            *ITEM_KIND_MASTERHAND
        } else {
            *ITEM_KIND_CRAZYHAND
        };
        if boma.is_null() || smash::app::utility::get_kind(&mut *boma) != expected {
            continue;
        }
        let state = if crazy {
            MASTER_STATE[candidate]
        } else {
            CRAZY_STATE[candidate]
        };
        if active_pair.is_none() && (state.dead || state.stop || state.result_spawned) {
            continue;
        }
        let dx = PostureModule::pos_x(boma) - PostureModule::pos_x(host);
        let dy = PostureModule::pos_y(boma) - PostureModule::pos_y(host);
        let distance = dx * dx + dy * dy;
        if distance < nearest {
            nearest = distance;
            partner = Some(candidate);
        }
    }
    if crazy {
        ENTRY_ID = partner.unwrap_or(entry);
    } else {
        ENTRY_ID_2 = partner.unwrap_or(entry);
    }

    // Read the actual selected pair, not the last Mario callback's scratch state.
    let master = current_master_boma();
    let crazy_boma = current_crazy_boma();
    MASTER_EXISTS[ENTRY_ID] = !master.is_null() && !MASTER_STATE[ENTRY_ID].dead;
    CRAZY_EXISTS[ENTRY_ID_2] = !crazy_boma.is_null() && !CRAZY_STATE[ENTRY_ID_2].dead;
    MASTER_TEAM[ENTRY_ID] = hand_host_team(ENTRY_ID).unwrap_or(99);
    CRAZY_TEAM[ENTRY_ID_2] = hand_host_team(ENTRY_ID_2).unwrap_or(98);
    MASTER_USABLE[ENTRY_ID] =
        !master.is_null() && finder_ready_status(StatusModule::status_kind(master), true);
    CRAZY_USABLE[ENTRY_ID_2] =
        !crazy_boma.is_null() && finder_ready_status(StatusModule::status_kind(crazy_boma), false);
    if !master.is_null() {
        MASTER_X_POS[ENTRY_ID] = PostureModule::pos_x(master);
        MASTER_Y_POS[ENTRY_ID] = PostureModule::pos_y(master);
        MASTER_Z_POS[ENTRY_ID] = PostureModule::pos_z(master);
        MASTER_FACING_LEFT[ENTRY_ID] = PostureModule::lr(master) < 0.0;
    }
    if !crazy_boma.is_null() {
        CRAZY_X_POS[ENTRY_ID_2] = PostureModule::pos_x(crazy_boma);
        CRAZY_Y_POS[ENTRY_ID_2] = PostureModule::pos_y(crazy_boma);
        CRAZY_Z_POS[ENTRY_ID_2] = PostureModule::pos_z(crazy_boma);
        CRAZY_FACING_RIGHT[ENTRY_ID_2] = PostureModule::lr(crazy_boma) > 0.0;
    }
}

#[inline(always)]
unsafe fn tracked_hand_entry(
    boma: *mut BattleObjectModuleAccessor,
    object_ids: *const [u32; 8],
) -> usize {
    if boma.is_null() {
        return usize::MAX;
    }
    for entry in 0..8 {
        let object_id = (*object_ids)[entry];
        if object_id != 0
            && sv_battle_object::is_active(object_id)
            && sv_battle_object::module_accessor(object_id) == boma
        {
            return entry;
        }
    }
    usize::MAX
}

unsafe fn finder_master_entry_boma() -> (usize, *mut BattleObjectModuleAccessor) {
    if FINDER_MASTER_ENTRY < 8 {
        let boss_id = BOSS_ID[FINDER_MASTER_ENTRY];
        if boss_id != 0 && sv_battle_object::is_active(boss_id) {
            let boss_boma = sv_battle_object::module_accessor(boss_id);
            if !boss_boma.is_null()
                && smash::app::utility::get_kind(&mut *boss_boma) == *ITEM_KIND_MASTERHAND
            {
                return (FINDER_MASTER_ENTRY, boss_boma);
            }
        }
    }
    if FINDER {
        return (usize::MAX, core::ptr::null_mut());
    }
    let master_boma = current_master_boma();
    if !master_boma.is_null() {
        (ENTRY_ID, master_boma)
    } else {
        (usize::MAX, core::ptr::null_mut())
    }
}

#[inline(always)]
unsafe fn finder_crazy_entry_boma() -> (usize, *mut BattleObjectModuleAccessor) {
    if FINDER_CRAZY_ENTRY < 8 {
        let boss_id = BOSS_ID_2[FINDER_CRAZY_ENTRY];
        if boss_id != 0 && sv_battle_object::is_active(boss_id) {
            let boss_boma = sv_battle_object::module_accessor(boss_id);
            if !boss_boma.is_null()
                && smash::app::utility::get_kind(&mut *boss_boma) == *ITEM_KIND_CRAZYHAND
            {
                return (FINDER_CRAZY_ENTRY, boss_boma);
            }
        }
    }
    if FINDER {
        return (usize::MAX, core::ptr::null_mut());
    }
    if ENTRY_ID_2 < 8 && BOSS_ID_2[ENTRY_ID_2] != 0 {
        let boss_id = BOSS_ID_2[ENTRY_ID_2];
        if sv_battle_object::is_active(boss_id) {
            let boss_boma = sv_battle_object::module_accessor(boss_id);
            if !boss_boma.is_null()
                && smash::app::utility::get_kind(&mut *boss_boma) == *ITEM_KIND_CRAZYHAND
            {
                return (ENTRY_ID_2, boss_boma);
            }
        }
    }
    (usize::MAX, core::ptr::null_mut())
}

#[inline(always)]
unsafe fn finder_master_for_crazy(
    crazy_boma: *mut BattleObjectModuleAccessor,
) -> (usize, *mut BattleObjectModuleAccessor) {
    let crazy_entry = tracked_hand_entry(crazy_boma, &raw const BOSS_ID_2);
    let master_boma = current_master_boma();
    if !master_boma.is_null()
        && hand_partner_allowed(
            ENTRY_ID,
            crazy_entry,
            hand_host_team(ENTRY_ID),
            hand_host_team(crazy_entry),
            None,
        )
    {
        (ENTRY_ID, master_boma)
    } else {
        (usize::MAX, core::ptr::null_mut())
    }
}

#[inline(always)]
unsafe fn tick_finder_cooldown() {
    if FINDER_COOLDOWN_FRAMES > 0 {
        FINDER_COOLDOWN_FRAMES -= 1;
    }
}

#[inline(always)]
unsafe fn finder_native_status(boma: *mut BattleObjectModuleAccessor, master: bool) -> bool {
    if boma.is_null() {
        return false;
    }
    let status = StatusModule::status_kind(boma);
    if master {
        status == *ITEM_MASTERHAND_STATUS_KIND_FINDER
    } else {
        status == *ITEM_CRAZYHAND_STATUS_KIND_FINDER
    }
}

#[inline(always)]
unsafe fn finder_ready_status(status: i32, master: bool) -> bool {
    let is_compound_wait = if master {
        status == *ITEM_MASTERHAND_STATUS_KIND_COMPOUND_ATTACK_WAIT
    } else {
        status == *ITEM_CRAZYHAND_STATUS_KIND_COMPOUND_ATTACK_WAIT
    };
    if is_compound_wait {
        return false;
    }
    if master {
        master_cpu_wait_family_status(status)
    } else {
        crazy_cpu_wait_family_status(status)
    }
}

#[inline(always)]
fn finder_dead_range_is_valid(range: Vector4f) -> bool {
    range.x.is_finite()
        && range.y.is_finite()
        && range.z.is_finite()
        && range.w.is_finite()
        && range.x < range.y
        && range.z > range.w
}

#[inline(always)]
unsafe fn clear_finder_runtime(reason: &str) {
    let (master_entry, master_boma) = finder_master_entry_boma();
    let (crazy_entry, crazy_boma) = finder_crazy_entry_boma();
    let master_status = if master_boma.is_null() {
        -1
    } else {
        StatusModule::status_kind(master_boma)
    };
    let crazy_status = if crazy_boma.is_null() {
        -1
    } else {
        StatusModule::status_kind(crazy_boma)
    };
    let native_master = finder_native_status(master_boma, true);
    let native_crazy = finder_native_status(crazy_boma, false);
    let base_captured = FINDER_BASE_RANGE_CAPTURED;
    let base = core::ptr::addr_of!(FINDER_BASE_RANGE).read();
    let elapsed_sync_frames = FINDER_SYNC_FRAMES;

    // Native Finder owns the camera/dead-area transition. These calls are the
    // abort/reset safety net for deaths, scene changes, and failed activation.
    if !crazy_boma.is_null() {
        WorkModule::off_flag(
            crazy_boma,
            *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FINDER_SHIRINK_START,
        );
        if native_crazy {
            CameraModule::reset_camera_range(crazy_boma, 0);
        }
    }
    if !master_boma.is_null() && native_master {
        CameraModule::reset_camera_range(master_boma, 0);
    }
    if base_captured {
        crazyhand_revert_camera();
        crazyhand_set_dead_range(&base);
    }

    // Do not turn a dead/despawned hand back into a live wait state. On an
    // abort, only unwind a hand that is still in the native Finder protocol.
    if reason != "normal_complete" {
        if !master_boma.is_null()
            && native_master
            && master_entry < 8
            && !MASTER_STATE[master_entry].dead
            && !MASTER_STATE[master_entry].stop
            && !MASTER_STATE[master_entry].result_spawned
        {
            let next_status = if master_entry < 8
                && boss_helpers::is_operation_cpu_entry(
                    boss_helpers::fighter_manager(),
                    master_entry,
                ) {
                *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE
            } else {
                *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
            };
            StatusModule::change_status_request_from_script(master_boma, next_status, true);
        }
        if !crazy_boma.is_null()
            && native_crazy
            && crazy_entry < 8
            && !CRAZY_STATE[crazy_entry].dead
            && !CRAZY_STATE[crazy_entry].stop
            && !CRAZY_STATE[crazy_entry].result_spawned
        {
            let next_status = if crazy_entry < 8
                && boss_helpers::is_operation_cpu_entry(
                    boss_helpers::fighter_manager(),
                    crazy_entry,
                ) {
                *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE
            } else {
                *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT
            };
            StatusModule::change_status_request_from_script(crazy_boma, next_status, true);
        }
    }

    let restored_master_status = if master_boma.is_null() {
        -1
    } else {
        StatusModule::status_kind(master_boma)
    };
    let restored_crazy_status = if crazy_boma.is_null() {
        -1
    } else {
        StatusModule::status_kind(crazy_boma)
    };
    let restored_master_camera_type = if master_boma.is_null() {
        0
    } else {
        CameraModule::get_camera_type(master_boma)
    };
    let restored_crazy_camera_type = if crazy_boma.is_null() {
        0
    } else {
        CameraModule::get_camera_type(crazy_boma)
    };
    let restored_master_clip_in =
        !master_boma.is_null() && CameraModule::is_clip_in(master_boma, false);
    let restored_master_clip_in_all =
        !master_boma.is_null() && CameraModule::is_clip_in_all(master_boma, false);
    let restored_crazy_clip_in =
        !crazy_boma.is_null() && CameraModule::is_clip_in(crazy_boma, false);
    let restored_crazy_clip_in_all =
        !crazy_boma.is_null() && CameraModule::is_clip_in_all(crazy_boma, false);
    let restored_crazy_shrink_flag = !crazy_boma.is_null()
        && WorkModule::is_flag(
            crazy_boma,
            *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FINDER_SHIRINK_START,
        );

    release_hand_team_authority(reason);

    FINDER = false;
    MASTER_FINDER_ACTIVE = false;
    CRAZY_FINDER_ACTIVE = false;
    FINDER_SYNC_FRAMES = 0;
    FINDER_CAMERA_APPLIED = false;
    FINDER_DEAD_RANGE_APPLIED = false;
    FINDER_BASE_RANGE_CAPTURED = false;
    FINDER_NATIVE_ACTIVE_SEEN = false;
    FINDER_LAST_STATUS_SIGNATURE = u64::MAX;
    FINDER_LAST_REQUEST_SIGNATURE = u64::MAX;
    FINDER_MASTER_ENTRY = 8;
    FINDER_CRAZY_ENTRY = 8;
    if reason == "normal_complete" {
        FINDER_COOLDOWN_FRAMES = FINDER_COOLDOWN_DURATION;
    }
    FINDER_BASE_RANGE = Vector4f {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 0.0,
    };

    let fighter_manager = boss_helpers::fighter_manager();
    if !fighter_manager.is_null() {
        if master_entry < 8 && !boss_helpers::is_operation_cpu_entry(fighter_manager, master_entry)
        {
            MASTER_STATE[master_entry].controllable = true;
        }
        if crazy_entry < 8 && !boss_helpers::is_operation_cpu_entry(fighter_manager, crazy_entry) {
            CRAZY_STATE[crazy_entry].controllable = true;
        }
    }

    crate::boss_log!(
        "[PB][Finder] restored=true reason={} start_sync_frame=0 exit_sync_frame={} master_entry={} crazy_entry={} status_before=master:{} crazy:{} status_after=master:{} crazy:{} captured_dead_area=({:.1},{:.1},{:.1},{:.1}) restored_dead_area=({:.1},{:.1},{:.1},{:.1}) crazy_shrink_flag={} camera_state=restored master_camera_type=0x{:x} crazy_camera_type=0x{:x} master_clip_in={} master_clip_in_all={} crazy_clip_in={} crazy_clip_in_all={}",
        reason,
        elapsed_sync_frames,
        master_entry,
        crazy_entry,
        master_status,
        crazy_status,
        restored_master_status,
        restored_crazy_status,
        base.x,
        base.y,
        base.z,
        base.w,
        base.x,
        base.y,
        base.z,
        base.w,
        restored_crazy_shrink_flag,
        restored_master_camera_type,
        restored_crazy_camera_type,
        restored_master_clip_in,
        restored_master_clip_in_all,
        restored_crazy_clip_in,
        restored_crazy_clip_in_all
    );
}

#[inline(always)]
unsafe fn clear_finder_runtime_with_reason(reason: &str) {
    if !FINDER && !FINDER_BASE_RANGE_CAPTURED {
        return;
    }
    let (_, master_boma) = finder_master_entry_boma();
    let (_, crazy_boma) = finder_crazy_entry_boma();
    let master_entry = FINDER_MASTER_ENTRY;
    let crazy_entry = FINDER_CRAZY_ENTRY;
    crate::boss_log!(
        "[PB][Finder] restoration_reason={} master_entry={} crazy_entry={} native_status=master:{} crazy:{}",
        reason,
        master_entry,
        crazy_entry,
        if finder_native_status(master_boma, true) { "finder" } else { "other" },
        if finder_native_status(crazy_boma, false) { "finder" } else { "other" }
    );
    clear_finder_runtime(reason);
}

#[inline(always)]
unsafe fn finder_anchor_pos(reference_boma: *mut BattleObjectModuleAccessor) -> Vector3f {
    let base = core::ptr::addr_of!(FINDER_BASE_RANGE).read();
    let center_x = (base.x + base.y) * 0.5;
    let center_y = if reference_boma.is_null() {
        (MASTER_Y_POS[ENTRY_ID] + CRAZY_Y_POS[ENTRY_ID_2]) * 0.5
    } else {
        let probe_y = MASTER_Y_POS[ENTRY_ID].max(CRAZY_Y_POS[ENTRY_ID_2]) + 80.0;
        let probe_pos = Vector3f {
            x: center_x,
            y: probe_y,
            z: PostureModule::pos_z(reference_boma),
        };
        let probe_dist =
            GroundModule::get_distance_to_floor(reference_boma, &probe_pos, probe_pos.y, true);
        if probe_dist > 0.0 && probe_dist < 400.0 {
            (probe_pos.y - probe_dist) + FINDER_HAND_HEIGHT
        } else {
            (MASTER_Y_POS[ENTRY_ID] + CRAZY_Y_POS[ENTRY_ID_2]) * 0.5
        }
    };
    Vector3f {
        x: center_x,
        y: center_y,
        z: if reference_boma.is_null() {
            0.0
        } else {
            PostureModule::pos_z(reference_boma)
        },
    }
}

#[inline(always)]
unsafe fn finder_hand_targets(
    reference_boma: *mut BattleObjectModuleAccessor,
) -> (Vector3f, Vector3f) {
    let anchor = finder_anchor_pos(reference_boma);
    let crazy_offset = if CRAZY_FACING_RIGHT[ENTRY_ID_2] {
        -FINDER_HAND_SPACING
    } else {
        FINDER_HAND_SPACING
    };
    let crazy_target = Vector3f {
        x: anchor.x + crazy_offset,
        y: anchor.y,
        z: anchor.z,
    };
    let master_target = Vector3f {
        x: anchor.x - crazy_offset,
        y: anchor.y + FINDER_MASTER_HEIGHT_OFFSET,
        z: anchor.z,
    };
    (master_target, crazy_target)
}

#[inline(always)]
unsafe fn start_finder_pair(lua_state: u64, crazy_boma: *mut BattleObjectModuleAccessor) -> bool {
    if FINDER {
        return false;
    }
    if crazy_boma.is_null() {
        return false;
    }

    let crazy_status = StatusModule::status_kind(crazy_boma);
    let (master_entry, master_boma) = finder_master_for_crazy(crazy_boma);
    let mut crazy_entry = usize::MAX;
    for entry in 0..8 {
        let boss_id = BOSS_ID_2[entry];
        if boss_id == 0 || !sv_battle_object::is_active(boss_id) {
            continue;
        }
        if sv_battle_object::module_accessor(boss_id) == crazy_boma {
            crazy_entry = entry;
            break;
        }
    }
    let master_status = if master_boma.is_null() {
        -1
    } else {
        StatusModule::status_kind(master_boma)
    };
    let same_team = !master_boma.is_null() && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2];
    let host_boma = smash::app::sv_system::battle_object_module_accessor(lua_state);
    let floor_dist = boss_floor_dist(host_boma, crazy_boma);
    let cooldown_ready = FINDER_COOLDOWN_FRAMES == 0;
    let facing_ok = !master_boma.is_null()
        && ((PostureModule::lr(crazy_boma) == 1.0 && PostureModule::lr(master_boma) == -1.0)
            || (PostureModule::lr(crazy_boma) == -1.0 && PostureModule::lr(master_boma) == 1.0));
    let cooldown_frames = FINDER_COOLDOWN_FRAMES;
    let pair_ready = !master_boma.is_null()
        && master_entry < 8
        && crazy_entry < 8
        && MASTER_EXISTS[master_entry]
        && CRAZY_EXISTS[crazy_entry]
        && !MASTER_STATE[master_entry].dead
        && !CRAZY_STATE[crazy_entry].dead
        && !MASTER_STATE[master_entry].stop
        && !CRAZY_STATE[crazy_entry].stop
        && !MASTER_STATE[master_entry].result_spawned
        && !CRAZY_STATE[crazy_entry].result_spawned
        && same_team
        && facing_ok
        && finder_ready_status(master_status, true)
        && finder_ready_status(crazy_status, false)
        && !BARK[crazy_entry]
        && !PUNCH[crazy_entry]
        && !SHOCK[crazy_entry]
        && !LASER[crazy_entry]
        && !SCRATCH_BLOW[crazy_entry]
        && cooldown_ready;

    let request_signature = (master_entry as u64)
        ^ (crazy_entry as u64).rotate_left(7)
        ^ (master_status as u32 as u64).rotate_left(13)
        ^ (crazy_status as u32 as u64).rotate_left(29)
        ^ ((same_team as u64) << 45)
        ^ ((facing_ok as u64) << 46)
        ^ ((pair_ready as u64) << 47)
        ^ ((cooldown_ready as u64) << 48);
    if request_signature != FINDER_LAST_REQUEST_SIGNATURE {
        FINDER_LAST_REQUEST_SIGNATURE = request_signature;
        crate::boss_log!(
            "[PB][Finder] request master_entry={} crazy_entry={} team_valid={} facing_valid={} floor={:.1} cooldown={} master_status={} crazy_status={} ready={}",
            master_entry,
            crazy_entry,
            same_team,
            facing_ok,
            floor_dist,
            cooldown_frames,
            master_status,
            crazy_status,
            pair_ready
        );
    }
    if !pair_ready || floor_dist <= 0.0 || floor_dist > 50.0 {
        return false;
    }

    let base_range = dead_range(lua_state);
    if !finder_dead_range_is_valid(base_range) {
        crate::boss_log!(
            "[PB][Finder] abort invalid_dead_area=({:.1},{:.1},{:.1},{:.1})",
            base_range.x,
            base_range.y,
            base_range.z,
            base_range.w
        );
        return false;
    }

    BARK[master_entry] = false;
    BARK[crazy_entry] = false;
    PUNCH[master_entry] = false;
    PUNCH[crazy_entry] = false;
    SHOCK[master_entry] = false;
    SHOCK[crazy_entry] = false;
    LASER[master_entry] = false;
    LASER[crazy_entry] = false;
    SCRATCH_BLOW[master_entry] = false;
    SCRATCH_BLOW[crazy_entry] = false;
    FINDER = true;
    MASTER_FINDER_ACTIVE = false;
    CRAZY_FINDER_ACTIVE = false;
    FINDER_NATIVE_ACTIVE_SEEN = false;
    FINDER_SYNC_FRAMES = 0;
    FINDER_CAMERA_APPLIED = false;
    FINDER_DEAD_RANGE_APPLIED = false;
    FINDER_BASE_RANGE = base_range;
    FINDER_BASE_RANGE_CAPTURED = true;
    FINDER_MASTER_ENTRY = master_entry;
    FINDER_CRAZY_ENTRY = crazy_entry;

    // Set the native move's initial picture-frame positions once. The native
    // Finder statuses own the animation, camera, and boundary transitions;
    // this hook must not fight them every frame.
    let (master_target, crazy_target) = finder_hand_targets(crazy_boma);
    PostureModule::set_pos(master_boma, &master_target);
    PostureModule::set_pos(crazy_boma, &crazy_target);
    MASTER_STATE[master_entry].controllable = false;
    CRAZY_STATE[crazy_entry].controllable = false;
    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
    CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
    CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;

    // These are the real item statuses used by Ultimate's compound Finder
    // protocol. Request both before returning so neither hand remains in the
    // normal gameplay path after the pair is accepted.
    if !begin_hand_team_authority(
        HAND_TEAM_ACTION_FINDER,
        crazy_entry,
        master_entry,
        master_boma,
        crazy_entry,
        crazy_boma,
    ) {
        FINDER = false;
        FINDER_BASE_RANGE_CAPTURED = false;
        crate::boss_log!(
            "[PB][Finder] abort pair_authority_failed master_entry={} crazy_entry={}",
            master_entry,
            crazy_entry
        );
        return false;
    }

    // The native compound path marks this Crazy Hand work flag before the
    // Finder status is accepted. Set the named flag before requesting either
    // status, then request Crazy first so its partner role is ready when the
    // Master Hand Finder state starts.
    WorkModule::on_flag(
        crazy_boma,
        *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FINDER_SHIRINK_START,
    );
    let crazy_request_result = StatusModule::change_status_request_from_script(
        crazy_boma,
        *ITEM_CRAZYHAND_STATUS_KIND_FINDER,
        true,
    );
    let master_request_result = StatusModule::change_status_request_from_script(
        master_boma,
        *ITEM_MASTERHAND_STATUS_KIND_FINDER,
        true,
    );
    let base = core::ptr::addr_of!(FINDER_BASE_RANGE).read();
    let master_motion = MotionModule::motion_kind(master_boma);
    let crazy_motion = MotionModule::motion_kind(crazy_boma);
    let master_frame = MotionModule::frame(master_boma);
    let crazy_frame = MotionModule::frame(crazy_boma);
    crate::boss_log!(
        "[PB][Finder] native_status=queued request_order=crazy_then_master crazy_status_id={} master_status_id={} crazy_request_result=0x{:x} master_request_result=0x{:x} crazy_shrink_flag={} start_sync_frame=0 master_entry={} crazy_entry={} status_before=master:{} crazy:{} status_after_request=master:{} crazy:{} master_motion=0x{:x} master_frame={:.1} crazy_motion=0x{:x} crazy_frame={:.1} captured_dead_area=({:.1},{:.1},{:.1},{:.1}) camera_state=native_status_pending finder_dead_area=native_status_pending",
        *ITEM_CRAZYHAND_STATUS_KIND_FINDER,
        *ITEM_MASTERHAND_STATUS_KIND_FINDER,
        crazy_request_result,
        master_request_result,
        WorkModule::is_flag(
            crazy_boma,
            *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FINDER_SHIRINK_START,
        ),
        master_entry,
        crazy_entry,
        master_status,
        crazy_status,
        StatusModule::status_kind(master_boma),
        StatusModule::status_kind(crazy_boma),
        master_motion,
        master_frame,
        crazy_motion,
        crazy_frame,
        base.x,
        base.y,
        base.z,
        base.w
    );
    true
}

#[inline(always)]
unsafe fn update_finder_runtime(lua_state: u64) {
    if !FINDER {
        return;
    }

    let (crazy_entry, crazy_boma) = finder_crazy_entry_boma();
    let (master_entry, master_boma) = finder_master_entry_boma();
    if crazy_boma.is_null()
        || master_boma.is_null()
        || !MASTER_EXISTS[master_entry]
        || !CRAZY_EXISTS[crazy_entry]
        || MASTER_STATE[master_entry].dead
        || CRAZY_STATE[crazy_entry].dead
        || MASTER_STATE[master_entry].result_spawned
        || CRAZY_STATE[crazy_entry].result_spawned
        || MASTER_STATE[master_entry].stop
        || CRAZY_STATE[crazy_entry].stop
    {
        clear_finder_runtime_with_reason("abort");
        return;
    }

    let master_status = StatusModule::status_kind(master_boma);
    let crazy_status = StatusModule::status_kind(crazy_boma);
    let master_native = finder_native_status(master_boma, true);
    let crazy_native = finder_native_status(crazy_boma, false);
    let was_active = FINDER_NATIVE_ACTIVE_SEEN;
    MASTER_FINDER_ACTIVE = master_native;
    CRAZY_FINDER_ACTIVE = crazy_native;
    FINDER_CAMERA_APPLIED = master_native && crazy_native;
    FINDER_DEAD_RANGE_APPLIED = master_native && crazy_native;

    let status_signature = (master_status as u32 as u64)
        ^ ((crazy_status as u32 as u64) << 19)
        ^ MotionModule::motion_kind(master_boma).rotate_left(7)
        ^ MotionModule::motion_kind(crazy_boma).rotate_left(29);
    if status_signature != FINDER_LAST_STATUS_SIGNATURE {
        FINDER_LAST_STATUS_SIGNATURE = status_signature;
        let sync_frames = FINDER_SYNC_FRAMES;
        crate::boss_log!(
            "[PB][Finder] status_transition sync_frame={} master_status={} crazy_status={} master_motion=0x{:x} crazy_motion=0x{:x} crazy_shrink_flag={} native_master={} native_crazy={}",
            sync_frames,
            master_status,
            crazy_status,
            MotionModule::motion_kind(master_boma),
            MotionModule::motion_kind(crazy_boma),
            WorkModule::is_flag(
                crazy_boma,
                *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FINDER_SHIRINK_START,
            ),
            master_native,
            crazy_native
        );
    }

    if master_native && crazy_native {
        FINDER_NATIVE_ACTIVE_SEEN = true;
        MASTER_STATE[master_entry].controllable = false;
        CRAZY_STATE[crazy_entry].controllable = false;
        if !was_active {
            let base = core::ptr::addr_of!(FINDER_BASE_RANGE).read();
            let master_entry = FINDER_MASTER_ENTRY;
            let crazy_entry = FINDER_CRAZY_ENTRY;
            let active_range = dead_range(lua_state);
            let crazy_shrink_flag = WorkModule::is_flag(
                crazy_boma,
                *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FINDER_SHIRINK_START,
            );
            let master_motion = MotionModule::motion_kind(master_boma);
            let crazy_motion = MotionModule::motion_kind(crazy_boma);
            let master_frame = MotionModule::frame(master_boma);
            let crazy_frame = MotionModule::frame(crazy_boma);
            let master_camera_type = CameraModule::get_camera_type(master_boma);
            let crazy_camera_type = CameraModule::get_camera_type(crazy_boma);
            let master_clip_in = CameraModule::is_clip_in(master_boma, false);
            let master_clip_in_all = CameraModule::is_clip_in_all(master_boma, false);
            let crazy_clip_in = CameraModule::is_clip_in(crazy_boma, false);
            let crazy_clip_in_all = CameraModule::is_clip_in_all(crazy_boma, false);
            let active_sync_frame = FINDER_SYNC_FRAMES;
            crate::boss_log!(
                "[PB][Finder] active=true active_sync_frame={} master_entry={} crazy_entry={} native_status=master:{} crazy:{} master_motion=0x{:x} master_frame={:.1} crazy_motion=0x{:x} crazy_frame={:.1} captured_dead_area=({:.1},{:.1},{:.1},{:.1}) active_dead_area=({:.1},{:.1},{:.1},{:.1}) crazy_shrink_flag={} camera_state=native_status_owned master_camera_type=0x{:x} crazy_camera_type=0x{:x} master_clip_in={} master_clip_in_all={} crazy_clip_in={} crazy_clip_in_all={}",
                active_sync_frame,
                master_entry,
                crazy_entry,
                master_status,
                crazy_status,
                master_motion,
                master_frame,
                crazy_motion,
                crazy_frame,
                base.x,
                base.y,
                base.z,
                base.w,
                active_range.x,
                active_range.y,
                active_range.z,
                active_range.w,
                crazy_shrink_flag,
                master_camera_type,
                crazy_camera_type,
                master_clip_in,
                master_clip_in_all,
                crazy_clip_in,
                crazy_clip_in_all
            );
        }
    } else if FINDER_NATIVE_ACTIVE_SEEN && master_native != crazy_native {
        // Once the native move has started, one hand leaving its status before
        // its partner is an incomplete compound transition. Abort and let the
        // idempotent cleanup restore the battlefield rather than re-playing a
        // motion or forcing a surviving hand to continue alone.
        clear_finder_runtime_with_reason("native_status_mismatch");
        return;
    }

    FINDER_SYNC_FRAMES += 1;
    if !FINDER_NATIVE_ACTIVE_SEEN && FINDER_SYNC_FRAMES > 120 {
        clear_finder_runtime_with_reason("activation_timeout");
        return;
    }
    if FINDER_NATIVE_ACTIVE_SEEN && !master_native && !crazy_native {
        clear_finder_runtime_with_reason("normal_complete");
    }
}

#[inline(always)]
unsafe fn master_should_clamp_floor(boss_boma: *mut BattleObjectModuleAccessor) -> bool {
    if !MASTER_STATE[ENTRY_ID].controllable {
        return false;
    }
    let status = StatusModule::status_kind(boss_boma);
    status != *ITEM_MASTERHAND_STATUS_KIND_DOWN_START
        && status != *ITEM_MASTERHAND_STATUS_KIND_DOWN_FALL
        && status != *ITEM_MASTERHAND_STATUS_KIND_DOWN_LOOP
        && status != *ITEM_MASTERHAND_STATUS_KIND_DOWN_END
}

#[inline(always)]
unsafe fn crazy_should_clamp_floor(boss_boma: *mut BattleObjectModuleAccessor) -> bool {
    if !CRAZY_STATE[ENTRY_ID_2].controllable {
        return false;
    }
    let status = StatusModule::status_kind(boss_boma);
    status != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_START
        && status != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_FALL
        && status != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_LOOP
        && status != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_LANDING
        && status != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_END
}

#[inline(always)]
unsafe fn weapon_owner_is_player(lua_state: u64) -> bool {
    let owner_boma = sv_battle_object::module_accessor(owner_id(lua_state));
    !owner_boma.is_null() && WorkModule::is_flag(owner_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER)
}

#[inline(always)]
fn hand_player_control_flag(
    operation_cpu: Option<bool>,
    temporary_authority: bool,
) -> Option<bool> {
    if temporary_authority {
        None
    } else {
        operation_cpu.map(|cpu| !cpu)
    }
}

#[inline(always)]
unsafe fn configure_boss_owner_mode(
    boss_boma: *mut BattleObjectModuleAccessor,
    entry_id: usize,
) -> Option<bool> {
    if boss_boma.is_null() || entry_id >= 8 {
        return None;
    }
    WorkModule::set_int(boss_boma, entry_id as i32, ITEM_INSTANCE_WORK_INT_ENTRY_ID);
    let fighter_manager = boss_helpers::fighter_manager();
    let info = boss_helpers::fighter_information_entry(fighter_manager, entry_id);
    let operation_cpu = if info.is_null() {
        None
    } else {
        Some(FighterInformation::is_operation_cpu(info))
    };
    let temporary_authority = hand_team_authority_active_for_boma(boss_boma)
        || hand_entrance_owns_entry(entry_id, false)
        || hand_entrance_owns_entry(entry_id, true);
    // Spawn-time ownership may be unavailable; refresh it without breaking paired moves.
    let player_owned = hand_player_control_flag(operation_cpu, temporary_authority)?;
    if WorkModule::is_flag(boss_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER) != player_owned {
        WorkModule::set_flag(boss_boma, player_owned, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        crate::boss_log!(
            "[PB][MasterCrazy] entry={} player_owned={} owner_mode_refreshed=true",
            entry_id,
            player_owned
        );
    }
    Some(player_owned)
}

#[inline(always)]
fn hand_team_action_name(action: i32) -> &'static str {
    match action {
        HAND_TEAM_ACTION_BARK => "bark",
        HAND_TEAM_ACTION_PUNCH => "team_punch",
        HAND_TEAM_ACTION_SHOCK => "electric_shock",
        HAND_TEAM_ACTION_LASER => "double_finger_beam",
        HAND_TEAM_ACTION_SCRATCH => "scratch",
        HAND_TEAM_ACTION_FINDER => "finder",
        _ => "none",
    }
}

#[inline(always)]
unsafe fn shared_hand_action(entry: usize) -> i32 {
    if entry >= 8 {
        return 0;
    }
    if FINDER && (entry == FINDER_MASTER_ENTRY || entry == FINDER_CRAZY_ENTRY) {
        HAND_TEAM_ACTION_FINDER
    } else if BARK[entry] {
        HAND_TEAM_ACTION_BARK
    } else if PUNCH[entry] {
        HAND_TEAM_ACTION_PUNCH
    } else if SHOCK[entry] {
        HAND_TEAM_ACTION_SHOCK
    } else if LASER[entry] {
        HAND_TEAM_ACTION_LASER
    } else if SCRATCH_BLOW[entry] {
        HAND_TEAM_ACTION_SCRATCH
    } else {
        0
    }
}

#[inline(always)]
fn sync_hand_team_signal(flags: &mut [bool; 8], master_entry: usize, crazy_entry: usize) {
    if master_entry >= flags.len() || crazy_entry >= flags.len() || master_entry == crazy_entry {
        return;
    }
    // Completion by either participant must not leave the other replaying its command.
    let active = flags[master_entry] && flags[crazy_entry];
    flags[master_entry] = active;
    flags[crazy_entry] = active;
}

#[inline(always)]
unsafe fn hand_team_action_statuses(action: i32) -> (i32, i32) {
    match action {
        HAND_TEAM_ACTION_BARK => (
            *ITEM_MASTERHAND_STATUS_KIND_BARK,
            *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
        ),
        HAND_TEAM_ACTION_PUNCH => (
            *ITEM_MASTERHAND_STATUS_KIND_GOOPAA,
            *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
        ),
        HAND_TEAM_ACTION_SHOCK => (
            *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK_START,
            *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
        ),
        HAND_TEAM_ACTION_LASER => (
            *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START,
            *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
        ),
        HAND_TEAM_ACTION_SCRATCH => (
            *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW_START,
            *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_START,
        ),
        HAND_TEAM_ACTION_FINDER => (
            *ITEM_MASTERHAND_STATUS_KIND_FINDER,
            *ITEM_CRAZYHAND_STATUS_KIND_FINDER,
        ),
        _ => (-1, -1),
    }
}

#[inline(always)]
unsafe fn hand_team_authority_active_for_boma(boma: *mut BattleObjectModuleAccessor) -> bool {
    if !HAND_TEAM_AUTHORITY_ACTIVE || boma.is_null() {
        return false;
    }
    (HAND_TEAM_MASTER_ID != 0
        && sv_battle_object::is_active(HAND_TEAM_MASTER_ID)
        && sv_battle_object::module_accessor(HAND_TEAM_MASTER_ID) == boma)
        || (HAND_TEAM_CRAZY_ID != 0
            && sv_battle_object::is_active(HAND_TEAM_CRAZY_ID)
            && sv_battle_object::module_accessor(HAND_TEAM_CRAZY_ID) == boma)
}

#[inline(always)]
unsafe fn sync_hand_team_bark_partner(crazy_boma: *mut BattleObjectModuleAccessor) -> bool {
    if HAND_TEAM_ACTION != HAND_TEAM_ACTION_BARK
        || !hand_team_authority_active_for_boma(crazy_boma)
        || HAND_TEAM_MASTER_ID == 0
        || !sv_battle_object::is_active(HAND_TEAM_MASTER_ID)
    {
        return false;
    }

    let master_boma = sv_battle_object::module_accessor(HAND_TEAM_MASTER_ID);
    if master_boma.is_null()
        || MotionModule::motion_kind(master_boma) != smash::hash40("bark")
        || MotionModule::motion_kind(crazy_boma) != smash::hash40("bark")
    {
        return false;
    }

    let master_rate = MotionModule::rate(master_boma);
    if master_rate.is_finite()
        && master_rate >= 0.0
        && (MotionModule::rate(crazy_boma) - master_rate).abs() > HAND_TEAM_BARK_FRAME_EPSILON
    {
        MotionModule::set_rate(crazy_boma, master_rate);
        ItemMotionAnimcmdModuleImpl::set_fix_rate(crazy_boma, master_rate);
    }

    if let Some(target_frame) = bark_partner_frame_correction(
        MotionModule::frame(master_boma),
        MotionModule::frame(crazy_boma),
        MotionModule::end_frame(crazy_boma),
    ) {
        // Master owns the hitbox and therefore the impact pause. Keep Crazy's
        // cosmetic motion on that same clock without replaying animation commands.
        MotionModule::set_frame(crazy_boma, target_frame, false);
    }

    true
}

#[inline(always)]
unsafe fn begin_hand_team_authority(
    action: i32,
    initiator_entry: usize,
    master_entry: usize,
    master_boma: *mut BattleObjectModuleAccessor,
    crazy_entry: usize,
    crazy_boma: *mut BattleObjectModuleAccessor,
) -> bool {
    if action == 0
        || (initiator_entry != master_entry && initiator_entry != crazy_entry)
        || master_entry >= 8
        || crazy_entry >= 8
        || master_boma.is_null()
        || crazy_boma.is_null()
        || !sv_battle_object::is_active(BOSS_ID[master_entry])
        || !sv_battle_object::is_active(BOSS_ID_2[crazy_entry])
        // Item team metadata is not the pair authority. These are held boss
        // objects; the hidden fighter hosts carry the actual player teams.
        || !hand_partner_allowed(master_entry, crazy_entry, hand_host_team(master_entry), hand_host_team(crazy_entry), None)
    {
        return false;
    }

    if HAND_TEAM_AUTHORITY_ACTIVE {
        return HAND_TEAM_MASTER_ID == BOSS_ID[master_entry]
            && HAND_TEAM_CRAZY_ID == BOSS_ID_2[crazy_entry]
            && HAND_TEAM_ACTION == action;
    }

    let master_player_was_set = WorkModule::is_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    let crazy_player_was_set = WorkModule::is_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    let requested = hand_team_action_statuses(action);
    let fighter_manager = boss_helpers::fighter_manager();
    let master_cpu = !fighter_manager.is_null()
        && boss_helpers::is_operation_cpu_entry(fighter_manager, master_entry);
    let crazy_cpu = !fighter_manager.is_null()
        && boss_helpers::is_operation_cpu_entry(fighter_manager, crazy_entry);

    BARK[master_entry] = BARK[initiator_entry];
    BARK[crazy_entry] = BARK[initiator_entry];
    PUNCH[master_entry] = PUNCH[initiator_entry];
    PUNCH[crazy_entry] = PUNCH[initiator_entry];
    SHOCK[master_entry] = SHOCK[initiator_entry];
    SHOCK[crazy_entry] = SHOCK[initiator_entry];
    LASER[master_entry] = LASER[initiator_entry];
    LASER[crazy_entry] = LASER[initiator_entry];
    SCRATCH_BLOW[master_entry] = SCRATCH_BLOW[initiator_entry];
    SCRATCH_BLOW[crazy_entry] = SCRATCH_BLOW[initiator_entry];
    HAND_TEAM_AUTHORITY_ACTIVE = true;
    HAND_TEAM_ACTION = action;
    HAND_TEAM_INITIATOR_ENTRY = initiator_entry;
    HAND_TEAM_MASTER_ENTRY = master_entry;
    HAND_TEAM_CRAZY_ENTRY = crazy_entry;
    let master_id = BOSS_ID[master_entry];
    let crazy_id = BOSS_ID_2[crazy_entry];
    HAND_TEAM_MASTER_ID = master_id;
    HAND_TEAM_CRAZY_ID = crazy_id;
    HAND_TEAM_MASTER_PLAYER_WAS_SET = master_player_was_set;
    HAND_TEAM_CRAZY_PLAYER_WAS_SET = crazy_player_was_set;
    HAND_TEAM_REQUESTED_MASTER_STATUS = requested.0;
    HAND_TEAM_REQUESTED_CRAZY_STATUS = requested.1;
    HAND_TEAM_LAST_STATUS_SIGNATURE = u64::MAX;

    // The native item status is still the source of the animation/action. The
    // temporary player-owner flag only prevents an operation-CPU item from
    // immediately handing the synchronized status back to its generic AI.
    WorkModule::on_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    WorkModule::on_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    WorkModule::set_int(
        master_boma,
        master_entry as i32,
        ITEM_INSTANCE_WORK_INT_ENTRY_ID,
    );
    WorkModule::set_int(
        crazy_boma,
        crazy_entry as i32,
        ITEM_INSTANCE_WORK_INT_ENTRY_ID,
    );

    crate::boss_log!(
        "[PB][HandTeam] request action={} initiator_entry={} master_entry={} crazy_entry={} master_cpu={} crazy_cpu={} master_object=0x{:x} crazy_object=0x{:x} pre_status=master:{} crazy:{} pre_motion=master:0x{:x} crazy:0x{:x} requested_status=master:{} crazy:{} temporary_ai_suppression=true prior_player_flag=master:{} crazy:{} activation_result=authority_acquired",
        hand_team_action_name(action),
        initiator_entry,
        master_entry,
        crazy_entry,
        master_cpu,
        crazy_cpu,
        master_id,
        crazy_id,
        StatusModule::status_kind(master_boma),
        StatusModule::status_kind(crazy_boma),
        MotionModule::motion_kind(master_boma),
        MotionModule::motion_kind(crazy_boma),
        requested.0,
        requested.1,
        master_player_was_set,
        crazy_player_was_set
    );
    true
}

#[inline(always)]
unsafe fn log_hand_team_status() {
    if !HAND_TEAM_AUTHORITY_ACTIVE {
        return;
    }
    let snapshot = hand_team_log_snapshot();
    let master_boma = if snapshot.master_id != 0 && sv_battle_object::is_active(snapshot.master_id)
    {
        sv_battle_object::module_accessor(snapshot.master_id)
    } else {
        core::ptr::null_mut()
    };
    let crazy_boma = if snapshot.crazy_id != 0 && sv_battle_object::is_active(snapshot.crazy_id) {
        sv_battle_object::module_accessor(snapshot.crazy_id)
    } else {
        core::ptr::null_mut()
    };
    if master_boma.is_null() || crazy_boma.is_null() {
        return;
    }

    let master_status = StatusModule::status_kind(master_boma);
    let crazy_status = StatusModule::status_kind(crazy_boma);
    let master_motion = MotionModule::motion_kind(master_boma);
    let crazy_motion = MotionModule::motion_kind(crazy_boma);
    let signature = (master_status as u32 as u64)
        ^ ((crazy_status as u32 as u64) << 17)
        ^ (master_motion.rotate_left(7))
        ^ (crazy_motion.rotate_left(23));
    if signature == HAND_TEAM_LAST_STATUS_SIGNATURE {
        return;
    }
    HAND_TEAM_LAST_STATUS_SIGNATURE = signature;
    crate::boss_log!(
        "[PB][HandTeam] active=true action={} initiator_entry={} master_entry={} crazy_entry={} master_object=0x{:x} crazy_object=0x{:x} requested_master_status={} requested_crazy_status={} observed_master_status={} observed_crazy_status={} observed_master_motion=0x{:x} observed_crazy_motion=0x{:x} temporary_ai_suppression=true",
        hand_team_action_name(snapshot.action),
        snapshot.initiator_entry,
        snapshot.master_entry,
        snapshot.crazy_entry,
        snapshot.master_id,
        snapshot.crazy_id,
        snapshot.requested_master_status,
        snapshot.requested_crazy_status,
        master_status,
        crazy_status,
        master_motion,
        crazy_motion
    );
}

#[inline(always)]
unsafe fn release_hand_team_authority(reason: &str) {
    if !HAND_TEAM_AUTHORITY_ACTIVE {
        return;
    }

    let master_id = HAND_TEAM_MASTER_ID;
    let crazy_id = HAND_TEAM_CRAZY_ID;
    let master_entry = HAND_TEAM_MASTER_ENTRY;
    let crazy_entry = HAND_TEAM_CRAZY_ENTRY;
    let initiator_entry = HAND_TEAM_INITIATOR_ENTRY;
    let action = HAND_TEAM_ACTION;
    let master_was_player = HAND_TEAM_MASTER_PLAYER_WAS_SET;
    let crazy_was_player = HAND_TEAM_CRAZY_PLAYER_WAS_SET;
    let master_boma = if master_id != 0 && sv_battle_object::is_active(master_id) {
        sv_battle_object::module_accessor(master_id)
    } else {
        core::ptr::null_mut()
    };
    let crazy_boma = if crazy_id != 0 && sv_battle_object::is_active(crazy_id) {
        sv_battle_object::module_accessor(crazy_id)
    } else {
        core::ptr::null_mut()
    };
    if !master_boma.is_null() {
        if master_was_player {
            WorkModule::on_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        } else {
            WorkModule::off_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        }
    }
    if !crazy_boma.is_null() {
        if crazy_was_player {
            WorkModule::on_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        } else {
            WorkModule::off_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        }
    }

    let fighter_manager = boss_helpers::fighter_manager();
    if !fighter_manager.is_null() {
        if master_entry < 8 {
            MASTER_STATE[master_entry].controllable =
                !boss_helpers::is_operation_cpu_entry(fighter_manager, master_entry);
        }
        if crazy_entry < 8 {
            CRAZY_STATE[crazy_entry].controllable =
                !boss_helpers::is_operation_cpu_entry(fighter_manager, crazy_entry);
        }
    }

    crate::boss_log!(
        "[PB][HandTeam] exit action={} initiator_entry={} master_entry={} crazy_entry={} master_object=0x{:x} crazy_object=0x{:x} reason={} observed_status=master:{} crazy:{} temporary_ai_suppression=false restored_player_flag=master:{} crazy:{}",
        hand_team_action_name(action),
        initiator_entry,
        master_entry,
        crazy_entry,
        master_id,
        crazy_id,
        reason,
        if master_boma.is_null() { -1 } else { StatusModule::status_kind(master_boma) },
        if crazy_boma.is_null() { -1 } else { StatusModule::status_kind(crazy_boma) },
        master_was_player,
        crazy_was_player
    );

    for entry in [master_entry, crazy_entry] {
        if entry < 8 {
            BARK[entry] = false;
            PUNCH[entry] = false;
            SHOCK[entry] = false;
            LASER[entry] = false;
            SCRATCH_BLOW[entry] = false;
        }
    }
    HAND_TEAM_AUTHORITY_ACTIVE = false;
    HAND_TEAM_ACTION = 0;
    HAND_TEAM_INITIATOR_ENTRY = usize::MAX;
    HAND_TEAM_MASTER_ENTRY = usize::MAX;
    HAND_TEAM_CRAZY_ENTRY = usize::MAX;
    HAND_TEAM_MASTER_ID = 0;
    HAND_TEAM_CRAZY_ID = 0;
    HAND_TEAM_MASTER_PLAYER_WAS_SET = false;
    HAND_TEAM_CRAZY_PLAYER_WAS_SET = false;
    HAND_TEAM_REQUESTED_MASTER_STATUS = -1;
    HAND_TEAM_REQUESTED_CRAZY_STATUS = -1;
    HAND_TEAM_LAST_STATUS_SIGNATURE = u64::MAX;
}

#[inline(always)]
unsafe fn release_hand_entrance_authority(reason: &str) {
    if !HAND_ENTRANCE_AUTHORITY_ACTIVE {
        return;
    }

    let master_id = HAND_ENTRANCE_MASTER_ID;
    let crazy_id = HAND_ENTRANCE_CRAZY_ID;
    let master_entry = HAND_ENTRANCE_MASTER_ENTRY;
    let crazy_entry = HAND_ENTRANCE_CRAZY_ENTRY;
    let phase = HAND_ENTRANCE_PHASE;
    let master_was_player = HAND_ENTRANCE_MASTER_PLAYER_WAS_SET;
    let crazy_was_player = HAND_ENTRANCE_CRAZY_PLAYER_WAS_SET;
    let master_boma = if master_id != 0 && sv_battle_object::is_active(master_id) {
        sv_battle_object::module_accessor(master_id)
    } else {
        core::ptr::null_mut()
    };
    let crazy_boma = if crazy_id != 0 && sv_battle_object::is_active(crazy_id) {
        sv_battle_object::module_accessor(crazy_id)
    } else {
        core::ptr::null_mut()
    };

    if !master_boma.is_null() {
        if master_was_player {
            WorkModule::on_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        } else {
            WorkModule::off_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        }
    }
    if !crazy_boma.is_null() {
        if crazy_was_player {
            WorkModule::on_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        } else {
            WorkModule::off_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
        }
    }

    crate::boss_log!(
        "[PB][HandEntrance] exit master_entry={} crazy_entry={} master_object=0x{:x} crazy_object=0x{:x} reason={} phase={} observed_status=master:{} crazy:{} observed_motion=master:0x{:x} crazy:0x{:x} position=master:({:.2},{:.2},{:.2}) crazy:({:.2},{:.2},{:.2}) authority_restored=true",
        master_entry,
        crazy_entry,
        master_id,
        crazy_id,
        reason,
        phase,
        if master_boma.is_null() { -1 } else { StatusModule::status_kind(master_boma) },
        if crazy_boma.is_null() { -1 } else { StatusModule::status_kind(crazy_boma) },
        if master_boma.is_null() { 0 } else { MotionModule::motion_kind(master_boma) },
        if crazy_boma.is_null() { 0 } else { MotionModule::motion_kind(crazy_boma) },
        if master_boma.is_null() { 0.0 } else { PostureModule::pos_x(master_boma) },
        if master_boma.is_null() { 0.0 } else { PostureModule::pos_y(master_boma) },
        if master_boma.is_null() { 0.0 } else { PostureModule::pos_z(master_boma) },
        if crazy_boma.is_null() { 0.0 } else { PostureModule::pos_x(crazy_boma) },
        if crazy_boma.is_null() { 0.0 } else { PostureModule::pos_y(crazy_boma) },
        if crazy_boma.is_null() { 0.0 } else { PostureModule::pos_z(crazy_boma) },
    );

    HAND_ENTRANCE_AUTHORITY_ACTIVE = false;
    HAND_ENTRANCE_MASTER_ENTRY = usize::MAX;
    HAND_ENTRANCE_CRAZY_ENTRY = usize::MAX;
    HAND_ENTRANCE_MASTER_ID = 0;
    HAND_ENTRANCE_CRAZY_ID = 0;
    HAND_ENTRANCE_MASTER_PLAYER_WAS_SET = false;
    HAND_ENTRANCE_CRAZY_PLAYER_WAS_SET = false;
    HAND_ENTRANCE_MASTER_SEEN = false;
    HAND_ENTRANCE_CRAZY_SEEN = false;
    HAND_ENTRANCE_MASTER_STATUS_ACCEPTED = false;
    HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED = false;
    HAND_ENTRANCE_TICKS = 0;
    HAND_ENTRANCE_LAST_SIGNATURE = u64::MAX;
    HAND_ENTRANCE_RESET_SUPPRESSION_LOGGED = false;
    HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK = -1;
    HAND_ENTRANCE_PHASE = HAND_ENTRANCE_PHASE_IDLE;
    HAND_ENTRANCE_DONE = true;
    HAND_ENTRANCE_ANCHOR_VALID = false;
    HAND_ENTRANCE_ANCHOR_X = 0.0;
    HAND_ENTRANCE_ANCHOR_Y = 0.0;
    HAND_ENTRANCE_ANCHOR_Z = 0.0;
}

#[inline(always)]
unsafe fn find_hand_entrance_pair() -> Option<(
    usize,
    u32,
    *mut BattleObjectModuleAccessor,
    usize,
    u32,
    *mut BattleObjectModuleAccessor,
)> {
    if sv_information::is_ready_go() || HAND_ENTRANCE_DONE {
        return None;
    }
    let fighter_manager = boss_helpers::fighter_manager();
    if !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager) {
        return None;
    }
    if boss_helpers::is_boss_preview_stage(smash::app::stage::get_stage_id()) {
        return None;
    }

    let entry_motion = smash::hash40("entry2");
    for master_entry in 0..8 {
        let master_id = BOSS_ID[master_entry];
        if master_id == 0 || !sv_battle_object::is_active(master_id) {
            continue;
        }
        let master_boma = sv_battle_object::module_accessor(master_id);
        if master_boma.is_null()
            || smash::app::utility::get_kind(&mut *master_boma) != *ITEM_KIND_MASTERHAND
        {
            continue;
        }
        let master_status = StatusModule::status_kind(master_boma);
        let master_motion = MotionModule::motion_kind(master_boma);
        let master_is_entering =
            master_status == *ITEM_STATUS_KIND_ENTRY || master_motion == entry_motion;
        let master_is_safe_wait = master_cpu_wait_family_status(master_status);

        for crazy_entry in 0..8 {
            let crazy_id = BOSS_ID_2[crazy_entry];
            if crazy_id == 0 || !sv_battle_object::is_active(crazy_id) {
                continue;
            }
            let crazy_boma = sv_battle_object::module_accessor(crazy_id);
            if crazy_boma.is_null()
                || smash::app::utility::get_kind(&mut *crazy_boma) != *ITEM_KIND_CRAZYHAND
                || !hand_partner_allowed(
                    master_entry,
                    crazy_entry,
                    hand_host_team(master_entry),
                    hand_host_team(crazy_entry),
                    None,
                )
            {
                continue;
            }
            let crazy_status = StatusModule::status_kind(crazy_boma);
            let crazy_motion = MotionModule::motion_kind(crazy_boma);
            let crazy_is_entering =
                crazy_status == *ITEM_STATUS_KIND_ENTRY || crazy_motion == entry_motion;
            let crazy_is_safe_wait = crazy_cpu_wait_family_status(crazy_status);

            // One hand can advance into its native wait state before the
            // partner item is acquired. Only accept that ordering while the
            // other hand is still entering, so a completed entrance cannot
            // be retriggered on subsequent pre-Ready-Go frames.
            if (master_is_entering || (master_is_safe_wait && crazy_is_entering))
                && (crazy_is_entering || (crazy_is_safe_wait && master_is_entering))
            {
                return Some((
                    master_entry,
                    master_id,
                    master_boma,
                    crazy_entry,
                    crazy_id,
                    crazy_boma,
                ));
            }
        }
    }
    None
}

/// Entry2 is authored for the native boss presentation and does not guarantee
/// that an item acquired on a normal stage starts inside that stage's camera.
/// Rebase the pair only when the current item positions are outside the live
/// dead range, preserving their relative spacing and using the current hidden
/// host as the stage-local anchor when it is valid.
#[inline(always)]
unsafe fn anchor_hand_entrance_pair(
    master_boma: *mut BattleObjectModuleAccessor,
    crazy_boma: *mut BattleObjectModuleAccessor,
    host_boma: *mut BattleObjectModuleAccessor,
    lua_state: u64,
    force_stage_center: bool,
) {
    if master_boma.is_null() || crazy_boma.is_null() {
        return;
    }

    let master_before = Vector3f {
        x: PostureModule::pos_x(master_boma),
        y: PostureModule::pos_y(master_boma),
        z: PostureModule::pos_z(master_boma),
    };
    let crazy_before = Vector3f {
        x: PostureModule::pos_x(crazy_boma),
        y: PostureModule::pos_y(crazy_boma),
        z: PostureModule::pos_z(crazy_boma),
    };
    let range = dead_range(lua_state);
    // dead_range is ordered as left, right, top, bottom.  Treating the first
    // two fields as symmetric extents can put the native Entry2 pair outside
    // the current stage camera on asymmetric stages.
    let range_width = range.y - range.x;
    let range_height = range.z - range.w;
    if !range.x.is_finite()
        || !range.y.is_finite()
        || !range.z.is_finite()
        || !range.w.is_finite()
        || range_width <= 1.0
        || range_height <= 1.0
        || !master_before.x.is_finite()
        || !master_before.y.is_finite()
        || !crazy_before.x.is_finite()
        || !crazy_before.y.is_finite()
    {
        let anchor_tick = HAND_ENTRANCE_TICKS;
        if HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK != anchor_tick
            && (anchor_tick <= 1 || anchor_tick % 15 == 0)
        {
            HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK = anchor_tick;
            crate::boss_log!(
                "[PB][HandEntrance] position_anchor skipped reason=invalid_range_or_position master_pos=({:.2},{:.2},{:.2}) crazy_pos=({:.2},{:.2},{:.2}) dead_range=({:.2},{:.2},{:.2},{:.2})",
                master_before.x,
                master_before.y,
                master_before.z,
                crazy_before.x,
                crazy_before.y,
                crazy_before.z,
                range.x,
                range.y,
                range.z,
                range.w
            );
        }
        return;
    }

    let center = Vector3f {
        x: (master_before.x + crazy_before.x) * 0.5,
        y: (master_before.y + crazy_before.y) * 0.5,
        z: (master_before.z + crazy_before.z) * 0.5,
    };
    let half_width = (master_before.x - crazy_before.x).abs() * 0.5;
    let half_height = (master_before.y - crazy_before.y).abs() * 0.5;
    let margin_x = range_width * 0.10;
    let margin_y = range_height * 0.10;
    let visible_left = range.x + margin_x;
    let visible_right = range.y - margin_x;
    let visible_bottom = range.w + margin_y;
    let visible_top = range.z - margin_y;
    let pair_min_x = visible_left + half_width;
    let pair_max_x = visible_right - half_width;
    let pair_min_y = visible_bottom + half_height;
    let pair_max_y = visible_top - half_height;
    let pair_fits = pair_min_x <= pair_max_x && pair_min_y <= pair_max_y;
    let pair_outside = !pair_fits
        || center.x < pair_min_x
        || center.x > pair_max_x
        || center.y < pair_min_y
        || center.y > pair_max_y;

    let host_anchor = if HAND_ENTRANCE_ANCHOR_VALID {
        Vector3f {
            x: HAND_ENTRANCE_ANCHOR_X,
            y: HAND_ENTRANCE_ANCHOR_Y,
            z: HAND_ENTRANCE_ANCHOR_Z,
        }
    } else if !host_boma.is_null() {
        Vector3f {
            x: PostureModule::pos_x(host_boma),
            y: PostureModule::pos_y(host_boma),
            z: PostureModule::pos_z(host_boma),
        }
    } else {
        Vector3f {
            x: (range.x + range.y) * 0.5,
            y: (range.z + range.w) * 0.5,
            z: center.z,
        }
    };
    let host_is_finite =
        host_anchor.x.is_finite() && host_anchor.y.is_finite() && host_anchor.z.is_finite();
    let stage_center = Vector3f {
        x: (range.x + range.y) * 0.5,
        y: (range.z + range.w) * 0.5,
        z: center.z,
    };
    let anchor = if host_is_finite {
        host_anchor
    } else {
        stage_center
    };
    // A newly acquired pair can inherit the native boss-stage separation. If
    // that separation is larger than the current stage's visible area, merely
    // translating both objects preserves an off-screen pair. Derive a safe
    // temporary separation from the live range instead; this changes only the
    // bounded Entry2 presentation transform and never changes collision data.
    let safe_half_width = ((visible_right - visible_left) * 0.32).max(1.0);
    let safe_half_height = ((visible_top - visible_bottom) * 0.18).max(1.0);
    let temporary_half_width = if pair_fits {
        half_width
    } else {
        safe_half_width
    };
    let temporary_half_height = if pair_fits {
        half_height
    } else {
        safe_half_height
    };
    let target_center = if force_stage_center {
        // Prefer the stable hidden-host anchor when it is available. The
        // native Entry2 motion is authored around the host/presentation
        // origin, while the dead-area midpoint can be outside the active
        // camera on normal and custom stages. Clamp either anchor to the
        // current live range so this remains stage-agnostic.
        let preferred_center = if HAND_ENTRANCE_ANCHOR_VALID || !host_boma.is_null() {
            anchor
        } else {
            stage_center
        };
        if pair_fits {
            Vector3f {
                x: preferred_center.x.clamp(pair_min_x, pair_max_x),
                y: preferred_center.y.clamp(pair_min_y, pair_max_y),
                z: preferred_center.z,
            }
        } else {
            Vector3f {
                x: preferred_center.x.clamp(
                    visible_left + safe_half_width,
                    visible_right - safe_half_width,
                ),
                y: preferred_center.y.clamp(
                    visible_bottom + safe_half_height,
                    visible_top - safe_half_height,
                ),
                z: preferred_center.z,
            }
        }
    } else if pair_fits {
        Vector3f {
            x: anchor.x.clamp(pair_min_x, pair_max_x),
            y: anchor.y.clamp(pair_min_y, pair_max_y),
            z: anchor.z,
        }
    } else {
        Vector3f {
            x: anchor.x.clamp(
                visible_left + safe_half_width,
                visible_right - safe_half_width,
            ),
            y: anchor.y.clamp(
                visible_bottom + safe_half_height,
                visible_top - safe_half_height,
            ),
            z: anchor.z,
        }
    };

    let mut master_after = master_before;
    let mut crazy_after = crazy_before;
    let mut rebased = false;
    let mut recomposed = false;
    if force_stage_center || pair_outside {
        if !pair_fits {
            let horizontal_pair = (master_before.x - crazy_before.x).abs()
                >= (master_before.y - crazy_before.y).abs();
            let master_side = if master_before.x >= crazy_before.x {
                1.0
            } else {
                -1.0
            };
            let master_vertical = if master_before.y >= crazy_before.y {
                1.0
            } else {
                -1.0
            };
            master_after.x = target_center.x
                + if horizontal_pair {
                    master_side * temporary_half_width
                } else {
                    0.0
                };
            crazy_after.x = target_center.x
                - if horizontal_pair {
                    master_side * temporary_half_width
                } else {
                    0.0
                };
            master_after.y = target_center.y
                + if horizontal_pair {
                    0.0
                } else {
                    master_vertical * temporary_half_height
                };
            crazy_after.y = target_center.y
                - if horizontal_pair {
                    0.0
                } else {
                    master_vertical * temporary_half_height
                };
            master_after.z = target_center.z;
            crazy_after.z = target_center.z;
            recomposed = true;
        } else {
            let delta = Vector3f {
                x: target_center.x - center.x,
                y: target_center.y - center.y,
                z: target_center.z - center.z,
            };
            master_after.x += delta.x;
            master_after.y += delta.y;
            master_after.z += delta.z;
            crazy_after.x += delta.x;
            crazy_after.y += delta.y;
            crazy_after.z += delta.z;
        }
        PostureModule::set_pos(master_boma, &master_after);
        PostureModule::set_pos(crazy_boma, &crazy_after);
        rebased = true;
    }

    let anchor_tick = HAND_ENTRANCE_TICKS;
    if HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK != anchor_tick
        && (anchor_tick <= 1 || anchor_tick % 15 == 0)
    {
        HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK = anchor_tick;
        crate::boss_log!(
            "[PB][HandEntrance] position_anchor rebased={} recomposed={} force_stage_center={} pair_outside={} pair_fits={} anchor=({:.2},{:.2},{:.2}) dead_range=({:.2},{:.2},{:.2},{:.2}) master_before=({:.2},{:.2},{:.2}) crazy_before=({:.2},{:.2},{:.2}) master_after=({:.2},{:.2},{:.2}) crazy_after=({:.2},{:.2},{:.2})",
            rebased,
            recomposed,
            force_stage_center,
            pair_outside,
            pair_fits,
            target_center.x,
            target_center.y,
            target_center.z,
            range.x,
            range.y,
            range.z,
            range.w,
            master_before.x,
            master_before.y,
            master_before.z,
            crazy_before.x,
            crazy_before.y,
            crazy_before.z,
            master_after.x,
            master_after.y,
            master_after.z,
            crazy_after.x,
            crazy_after.y,
            crazy_after.z
        );
    }
}

/// Return true while the coordinator owns an entrance claim. Spawn bookkeeping
/// must not reset the shared HandTeam state after both native Entry2 objects
/// have been accepted, even if a transient native activity read is stale.
#[inline(always)]
unsafe fn hand_entrance_authority_claimed() -> bool {
    HAND_ENTRANCE_AUTHORITY_ACTIVE && HAND_ENTRANCE_MASTER_ID != 0 && HAND_ENTRANCE_CRAZY_ID != 0
}

#[inline(always)]
unsafe fn hand_entrance_owns_entry(entry_id: usize, crazy: bool) -> bool {
    // The per-host reset path must not revoke a valid entrance merely because
    // native status processing temporarily makes a kind/activity read stale.
    // hand_entrance_step performs the authoritative live-object check and
    // releases the claim if either object is genuinely gone.
    if !hand_entrance_authority_claimed() {
        return false;
    }
    if crazy {
        HAND_ENTRANCE_CRAZY_ENTRY == entry_id
    } else {
        HAND_ENTRANCE_MASTER_ENTRY == entry_id
    }
}

#[inline(always)]
unsafe fn hide_hand_host_entry_articles(host_boma: *mut BattleObjectModuleAccessor) {
    // DOKAN is the entrance pipe; PUMP is FLUDD, not the pipe.
    for article in [
        *FIGHTER_MARIO_GENERATE_ARTICLE_DOKAN,
        *FIGHTER_MARIO_GENERATE_ARTICLE_PUMP,
    ] {
        if ArticleModule::is_exist(host_boma, article) {
            ArticleModule::set_visibility_whole(
                host_boma,
                article,
                false,
                smash::app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL),
            );
        }
    }
}

#[inline(always)]
unsafe fn begin_hand_entrance_authority(
    master_entry: usize,
    master_id: u32,
    master_boma: *mut BattleObjectModuleAccessor,
    crazy_entry: usize,
    crazy_id: u32,
    crazy_boma: *mut BattleObjectModuleAccessor,
    lua_state: u64,
    host_boma: *mut BattleObjectModuleAccessor,
) {
    if HAND_ENTRANCE_AUTHORITY_ACTIVE {
        return;
    }

    HAND_ENTRANCE_AUTHORITY_ACTIVE = true;
    HAND_ENTRANCE_PHASE = HAND_ENTRANCE_PHASE_REQUESTED;
    HAND_ENTRANCE_MASTER_ENTRY = master_entry;
    HAND_ENTRANCE_CRAZY_ENTRY = crazy_entry;
    HAND_ENTRANCE_MASTER_ID = master_id;
    HAND_ENTRANCE_CRAZY_ID = crazy_id;
    HAND_ENTRANCE_MASTER_PLAYER_WAS_SET =
        WorkModule::is_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    HAND_ENTRANCE_CRAZY_PLAYER_WAS_SET =
        WorkModule::is_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    HAND_ENTRANCE_MASTER_SEEN = MotionModule::motion_kind(master_boma) == smash::hash40("entry2");
    HAND_ENTRANCE_CRAZY_SEEN = MotionModule::motion_kind(crazy_boma) == smash::hash40("entry2");
    HAND_ENTRANCE_MASTER_STATUS_ACCEPTED =
        StatusModule::status_kind(master_boma) == *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT;
    HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED =
        StatusModule::status_kind(crazy_boma) == *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT;
    HAND_ENTRANCE_TICKS = 0;
    HAND_ENTRANCE_LAST_SIGNATURE = u64::MAX;
    HAND_ENTRANCE_RESET_SUPPRESSION_LOGGED = false;
    HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK = -1;

    if !host_boma.is_null() {
        let host_x = PostureModule::pos_x(host_boma);
        let host_y = PostureModule::pos_y(host_boma);
        let host_z = PostureModule::pos_z(host_boma);
        if host_x.is_finite() && host_y.is_finite() && host_z.is_finite() {
            HAND_ENTRANCE_ANCHOR_VALID = true;
            HAND_ENTRANCE_ANCHOR_X = host_x;
            HAND_ENTRANCE_ANCHOR_Y = host_y;
            HAND_ENTRANCE_ANCHOR_Z = host_z;
        } else {
            HAND_ENTRANCE_ANCHOR_VALID = false;
        }
    } else {
        HAND_ENTRANCE_ANCHOR_VALID = false;
    }

    let fighter_manager = boss_helpers::fighter_manager();
    let master_cpu = boss_helpers::is_operation_cpu_entry(fighter_manager, master_entry);
    let crazy_cpu = boss_helpers::is_operation_cpu_entry(fighter_manager, crazy_entry);
    let pre_master_status = StatusModule::status_kind(master_boma);
    let pre_crazy_status = StatusModule::status_kind(crazy_boma);
    let pre_master_motion = MotionModule::motion_kind(master_boma);
    let pre_crazy_motion = MotionModule::motion_kind(crazy_boma);
    let master_status = *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT;
    let crazy_status = *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT;

    // Entry2 is authored for the native boss presentation scene. Start the
    // pair at the stable stage-local host anchor (clamped to the live range)
    // so its first camera-facing frame is not inherited from an off-stage
    // boss spawn coordinate.
    anchor_hand_entrance_pair(master_boma, crazy_boma, host_boma, lua_state, true);

    WorkModule::on_flag(master_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    WorkModule::on_flag(crazy_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
    WorkModule::set_int(
        master_boma,
        master_entry as i32,
        ITEM_INSTANCE_WORK_INT_ENTRY_ID,
    );
    WorkModule::set_int(
        crazy_boma,
        crazy_entry as i32,
        ITEM_INSTANCE_WORK_INT_ENTRY_ID,
    );
    StatusModule::change_status_request_from_script(master_boma, master_status, true);
    StatusModule::change_status_request_from_script(crazy_boma, crazy_status, true);
    MotionModule::change_motion(
        master_boma,
        Hash40::new("entry2"),
        0.0,
        1.0,
        false,
        0.0,
        false,
        false,
    );
    MotionModule::change_motion(
        crazy_boma,
        Hash40::new("entry2"),
        0.0,
        1.0,
        false,
        0.0,
        false,
        false,
    );
    MotionModule::set_rate(master_boma, 1.5);
    MotionModule::set_rate(crazy_boma, 1.5);
    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(master_boma, 1.5);
    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(crazy_boma, 1.5);

    // Entry2 may apply its authored translation when the status/motion is
    // accepted. Recheck the pair after that native setup, not only before it,
    // so the generic stage camera sees the same stage-local anchor.
    anchor_hand_entrance_pair(master_boma, crazy_boma, host_boma, lua_state, true);

    crate::boss_log!(
        "[PB][HandEntrance] request master_entry={} crazy_entry={} master_cpu={} crazy_cpu={} master_object=0x{:x} crazy_object=0x{:x} pre_status=master:{} crazy:{} pre_motion=master:0x{:x} crazy:0x{:x} requested_status=master:{} crazy:{} requested_motion=entry2 position=master:({:.2},{:.2},{:.2}) crazy:({:.2},{:.2},{:.2}) authority_acquired=true",
        master_entry,
        crazy_entry,
        master_cpu,
        crazy_cpu,
        master_id,
        crazy_id,
        pre_master_status,
        pre_crazy_status,
        pre_master_motion,
        pre_crazy_motion,
        master_status,
        crazy_status,
        PostureModule::pos_x(master_boma),
        PostureModule::pos_y(master_boma),
        PostureModule::pos_z(master_boma),
        PostureModule::pos_x(crazy_boma),
        PostureModule::pos_y(crazy_boma),
        PostureModule::pos_z(crazy_boma),
    );
}

/// Synchronize the native Master/Crazy entry2 animation after both item
/// objects exist. This closes the ordering gap where the two per-host frame
/// callbacks each saw only one hand during their own ENTRY branch.
pub unsafe fn hand_entrance_step(lua_state: u64, host_boma: *mut BattleObjectModuleAccessor) {
    if crate::any_post_match_pre_result() {
        return;
    }

    if HAND_ENTRANCE_AUTHORITY_ACTIVE {
        // The dispatcher visits both hidden hosts. Advance the coordinator's
        // clock from one canonical side only, otherwise a two-hand pair ages
        // twice as fast and can hit timeout/recovery paths inconsistently.
        let caller_entry = boss_helpers::entry_id(host_boma);
        let coordinator_tick = caller_entry == HAND_ENTRANCE_MASTER_ENTRY;
        if coordinator_tick {
            HAND_ENTRANCE_TICKS += 1;
        }
        let master_boma = if HAND_ENTRANCE_MASTER_ID != 0
            && sv_battle_object::is_active(HAND_ENTRANCE_MASTER_ID)
        {
            sv_battle_object::module_accessor(HAND_ENTRANCE_MASTER_ID)
        } else {
            core::ptr::null_mut()
        };
        let crazy_boma =
            if HAND_ENTRANCE_CRAZY_ID != 0 && sv_battle_object::is_active(HAND_ENTRANCE_CRAZY_ID) {
                sv_battle_object::module_accessor(HAND_ENTRANCE_CRAZY_ID)
            } else {
                core::ptr::null_mut()
            };
        let fighter_manager = boss_helpers::fighter_manager();
        if master_boma.is_null()
            || crazy_boma.is_null()
            || (!fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager))
        {
            release_hand_entrance_authority("transition_or_object_invalid");
            return;
        }

        let master_status = StatusModule::status_kind(master_boma);
        let crazy_status = StatusModule::status_kind(crazy_boma);
        let master_motion = MotionModule::motion_kind(master_boma);
        let crazy_motion = MotionModule::motion_kind(crazy_boma);
        let entry_motion = smash::hash40("entry2");
        HAND_ENTRANCE_MASTER_SEEN |= master_motion == entry_motion;
        HAND_ENTRANCE_CRAZY_SEEN |= crazy_motion == entry_motion;
        HAND_ENTRANCE_MASTER_STATUS_ACCEPTED |=
            master_status == *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT;
        HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED |=
            crazy_status == *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT;
        let entrance_was_active = HAND_ENTRANCE_PHASE == HAND_ENTRANCE_PHASE_ACTIVE;
        if HAND_ENTRANCE_MASTER_SEEN
            && HAND_ENTRANCE_CRAZY_SEEN
            && HAND_ENTRANCE_MASTER_STATUS_ACCEPTED
            && HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED
        {
            HAND_ENTRANCE_PHASE = HAND_ENTRANCE_PHASE_ACTIVE;
            if !entrance_was_active {
                let snapshot = hand_entrance_log_snapshot();
                crate::boss_log!(
                    "[PB][HandEntrance] phase=active master_entry={} crazy_entry={} master_object=0x{:x} crazy_object=0x{:x} observed_status=master:{} crazy:{} observed_motion=master:0x{:x} crazy:0x{:x}",
                    snapshot.master_entry,
                    snapshot.crazy_entry,
                    snapshot.master_id,
                    snapshot.crazy_id,
                    master_status,
                    crazy_status,
                    master_motion,
                    crazy_motion
                );
            }
        }

        // Native Entry2 can reapply its authored translation for a few frames
        // after the request. Re-anchor only during that bounded entrance
        // window; after it closes, native motion owns the positions normally.
        if coordinator_tick && HAND_ENTRANCE_TICKS <= HAND_ENTRANCE_ANCHOR_FRAMES {
            // Entry2 is authored for the native boss presentation scene. On a
            // normal stage its root translation can leave the camera before
            // Ready-Go, so keep the pair inside the live dead-range margins
            // around the stable stage-local anchor for the bounded entrance
            // window. This changes only the temporary item presentation
            // transform; no camera or collision state is modified.
            anchor_hand_entrance_pair(master_boma, crazy_boma, host_boma, lua_state, false);
        }

        let signature = (master_status as u32 as u64)
            ^ ((crazy_status as u32 as u64) << 17)
            ^ master_motion.rotate_left(7)
            ^ crazy_motion.rotate_left(23);
        if HAND_ENTRANCE_LAST_SIGNATURE != signature {
            HAND_ENTRANCE_LAST_SIGNATURE = signature;
            let snapshot = hand_entrance_log_snapshot();
            crate::boss_log!(
                "[PB][HandEntrance] active master_entry={} crazy_entry={} master_object=0x{:x} crazy_object=0x{:x} observed_status=master:{} crazy:{} observed_motion=master:0x{:x} crazy:0x{:x} position=master:({:.2},{:.2},{:.2}) crazy:({:.2},{:.2},{:.2}) seen=master:{} crazy:{}",
                snapshot.master_entry,
                snapshot.crazy_entry,
                snapshot.master_id,
                snapshot.crazy_id,
                master_status,
                crazy_status,
                master_motion,
                crazy_motion,
                PostureModule::pos_x(master_boma),
                PostureModule::pos_y(master_boma),
                PostureModule::pos_z(master_boma),
                PostureModule::pos_x(crazy_boma),
                PostureModule::pos_y(crazy_boma),
                PostureModule::pos_z(crazy_boma),
                snapshot.master_seen,
                snapshot.crazy_seen,
            );
        }

        let both_native_accepted = HAND_ENTRANCE_MASTER_STATUS_ACCEPTED
            && HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED
            && HAND_ENTRANCE_MASTER_SEEN
            && HAND_ENTRANCE_CRAZY_SEEN;
        if sv_information::is_ready_go() {
            release_hand_entrance_authority(if both_native_accepted {
                "native_entrance_complete"
            } else {
                "ready_go_before_native_accept"
            });
            return;
        }

        if HAND_ENTRANCE_MASTER_SEEN
            && HAND_ENTRANCE_CRAZY_SEEN
            && ((master_motion != entry_motion && crazy_motion != entry_motion)
                || (MotionModule::is_end(master_boma) && MotionModule::is_end(crazy_boma)))
        {
            release_hand_entrance_authority("native_entrance_complete");
        } else if HAND_ENTRANCE_TICKS >= HAND_ENTRANCE_TIMEOUT {
            release_hand_entrance_authority("timeout");
        }
        return;
    }

    if let Some((master_entry, master_id, master_boma, crazy_entry, crazy_id, crazy_boma)) =
        find_hand_entrance_pair()
    {
        begin_hand_entrance_authority(
            master_entry,
            master_id,
            master_boma,
            crazy_entry,
            crazy_id,
            crazy_boma,
            lua_state,
            host_boma,
        );
    }
}

pub unsafe fn hand_team_authority_active_for_debug() -> bool {
    HAND_TEAM_AUTHORITY_ACTIVE || HAND_ENTRANCE_AUTHORITY_ACTIVE
}

pub unsafe fn abort_hand_team_for_transition(reason: &str) {
    if FINDER || FINDER_BASE_RANGE_CAPTURED {
        clear_finder_runtime_with_reason(reason);
    }
    release_hand_entrance_authority(reason);
    release_hand_team_authority(reason);
    reset_mastercrazy_shared_runtime();
}

/// Drop plugin-owned hand-action latches after native result mode has begun.
///
/// The normal post-match path calls `abort_hand_team_for_transition` while the
/// battle objects are still available, which restores temporary item flags and
/// Finder state. Result mode can also be observed without that intermediate
/// callback, however. At that point native teardown owns the item objects, so
/// this fallback must not dereference them or write their WorkModule state.
/// Scene-exit reset retains the Finder snapshot until the native transition is
/// over and performs the ordinary idempotent restoration at the safe boundary.
pub unsafe fn quarantine_hand_authority_for_result(reason: &str) {
    let had_hand_team = HAND_TEAM_AUTHORITY_ACTIVE;
    let had_entrance = HAND_ENTRANCE_AUTHORITY_ACTIVE;
    if crate::debug::enabled() && (had_hand_team || had_entrance) {
        crate::boss_log!(
            "[PB][ResultTransition] hand_authority_quarantine reason={} hand_team_active={} entrance_active={} native_item_access=false finder_state_preserved={}",
            reason,
            had_hand_team,
            had_entrance,
            FINDER || FINDER_BASE_RANGE_CAPTURED
        );
    }

    // Only clear plugin bookkeeping. The original player flags are not
    // restored here because doing so would require touching objects owned by
    // native result teardown. The post-match path normally restores them
    // before this fallback is reached.
    HAND_TEAM_AUTHORITY_ACTIVE = false;
    HAND_TEAM_ACTION = 0;
    HAND_TEAM_INITIATOR_ENTRY = usize::MAX;
    HAND_TEAM_MASTER_ENTRY = usize::MAX;
    HAND_TEAM_CRAZY_ENTRY = usize::MAX;
    HAND_TEAM_MASTER_ID = 0;
    HAND_TEAM_CRAZY_ID = 0;
    HAND_TEAM_MASTER_PLAYER_WAS_SET = false;
    HAND_TEAM_CRAZY_PLAYER_WAS_SET = false;
    HAND_TEAM_REQUESTED_MASTER_STATUS = -1;
    HAND_TEAM_REQUESTED_CRAZY_STATUS = -1;
    HAND_TEAM_LAST_STATUS_SIGNATURE = u64::MAX;

    HAND_ENTRANCE_AUTHORITY_ACTIVE = false;
    HAND_ENTRANCE_MASTER_ENTRY = usize::MAX;
    HAND_ENTRANCE_CRAZY_ENTRY = usize::MAX;
    HAND_ENTRANCE_MASTER_ID = 0;
    HAND_ENTRANCE_CRAZY_ID = 0;
    HAND_ENTRANCE_MASTER_PLAYER_WAS_SET = false;
    HAND_ENTRANCE_CRAZY_PLAYER_WAS_SET = false;
    HAND_ENTRANCE_MASTER_SEEN = false;
    HAND_ENTRANCE_CRAZY_SEEN = false;
    HAND_ENTRANCE_MASTER_STATUS_ACCEPTED = false;
    HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED = false;
    HAND_ENTRANCE_TICKS = 0;
    HAND_ENTRANCE_LAST_SIGNATURE = u64::MAX;
    HAND_ENTRANCE_PHASE = HAND_ENTRANCE_PHASE_IDLE;
    HAND_ENTRANCE_DONE = true;
}

#[inline(always)]
unsafe fn sync_hand_team_authority_from_flags(
    initiator_boma: *mut BattleObjectModuleAccessor,
    initiator_entry: usize,
) {
    if HAND_TEAM_AUTHORITY_ACTIVE {
        for flags in [
            &raw mut BARK,
            &raw mut PUNCH,
            &raw mut SHOCK,
            &raw mut LASER,
            &raw mut SCRATCH_BLOW,
        ] {
            sync_hand_team_signal(&mut *flags, HAND_TEAM_MASTER_ENTRY, HAND_TEAM_CRAZY_ENTRY);
        }
        return;
    }
    let action = shared_hand_action(initiator_entry);
    if action == 0
        || action == HAND_TEAM_ACTION_FINDER
        || initiator_boma.is_null()
        || MASTER_TEAM[ENTRY_ID] != CRAZY_TEAM[ENTRY_ID_2]
    {
        return;
    }

    let initiator_kind = smash::app::utility::get_kind(&mut *initiator_boma);
    let (master_entry, master_boma, crazy_entry, crazy_boma) =
        if initiator_kind == *ITEM_KIND_MASTERHAND {
            let crazy_boma = current_crazy_boma();
            (
                tracked_hand_entry(initiator_boma, &raw const BOSS_ID),
                initiator_boma,
                tracked_hand_entry(crazy_boma, &raw const BOSS_ID_2),
                crazy_boma,
            )
        } else if initiator_kind == *ITEM_KIND_CRAZYHAND {
            let master_boma = current_master_boma();
            (
                tracked_hand_entry(master_boma, &raw const BOSS_ID),
                master_boma,
                tracked_hand_entry(initiator_boma, &raw const BOSS_ID_2),
                initiator_boma,
            )
        } else {
            return;
        };

    if master_entry < 8 && crazy_entry < 8 {
        let _ = begin_hand_team_authority(
            action,
            initiator_entry,
            master_entry,
            master_boma,
            crazy_entry,
            crazy_boma,
        );
    }
}

#[inline(always)]
unsafe fn hand_team_native_action_still_active(
    action: i32,
    master_boma: *mut BattleObjectModuleAccessor,
    crazy_boma: *mut BattleObjectModuleAccessor,
) -> bool {
    if master_boma.is_null() || crazy_boma.is_null() {
        return false;
    }

    let master_status = StatusModule::status_kind(master_boma);
    let crazy_status = StatusModule::status_kind(crazy_boma);
    let master_motion = MotionModule::motion_kind(master_boma);
    let crazy_motion = MotionModule::motion_kind(crazy_boma);

    let motion_is = |motion: u64, name: &str| motion == smash::hash40(name);
    match action {
        HAND_TEAM_ACTION_BARK => {
            master_status == *ITEM_MASTERHAND_STATUS_KIND_BARK
                || motion_is(master_motion, "bark")
                || motion_is(crazy_motion, "bark")
        }
        HAND_TEAM_ACTION_PUNCH => {
            master_status == *ITEM_MASTERHAND_STATUS_KIND_GOOPAA
                || motion_is(master_motion, "goopaa")
                || motion_is(crazy_motion, "taggoopaa")
        }
        HAND_TEAM_ACTION_SHOCK => {
            master_status == *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK_START
                || master_status == *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK
                || master_status == *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK_END
                || motion_is(master_motion, "electroshock_start")
                || motion_is(master_motion, "electroshock")
                || motion_is(master_motion, "electroshock_end")
                || motion_is(crazy_motion, "electroshock_start")
                || motion_is(crazy_motion, "electroshock")
                || motion_is(crazy_motion, "electroshock_end")
        }
        HAND_TEAM_ACTION_LASER => {
            master_status == *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                || crazy_status == *ITEM_CRAZYHAND_STATUS_KIND_WFINGER_BEAM_START
                || motion_is(master_motion, "wfinger_beam_start")
                || motion_is(master_motion, "finger_beam")
                || motion_is(crazy_motion, "wfinger_beam_start")
                || motion_is(crazy_motion, "finger_beam")
        }
        HAND_TEAM_ACTION_SCRATCH => {
            master_status == *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW_START
                || master_status == *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW_LOOP
                || master_status == *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW
                || crazy_status == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_START
                || crazy_status == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_LOOP
                || crazy_status == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW
        }
        HAND_TEAM_ACTION_FINDER => {
            master_status == *ITEM_MASTERHAND_STATUS_KIND_FINDER
                || crazy_status == *ITEM_CRAZYHAND_STATUS_KIND_FINDER
        }
        _ => false,
    }
}

#[inline(always)]
unsafe fn maybe_finish_hand_team_authority(reason: &str) {
    if !HAND_TEAM_AUTHORITY_ACTIVE || HAND_TEAM_ACTION == HAND_TEAM_ACTION_FINDER {
        return;
    }
    if shared_hand_action(HAND_TEAM_MASTER_ENTRY) == 0
        && shared_hand_action(HAND_TEAM_CRAZY_ENTRY) == 0
    {
        let master_boma =
            if HAND_TEAM_MASTER_ID != 0 && sv_battle_object::is_active(HAND_TEAM_MASTER_ID) {
                sv_battle_object::module_accessor(HAND_TEAM_MASTER_ID)
            } else {
                core::ptr::null_mut()
            };
        let crazy_boma =
            if HAND_TEAM_CRAZY_ID != 0 && sv_battle_object::is_active(HAND_TEAM_CRAZY_ID) {
                sv_battle_object::module_accessor(HAND_TEAM_CRAZY_ID)
            } else {
                core::ptr::null_mut()
            };
        if !hand_team_native_action_still_active(HAND_TEAM_ACTION, master_boma, crazy_boma) {
            release_hand_team_authority(reason);
        }
    } else if !hand_team_native_action_still_active(
        HAND_TEAM_ACTION,
        if HAND_TEAM_MASTER_ID != 0 && sv_battle_object::is_active(HAND_TEAM_MASTER_ID) {
            sv_battle_object::module_accessor(HAND_TEAM_MASTER_ID)
        } else {
            core::ptr::null_mut()
        },
        if HAND_TEAM_CRAZY_ID != 0 && sv_battle_object::is_active(HAND_TEAM_CRAZY_ID) {
            sv_battle_object::module_accessor(HAND_TEAM_CRAZY_ID)
        } else {
            core::ptr::null_mut()
        },
    ) {
        // A shared flag can be cleared by a failed native transition. Do not
        // leave the temporary ownership barrier installed in that case.
        release_hand_team_authority(reason);
    }
}

#[inline(always)]
unsafe fn reset_mastercrazy_shared_runtime() {
    // Only the entrance coordinator or explicit scene teardown may release Entry2.
    if HAND_ENTRANCE_AUTHORITY_ACTIVE && !HAND_ENTRANCE_RESET_SUPPRESSION_LOGGED {
        HAND_ENTRANCE_RESET_SUPPRESSION_LOGGED = true;
        let snapshot = hand_entrance_log_snapshot();
        crate::boss_log!(
            "[PB][HandEntrance] shared_runtime_reset_suppressed master_entry={} crazy_entry={} master_object=0x{:x} crazy_object=0x{:x} phase={}",
            snapshot.master_entry,
            snapshot.crazy_entry,
            snapshot.master_id,
            snapshot.crazy_id,
            snapshot.phase
        );
    }
    if HAND_ENTRANCE_AUTHORITY_ACTIVE {
        return;
    }
    release_hand_team_authority("runtime_reset");
    BARK = [false; 8];
    PUNCH = [false; 8];
    SHOCK = [false; 8];
    LASER = [false; 8];
    SCRATCH_BLOW = [false; 8];
    FINDER = false;
    MASTER_FINDER_ACTIVE = false;
    CRAZY_FINDER_ACTIVE = false;
    FINDER_SYNC_FRAMES = 0;
    FINDER_CAMERA_APPLIED = false;
    FINDER_DEAD_RANGE_APPLIED = false;
    FINDER_BASE_RANGE_CAPTURED = false;
    FINDER_NATIVE_ACTIVE_SEEN = false;
    FINDER_LAST_STATUS_SIGNATURE = u64::MAX;
    FINDER_LAST_REQUEST_SIGNATURE = u64::MAX;
    FINDER_TRIGGER_LATCH = [false; 8];
    FINDER_COOLDOWN_FRAMES = 0;
    FINDER_BASE_RANGE = Vector4f {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 0.0,
    };
    CONTROL_SPEED_MUL = 2.0;
    CONTROL_SPEED_MUL_2 = 0.05;

    MASTER_X_POS[ENTRY_ID] = 0.0;
    MASTER_Y_POS[ENTRY_ID] = 0.0;
    MASTER_Z_POS[ENTRY_ID] = 0.0;
    MASTER_USABLE[ENTRY_ID] = false;
    MASTER_FACING_LEFT[ENTRY_ID] = true;
    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;

    CRAZY_X_POS[ENTRY_ID_2] = 0.0;
    CRAZY_Y_POS[ENTRY_ID_2] = 0.0;
    CRAZY_Z_POS[ENTRY_ID_2] = 0.0;
    CRAZY_USABLE[ENTRY_ID_2] = false;
    CRAZY_FACING_RIGHT[ENTRY_ID_2] = true;
    CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
    CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
}

#[inline(always)]
unsafe fn reset_master_runtime_for_spawn() {
    if (FINDER || FINDER_BASE_RANGE_CAPTURED)
        && (ENTRY_ID == FINDER_MASTER_ENTRY || ENTRY_ID == FINDER_CRAZY_ENTRY)
    {
        clear_finder_runtime_with_reason("master_spawn_reset");
    }
    MASTER_STATE[ENTRY_ID].jump_start = false;
    MASTER_STATE[ENTRY_ID].stop = false;
    MULTIPLE_BULLETS[ENTRY_ID] = 0;
    MASTER_LAST_IRON_BALL_ID[ENTRY_ID] = 0;
    MASTER_IRON_BALL_IDS[ENTRY_ID] = [0; 4];
    MASTER_IRON_BALL_OFFSTAGE_FRAMES[ENTRY_ID] = 0;
    MASTER_IRON_BALL_SMOOTH_CANCEL[ENTRY_ID] = false;
    MASTER_IRON_BALL_PURGE_LEFT[ENTRY_ID] = 0;
    MASTER_KENZAN_SPAWNED[ENTRY_ID] = false;
    BARK[ENTRY_ID] = false;
    PUNCH[ENTRY_ID] = false;
    SHOCK[ENTRY_ID] = false;
    LASER[ENTRY_ID] = false;
    SCRATCH_BLOW[ENTRY_ID] = false;
    if HAND_TEAM_AUTHORITY_ACTIVE
        && (ENTRY_ID == HAND_TEAM_MASTER_ENTRY || ENTRY_ID == HAND_TEAM_CRAZY_ENTRY)
    {
        release_hand_team_authority("participant_respawn");
    }
}

#[inline(always)]
unsafe fn reset_crazy_runtime_for_spawn() {
    if (FINDER || FINDER_BASE_RANGE_CAPTURED)
        && (ENTRY_ID_2 == FINDER_MASTER_ENTRY || ENTRY_ID_2 == FINDER_CRAZY_ENTRY)
    {
        clear_finder_runtime_with_reason("crazy_spawn_reset");
    }
    CRAZY_STATE[ENTRY_ID_2].jump_start = false;
    CRAZY_STATE[ENTRY_ID_2].stop = false;
    CRAZY_KUMO_ACTIVE[ENTRY_ID_2] = false;
    CRAZY_KUMO_START_Y[ENTRY_ID_2] = 0.0;
    CRAZY_KUMO_ENDING[ENTRY_ID_2] = false;
    reset_crazy_fire_chariot_latches(ENTRY_ID_2);
    BARK[ENTRY_ID_2] = false;
    PUNCH[ENTRY_ID_2] = false;
    SHOCK[ENTRY_ID_2] = false;
    LASER[ENTRY_ID_2] = false;
    SCRATCH_BLOW[ENTRY_ID_2] = false;
    if HAND_TEAM_AUTHORITY_ACTIVE
        && (ENTRY_ID_2 == HAND_TEAM_MASTER_ENTRY || ENTRY_ID_2 == HAND_TEAM_CRAZY_ENTRY)
    {
        release_hand_team_authority("participant_respawn");
    }
}

/// Clear only plugin-owned Master/Crazy bookkeeping after native item
/// teardown has begun. The caller must have already released HandTeam,
/// HandEntrance, and Finder authority while both item objects were valid.
/// This function intentionally performs no battle-object lookup and no native
/// module access, so it is safe in the post-match/pre-result gap.
pub unsafe fn invalidate_transition_tracking(entry_id: usize) {
    let entry = boss_runtime::sanitize_entry_id(entry_id);
    let had_tracking = BOSS_ID[entry] != 0
        || BOSS_ID_2[entry] != 0
        || MASTER_EXISTS[entry]
        || CRAZY_EXISTS[entry]
        || HAND_TEAM_AUTHORITY_ACTIVE
        || HAND_ENTRANCE_AUTHORITY_ACTIVE
        || FINDER
        || FINDER_BASE_RANGE_CAPTURED;

    MASTER_STATE[entry].controllable = true;
    ENTRY_ID = entry;
    FIGHTER_MANAGER = 0;
    BOSS_ID[entry] = 0;
    MULTIPLE_BULLETS[entry] = 0;
    MASTER_STATE[entry].dead = false;
    MASTER_STATE[entry].jump_start = false;
    MASTER_STATE[entry].result_spawned = false;
    MASTER_STATE[entry].stop = false;
    MASTER_EXISTS[entry] = false;
    MASTER_STATE[entry].exists_public = false;
    Y_POS[entry] = 0.0;
    MASTER_TEAM[entry] = 99;
    MASTER_LAST_IRON_BALL_ID[entry] = 0;
    MASTER_IRON_BALL_IDS[entry] = [0; 4];
    MASTER_IRON_BALL_OFFSTAGE_FRAMES[entry] = 0;
    MASTER_IRON_BALL_SMOOTH_CANCEL[entry] = false;
    MASTER_IRON_BALL_PURGE_LEFT[entry] = 0;
    MASTER_KENZAN_SPAWNED[entry] = false;

    CRAZY_STATE[entry].controllable = true;
    ENTRY_ID_2 = entry;
    FIGHTER_MANAGER_2 = 0;
    BOSS_ID_2[entry] = 0;
    CRAZY_STATE[entry].dead = false;
    CRAZY_STATE[entry].jump_start = false;
    CRAZY_STATE[entry].result_spawned = false;
    CRAZY_STATE[entry].stop = false;
    CRAZY_EXISTS[entry] = false;
    CRAZY_STATE[entry].exists_public = false;
    Y_POS_2[entry] = 0.0;
    CRAZY_TEAM[entry] = 98;
    CRAZY_KUMO_ACTIVE[entry] = false;
    CRAZY_KUMO_START_Y[entry] = 0.0;
    CRAZY_KUMO_ENDING[entry] = false;
    CRAZY_FIRE_CHARIOT_PINKY_LATCH = [false; 8];
    CRAZY_FIRE_CHARIOT_THUMB_LATCH = [false; 8];

    // Shared attack/Finder state is cleared by assignment only. Native
    // camera/dead-area and WorkModule restoration happened in the preceding
    // transition authority abort while the objects were still live.
    BARK = [false; 8];
    PUNCH = [false; 8];
    SHOCK = [false; 8];
    LASER = [false; 8];
    SCRATCH_BLOW = [false; 8];
    FINDER = false;
    MASTER_FINDER_ACTIVE = false;
    CRAZY_FINDER_ACTIVE = false;
    FINDER_SYNC_FRAMES = 0;
    FINDER_CAMERA_APPLIED = false;
    FINDER_DEAD_RANGE_APPLIED = false;
    FINDER_BASE_RANGE_CAPTURED = false;
    FINDER_NATIVE_ACTIVE_SEEN = false;
    FINDER_COOLDOWN_FRAMES = 0;
    FINDER_MASTER_ENTRY = 8;
    FINDER_CRAZY_ENTRY = 8;
    FINDER_BASE_RANGE = Vector4f {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 0.0,
    };
    FINDER_LAST_STATUS_SIGNATURE = u64::MAX;
    FINDER_LAST_REQUEST_SIGNATURE = u64::MAX;
    FINDER_TRIGGER_LATCH = [false; 8];
    CONTROL_SPEED_MUL = 2.0;
    CONTROL_SPEED_MUL_2 = 0.05;
    MASTER_X_POS[entry] = 0.0;
    MASTER_Y_POS[entry] = 0.0;
    MASTER_Z_POS[entry] = 0.0;
    MASTER_USABLE[entry] = false;
    MASTER_FACING_LEFT[entry] = true;
    CONTROLLER_X_MASTER[entry] = 0.0;
    CONTROLLER_Y_MASTER[entry] = 0.0;
    CRAZY_X_POS[entry] = 0.0;
    CRAZY_Y_POS[entry] = 0.0;
    CRAZY_Z_POS[entry] = 0.0;
    CRAZY_USABLE[entry] = false;
    CRAZY_FACING_RIGHT[entry] = true;
    CONTROLLER_X_CRAZY[entry] = 0.0;
    CONTROLLER_Y_CRAZY[entry] = 0.0;

    // Both authority records are invalidated without touching their objects.
    // The done latch prevents a stale entrance discovery from re-requesting
    // Entry2 during the remainder of the native transition.
    HAND_TEAM_AUTHORITY_ACTIVE = false;
    HAND_TEAM_ACTION = 0;
    HAND_TEAM_INITIATOR_ENTRY = usize::MAX;
    HAND_TEAM_MASTER_ENTRY = usize::MAX;
    HAND_TEAM_CRAZY_ENTRY = usize::MAX;
    HAND_TEAM_MASTER_ID = 0;
    HAND_TEAM_CRAZY_ID = 0;
    HAND_TEAM_MASTER_PLAYER_WAS_SET = false;
    HAND_TEAM_CRAZY_PLAYER_WAS_SET = false;
    HAND_TEAM_REQUESTED_MASTER_STATUS = -1;
    HAND_TEAM_REQUESTED_CRAZY_STATUS = -1;
    HAND_TEAM_LAST_STATUS_SIGNATURE = u64::MAX;
    HAND_ENTRANCE_AUTHORITY_ACTIVE = false;
    HAND_ENTRANCE_MASTER_ENTRY = usize::MAX;
    HAND_ENTRANCE_CRAZY_ENTRY = usize::MAX;
    HAND_ENTRANCE_MASTER_ID = 0;
    HAND_ENTRANCE_CRAZY_ID = 0;
    HAND_ENTRANCE_MASTER_PLAYER_WAS_SET = false;
    HAND_ENTRANCE_CRAZY_PLAYER_WAS_SET = false;
    HAND_ENTRANCE_MASTER_SEEN = false;
    HAND_ENTRANCE_CRAZY_SEEN = false;
    HAND_ENTRANCE_MASTER_STATUS_ACCEPTED = false;
    HAND_ENTRANCE_CRAZY_STATUS_ACCEPTED = false;
    HAND_ENTRANCE_TICKS = 0;
    HAND_ENTRANCE_LAST_SIGNATURE = u64::MAX;
    HAND_ENTRANCE_RESET_SUPPRESSION_LOGGED = false;
    HAND_ENTRANCE_LAST_ANCHOR_LOG_TICK = -1;
    HAND_ENTRANCE_PHASE = HAND_ENTRANCE_PHASE_IDLE;
    HAND_ENTRANCE_DONE = true;
    HAND_ENTRANCE_ANCHOR_VALID = false;
    HAND_ENTRANCE_ANCHOR_X = 0.0;
    HAND_ENTRANCE_ANCHOR_Y = 0.0;
    HAND_ENTRANCE_ANCHOR_Z = 0.0;

    if had_tracking {
        crate::boss_log!(
            "[PB][ResultTransition] mastercrazy_tracking_invalidated entry={} native_item_access=false hand_authority_cleared=true",
            entry
        );
    }
}

pub(super) unsafe fn hud_cap(entry: usize, options: &crate::config::Options) -> Option<f32> {
    crate::boss_hud::tracked_cap(&raw const BOSS_ID, entry, *ITEM_KIND_MASTERHAND, options.master_hand_hp())
        .or_else(|| crate::boss_hud::tracked_cap(&raw const BOSS_ID_2, entry, *ITEM_KIND_CRAZYHAND, options.crazy_hand_hp()))
}

pub unsafe fn reset_match_state(entry_id: usize) {
    let entry = boss_runtime::sanitize_entry_id(entry_id);

    if crate::debug::enabled()
        && (BOSS_ID[entry] != 0
            || BOSS_ID_2[entry] != 0
            || MASTER_STATE[entry].dead
            || CRAZY_STATE[entry].dead
            || MASTER_STATE[entry].result_spawned
            || CRAZY_STATE[entry].result_spawned
            || MASTER_STATE[entry].stop
            || CRAZY_STATE[entry].stop
            || MASTER_EXISTS[entry]
            || MASTER_STATE[entry].exists_public)
    {
        crate::boss_log!(
            "[PB][MasterCrazy][Reset] entry={} master_id=0x{:x} crazy_id=0x{:x} master_exists={} exists_public={} master_dead={} crazy_dead={} master_result={} crazy_result={} master_stop={} crazy_stop={}",
            entry,
            BOSS_ID[entry],
            BOSS_ID_2[entry],
            core::ptr::addr_of!(MASTER_EXISTS[entry]).read(),
            core::ptr::addr_of!(MASTER_STATE[entry].exists_public).read(),
            core::ptr::addr_of!(MASTER_STATE[entry].dead).read(),
            core::ptr::addr_of!(CRAZY_STATE[entry].dead).read(),
            core::ptr::addr_of!(MASTER_STATE[entry].result_spawned).read(),
            core::ptr::addr_of!(CRAZY_STATE[entry].result_spawned).read(),
            core::ptr::addr_of!(MASTER_STATE[entry].stop).read(),
            core::ptr::addr_of!(CRAZY_STATE[entry].stop).read()
        );
    }

    if FINDER || FINDER_BASE_RANGE_CAPTURED {
        clear_finder_runtime_with_reason("match_state_reset");
    }
    release_hand_entrance_authority("match_state_reset");
    reset_mastercrazy_shared_runtime();
    HAND_ENTRANCE_DONE = false;

    MASTER_STATE[entry].controllable = true;
    ENTRY_ID = entry;
    BOSS_ID[entry] = 0;
    MULTIPLE_BULLETS[entry] = 0;
    MASTER_STATE[entry].dead = false;
    MASTER_STATE[entry].jump_start = false;
    MASTER_STATE[entry].result_spawned = false;
    MASTER_STATE[entry].stop = false;
    MASTER_EXISTS[entry] = false;
    MASTER_STATE[entry].exists_public = false;
    Y_POS[entry] = 0.0;
    MASTER_TEAM[entry] = 99;
    MASTER_LAST_IRON_BALL_ID[entry] = 0;
    MASTER_IRON_BALL_IDS[entry] = [0; 4];
    MASTER_IRON_BALL_OFFSTAGE_FRAMES[entry] = 0;
    MASTER_IRON_BALL_SMOOTH_CANCEL[entry] = false;
    MASTER_IRON_BALL_PURGE_LEFT[entry] = 0;
    MASTER_KENZAN_SPAWNED[entry] = false;

    CRAZY_STATE[entry].controllable = true;
    ENTRY_ID_2 = entry;
    BOSS_ID_2[entry] = 0;
    CRAZY_STATE[entry].dead = false;
    CRAZY_STATE[entry].jump_start = false;
    CRAZY_STATE[entry].result_spawned = false;
    CRAZY_STATE[entry].stop = false;
    CRAZY_EXISTS[entry] = false;
    CRAZY_STATE[entry].exists_public = false;
    Y_POS_2[entry] = 0.0;
    CRAZY_TEAM[entry] = 98;
    CRAZY_KUMO_ACTIVE[entry] = false;
    CRAZY_KUMO_START_Y[entry] = 0.0;
    CRAZY_KUMO_ENDING[entry] = false;
    reset_crazy_fire_chariot_latches(entry);
}

#[inline(always)]
unsafe fn acquire_master_hand_item(
    module_accessor: *mut BattleObjectModuleAccessor,
    entry_id: usize,
) -> Option<*mut BattleObjectModuleAccessor> {
    let boss_boma =
        boss_helpers::acquire_boss_item(module_accessor, &raw mut BOSS_ID, *ITEM_KIND_MASTERHAND)?;
    let _ = configure_boss_owner_mode(boss_boma, entry_id);
    crate::boss_log!(
        "[PB][MasterHand][Acquire] entry={} tracked_id=0x{:x} boss_kind={} boss_status={} host_scale={:.4}",
        entry_id,
        BOSS_ID[entry_id.min(7)],
        smash::app::utility::get_kind(&mut *boss_boma),
        StatusModule::status_kind(boss_boma),
        ModelModule::scale(module_accessor)
    );
    Some(boss_boma)
}

#[inline(always)]
unsafe fn hide_defeated_hand(boss_boma: *mut BattleObjectModuleAccessor) {
    if boss_boma.is_null() {
        return;
    }
    VisibilityModule::set_whole(boss_boma, false);
    ModelModule::set_scale(boss_boma, 0.0);
}

#[inline(always)]
unsafe fn item_manager() -> *mut smash::app::ItemManager {
    if ITEM_MANAGER_ADDR == 0 {
        LookupSymbol(
            &raw mut ITEM_MANAGER_ADDR,
            "_ZN3lib9SingletonIN3app11ItemManagerEE9instance_E\0"
                .as_bytes()
                .as_ptr(),
        );
    }
    if ITEM_MANAGER_ADDR == 0 {
        return std::ptr::null_mut();
    }
    *(ITEM_MANAGER_ADDR as *mut *mut smash::app::ItemManager)
}

#[inline(always)]
unsafe fn is_master_iron_ball(boma: *mut BattleObjectModuleAccessor) -> bool {
    !boma.is_null() && smash::app::utility::get_kind(&mut *boma) == *ITEM_KIND_MASTERHANDIRONBALL
}

#[inline(always)]
unsafe fn track_master_iron_ball(id: u32) {
    if id == 0 {
        return;
    }
    MASTER_LAST_IRON_BALL_ID[ENTRY_ID] = id;
    for slot in 0..MASTER_IRON_BALL_TRACK_MAX {
        if MASTER_IRON_BALL_IDS[ENTRY_ID][slot] == id {
            return;
        }
    }
    for slot in 0..MASTER_IRON_BALL_TRACK_MAX {
        if MASTER_IRON_BALL_IDS[ENTRY_ID][slot] == 0
            || !sv_battle_object::is_active(MASTER_IRON_BALL_IDS[ENTRY_ID][slot])
        {
            MASTER_IRON_BALL_IDS[ENTRY_ID][slot] = id;
            return;
        }
    }
    MASTER_IRON_BALL_IDS[ENTRY_ID][0] = id;
}

#[inline(always)]
unsafe fn clear_master_iron_ball_ids() {
    MASTER_LAST_IRON_BALL_ID[ENTRY_ID] = 0;
    MASTER_IRON_BALL_IDS[ENTRY_ID] = [0; 4];
}

#[inline(always)]
unsafe fn despawn_tracked_master_iron_balls() {
    despawn_master_iron_ball(MASTER_LAST_IRON_BALL_ID[ENTRY_ID]);
    for slot in 0..MASTER_IRON_BALL_TRACK_MAX {
        despawn_master_iron_ball(MASTER_IRON_BALL_IDS[ENTRY_ID][slot]);
    }
    clear_master_iron_ball_ids();
}

#[inline(always)]
unsafe fn despawn_master_iron_ball(id: u32) {
    if id == 0 || !sv_battle_object::is_active(id) {
        return;
    }
    let iron_ball_boma = sv_battle_object::module_accessor(id);
    if !is_master_iron_ball(iron_ball_boma) {
        return;
    }
    AttackModule::clear_all(iron_ball_boma);
    LinkModule::remove_model_constraint(iron_ball_boma, true);
    LinkModule::unlink_all(iron_ball_boma);
    remove(iron_ball_boma);
    if sv_battle_object::is_active(id) {
        let manager = item_manager();
        if !manager.is_null() {
            ItemManager::remove_item_from_id(manager, id);
        }
    }
}

#[inline(always)]
unsafe fn release_held_iron_balls(boma: *mut BattleObjectModuleAccessor) {
    if boma.is_null() {
        return;
    }
    for slot in 0..4 {
        if !ItemModule::is_have_item(boma, slot) {
            continue;
        }
        let held_item_id = ItemModule::get_have_item_id(boma, slot) as u32;
        if held_item_id == 0 || !sv_battle_object::is_active(held_item_id) {
            continue;
        }
        let held_item_boma = sv_battle_object::module_accessor(held_item_id);
        if is_master_iron_ball(held_item_boma) {
            track_master_iron_ball(held_item_id);
            ItemModule::remove_item(boma, slot);
        }
    }
}

#[inline(always)]
unsafe fn track_have_slot_iron_balls(boma: *mut BattleObjectModuleAccessor) {
    if boma.is_null() {
        return;
    }
    for slot in 0..4 {
        if !ItemModule::is_have_item(boma, slot) {
            continue;
        }
        let held_item_id = ItemModule::get_have_item_id(boma, slot) as u32;
        if held_item_id == 0 || !sv_battle_object::is_active(held_item_id) {
            continue;
        }
        let held_item_boma = sv_battle_object::module_accessor(held_item_id);
        if is_master_iron_ball(held_item_boma) {
            track_master_iron_ball(held_item_id);
        }
    }
}

#[inline(always)]
unsafe fn track_linked_iron_balls(boss_boma: *mut BattleObjectModuleAccessor) {
    if boss_boma.is_null() {
        return;
    }
    let links = [
        *ITEM_LINK_NO_HAVE,
        *ITEM_LINK_NO_CREATEOWNER,
        *ITEM_LINK_NO_TEAMOWNER,
        *ITEM_LINK_NO_TARGET,
    ];
    for link in links {
        if !LinkModule::is_linked(boss_boma, link) {
            continue;
        }
        let node_id = LinkModule::get_node_object_id(boss_boma, link) as u32;
        if node_id == 0 || !sv_battle_object::is_active(node_id) {
            continue;
        }
        let node_boma = sv_battle_object::module_accessor(node_id);
        if is_master_iron_ball(node_boma) {
            track_master_iron_ball(node_id);
        }
    }
}

#[inline(always)]
unsafe fn track_attached_master_iron_balls(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
) {
    track_have_slot_iron_balls(module_accessor);
    track_have_slot_iron_balls(boss_boma);
    track_linked_iron_balls(boss_boma);
}

#[inline(always)]
unsafe fn collect_manager_iron_balls(
    host_id: u32,
    boss_id: u32,
    ids: &mut [u32],
    count: &mut usize,
) {
    let manager = item_manager();
    if manager.is_null() {
        return;
    }
    let active_count = ItemManager::get_num_of_active_item_all(manager).min(256u64);
    for index in 0..active_count {
        let item = ItemManager::get_active_item(manager, index) as *mut smash::app::Item;
        if item.is_null() {
            continue;
        }
        let id = Item::get_battle_object_id(item) as u32;
        if id == 0 || !sv_battle_object::is_active(id) {
            continue;
        }
        let item_boma = sv_battle_object::module_accessor(id);
        if !is_master_iron_ball(item_boma) {
            continue;
        }
        let owner = Item::owner_id(item) as u32;
        if owner != host_id && owner != boss_id {
            continue;
        }
        if *count >= ids.len() {
            break;
        }
        let mut already_tracked = false;
        for tracked in ids.iter().take(*count) {
            if *tracked == id {
                already_tracked = true;
                break;
            }
        }
        if already_tracked {
            continue;
        }
        ids[*count] = id;
        *count += 1;
    }
}

#[inline(always)]
unsafe fn purge_master_iron_balls(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
) {
    track_attached_master_iron_balls(module_accessor, boss_boma);
    release_held_iron_balls(module_accessor);
    release_held_iron_balls(boss_boma);

    let mut ids = [0u32; 12];
    let mut count = 0usize;
    if MASTER_LAST_IRON_BALL_ID[ENTRY_ID] != 0 {
        ids[count] = MASTER_LAST_IRON_BALL_ID[ENTRY_ID];
        count += 1;
    }
    for slot in 0..MASTER_IRON_BALL_TRACK_MAX {
        let id = MASTER_IRON_BALL_IDS[ENTRY_ID][slot];
        if id == 0 {
            continue;
        }
        let mut already_tracked = false;
        for tracked in ids.iter().take(count) {
            if *tracked == id {
                already_tracked = true;
                break;
            }
        }
        if already_tracked {
            continue;
        }
        if count >= ids.len() {
            break;
        }
        ids[count] = id;
        count += 1;
    }
    let host_id = if module_accessor.is_null() {
        0
    } else {
        (*module_accessor).battle_object_id
    };
    let boss_id = if boss_boma.is_null() {
        0
    } else {
        (*boss_boma).battle_object_id
    };
    collect_manager_iron_balls(host_id, boss_id, &mut ids, &mut count);

    for index in 0..count {
        despawn_master_iron_ball(ids[index]);
    }
    clear_master_iron_ball_ids();
}

#[inline(always)]
unsafe fn cancel_master_iron_ball(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
    reason: &str,
) {
    let entry_id = ENTRY_ID;
    let last_iron_ball_id = MASTER_LAST_IRON_BALL_ID[ENTRY_ID];
    println!(
        "[PB][MasterHand][IronBall] cancel reason={} entry={} ball=0x{:x}",
        reason, entry_id, last_iron_ball_id,
    );
    purge_master_iron_balls(module_accessor, boss_boma);
    MASTER_IRON_BALL_OFFSTAGE_FRAMES[ENTRY_ID] = 0;
    MASTER_IRON_BALL_SMOOTH_CANCEL[ENTRY_ID] = true;
    MASTER_IRON_BALL_PURGE_LEFT[ENTRY_ID] = MASTER_IRON_BALL_PURGE_DURATION;
    if !boss_boma.is_null() {
        WorkModule::off_flag(
            boss_boma,
            *ITEM_MASTERHAND_INSTANCE_WORK_FLAG_IRON_BALL_CREATE,
        );
        WorkModule::off_flag(
            boss_boma,
            *ITEM_MASTERHAND_INSTANCE_WORK_FLAG_IRON_BALL_THROW,
        );
        StatusModule::change_status_request_from_script(
            boss_boma,
            *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_END,
            true,
        );
    }
    MASTER_STATE[ENTRY_ID].controllable = false;
    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
}

#[inline(always)]
unsafe fn acquire_crazy_hand_item(
    module_accessor: *mut BattleObjectModuleAccessor,
    entry_id: usize,
) -> Option<*mut BattleObjectModuleAccessor> {
    let boss_boma =
        boss_helpers::acquire_boss_item(module_accessor, &raw mut BOSS_ID_2, *ITEM_KIND_CRAZYHAND)?;
    let _ = configure_boss_owner_mode(boss_boma, entry_id);
    crate::boss_log!(
        "[PB][CrazyHand][Acquire] entry={} tracked_id=0x{:x} boss_kind={} boss_status={} host_scale={:.4}",
        entry_id,
        BOSS_ID_2[entry_id.min(7)],
        smash::app::utility::get_kind(&mut *boss_boma),
        StatusModule::status_kind(boss_boma),
        ModelModule::scale(module_accessor)
    );
    Some(boss_boma)
}

#[inline(always)]
unsafe fn initialize_master_hand_boss(
    boss_boma: *mut BattleObjectModuleAccessor,
    get_boss_intensity: f32,
) {
    WorkModule::set_int(
        boss_boma,
        *ITEM_TRAIT_FLAG_BOSS,
        *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
    );
    WorkModule::set_float(
        boss_boma,
        get_boss_intensity,
        *ITEM_INSTANCE_WORK_FLOAT_LEVEL,
    );
    WorkModule::set_float(boss_boma, 1.0, *ITEM_INSTANCE_WORK_FLOAT_STRENGTH);
    WorkModule::on_flag(boss_boma, *ITEM_INSTANCE_WORK_FLAG_ANGRY);
    WorkModule::set_int(
        boss_boma,
        *ITEM_BOSS_MODE_ADVENTURE_HARD,
        *ITEM_INSTANCE_WORK_INT_BOSS_MODE,
    );
    WorkModule::set_int(
        boss_boma,
        *ITEM_VARIATION_MASTERHAND_CRAZYHAND_STANDARD,
        *ITEM_INSTANCE_WORK_INT_VARIATION,
    );
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
}

#[inline(always)]
unsafe fn initialize_crazy_hand_boss(
    boss_boma: *mut BattleObjectModuleAccessor,
    get_boss_intensity: f32,
) {
    WorkModule::set_int(
        boss_boma,
        *ITEM_BOSS_MODE_ADVENTURE_HARD,
        *ITEM_INSTANCE_WORK_INT_BOSS_MODE,
    );
    WorkModule::set_float(
        boss_boma,
        get_boss_intensity,
        *ITEM_INSTANCE_WORK_FLOAT_LEVEL,
    );
    WorkModule::set_float(boss_boma, 1.0, *ITEM_INSTANCE_WORK_FLOAT_STRENGTH);
    WorkModule::on_flag(boss_boma, *ITEM_INSTANCE_WORK_FLAG_ANGRY);
    WorkModule::set_int(
        boss_boma,
        *ITEM_TRAIT_FLAG_BOSS,
        *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
    );
    WorkModule::set_int(
        boss_boma,
        *ITEM_VARIATION_CRAZYHAND_MASTERHAND_STANDARD,
        *ITEM_INSTANCE_WORK_INT_VARIATION,
    );
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
}

#[inline(always)]
unsafe fn restore_master_hand_after_item_wipe(
    module_accessor: *mut BattleObjectModuleAccessor,
    fighter_manager: *mut smash::app::FighterManager,
) -> Option<()> {
    if module_accessor.is_null() || !sv_information::is_ready_go() || MASTER_STATE[ENTRY_ID].dead {
        return Some(());
    }
    if !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager) {
        return Some(());
    }

    let entry = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
    ENTRY_ID = entry;
    let tracked_id = BOSS_ID[entry];
    if tracked_id != 0 && sv_battle_object::is_active(tracked_id) {
        boss_helpers::ensure_boss_item_visible(sv_battle_object::module_accessor(tracked_id));
        return Some(());
    }
    if let Some((_, held_id, _)) =
        boss_helpers::held_item_by_kind(module_accessor, &[*ITEM_KIND_MASTERHAND])
    {
        BOSS_ID[entry] = held_id;
        return Some(());
    }

    ItemModule::remove_all(module_accessor);
    reset_master_runtime_for_spawn();
    MASTER_STATE[ENTRY_ID].exists_public = true;
    MASTER_STATE[ENTRY_ID].result_spawned = false;
    MASTER_EXISTS[ENTRY_ID] = true;
    let boss_boma = acquire_master_hand_item(module_accessor, entry)?;
    initialize_master_hand_boss(boss_boma, CONFIG.options.boss_difficulty.unwrap_or(10.0));
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
    ModelModule::set_scale(module_accessor, 0.0001);
    let boss_pos = Vector3f {
        x: PostureModule::pos_x(module_accessor),
        y: PostureModule::pos_y(module_accessor),
        z: PostureModule::pos_z(module_accessor),
    };
    PostureModule::set_pos(boss_boma, &boss_pos);
    StatusModule::change_status_request_from_script(
        boss_boma,
        *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE,
        true,
    );
    MotionModule::change_motion(
        boss_boma,
        Hash40::new("wait"),
        0.0,
        1.0,
        false,
        0.0,
        false,
        false,
    );
    if !boss_helpers::is_operation_cpu_entry(fighter_manager, entry) {
        MASTER_STATE[ENTRY_ID].controllable = true;
    }
    crate::boss_log!(
        "[PB][Recover] entry {}: restored Master Hand after item wipe tracked_id=0x{:x} tracked_kind={} tracked_status={} cpu_entry={} host_scale={:.4}",
        entry,
        BOSS_ID[entry],
        smash::app::utility::get_kind(&mut *boss_boma),
        StatusModule::status_kind(boss_boma),
        boss_helpers::is_operation_cpu_entry(fighter_manager, entry),
        ModelModule::scale(module_accessor)
    );
    Some(())
}

#[inline(always)]
unsafe fn restore_crazy_hand_after_item_wipe(
    module_accessor: *mut BattleObjectModuleAccessor,
    fighter_manager: *mut smash::app::FighterManager,
) -> Option<()> {
    if module_accessor.is_null() || !sv_information::is_ready_go() || CRAZY_STATE[ENTRY_ID_2].dead {
        return Some(());
    }
    if !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager) {
        return Some(());
    }

    let entry = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
    ENTRY_ID_2 = entry;
    let tracked_id = BOSS_ID_2[entry];
    if tracked_id != 0 && sv_battle_object::is_active(tracked_id) {
        boss_helpers::ensure_boss_item_visible(sv_battle_object::module_accessor(tracked_id));
        return Some(());
    }
    if let Some((_, held_id, _)) =
        boss_helpers::held_item_by_kind(module_accessor, &[*ITEM_KIND_CRAZYHAND])
    {
        BOSS_ID_2[entry] = held_id;
        return Some(());
    }

    ItemModule::remove_all(module_accessor);
    reset_crazy_runtime_for_spawn();
    CRAZY_STATE[ENTRY_ID_2].exists_public = true;
    CRAZY_STATE[ENTRY_ID_2].result_spawned = false;
    CRAZY_EXISTS[ENTRY_ID_2] = true;
    let boss_boma = acquire_crazy_hand_item(module_accessor, entry)?;
    initialize_crazy_hand_boss(boss_boma, CONFIG.options.boss_difficulty.unwrap_or(10.0));
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
    ModelModule::set_scale(module_accessor, 0.0001);
    let boss_pos = Vector3f {
        x: PostureModule::pos_x(module_accessor),
        y: PostureModule::pos_y(module_accessor),
        z: PostureModule::pos_z(module_accessor),
    };
    PostureModule::set_pos(boss_boma, &boss_pos);
    StatusModule::change_status_request_from_script(
        boss_boma,
        *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE,
        true,
    );
    MotionModule::change_motion(
        boss_boma,
        Hash40::new("wait"),
        0.0,
        1.0,
        false,
        0.0,
        false,
        false,
    );
    if !boss_helpers::is_operation_cpu_entry(fighter_manager, entry) {
        CRAZY_STATE[ENTRY_ID_2].controllable = true;
    }
    crate::boss_log!(
        "[PB][Recover] entry {}: restored Crazy Hand after item wipe tracked_id=0x{:x} tracked_kind={} tracked_status={} cpu_entry={} host_scale={:.4}",
        entry,
        BOSS_ID_2[entry],
        smash::app::utility::get_kind(&mut *boss_boma),
        StatusModule::status_kind(boss_boma),
        boss_helpers::is_operation_cpu_entry(fighter_manager, entry),
        ModelModule::scale(module_accessor)
    );
    Some(())
}

#[skyline::hook(replace = MH_CHAKRAM_THROW_SUB)]
unsafe fn mh_chakram_throw_sub(item: &mut L2CAgentBase) -> L2CValue {
    let lua_state = item.lua_state_agent;
    let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
    if weapon_owner_is_player(lua_state) && AttackModule::is_attack(module_accessor, 0, false) {
        AttackModule::set_target_category(module_accessor, 0, *COLLISION_CATEGORY_MASK_ALL as u32);
    }
    original!()(item)
}

#[skyline::hook(replace = MH_IRON_BALL_THROW_SUB)]
unsafe fn mh_iron_ball_throw_sub(item: &mut L2CAgentBase) -> L2CValue {
    let lua_state = item.lua_state_agent;
    let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
    if weapon_owner_is_player(lua_state) && AttackModule::is_attack(module_accessor, 0, false) {
        AttackModule::set_target_category(module_accessor, 0, *COLLISION_CATEGORY_MASK_ALL as u32);
    }
    original!()(item)
}

#[skyline::hook(replace = MH_KENZAN_NEEDLE_SUB)]
unsafe fn mh_kenzan_needle_sub(item: &mut L2CAgentBase) -> L2CValue {
    let lua_state = item.lua_state_agent;
    let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
    if weapon_owner_is_player(lua_state) {
        if AttackModule::is_attack(module_accessor, 0, false) {
            AttackModule::set_target_category(
                module_accessor,
                0,
                *COLLISION_CATEGORY_MASK_ALL as u32,
            );
        }
        if AttackModule::is_attack(module_accessor, 1, false) {
            AttackModule::set_target_category(
                module_accessor,
                1,
                *COLLISION_CATEGORY_MASK_ALL as u32,
            );
        }
    }
    original!()(item)
}

#[inline(always)]
unsafe fn install_masterhand_kenzan_status(item: &mut L2CAgentBase) {
    let mh_kenzan_coroutine_func: &mut skyline::libc::c_void =
        std::mem::transmute(L2CValue::Ptr(mh_kenzan_coroutine as *const () as _).get_ptr());
    item.sv_set_status_func(
        L2CValue::I32(*ITEM_MASTERHAND_STATUS_KIND_KENZAN),
        L2CValue::I32(*ITEM_LUA_SCRIPT_STATUS_FUNC_STATUS_COROUTINE),
        mh_kenzan_coroutine_func,
    );
    let mh_kenzan_status_func: &mut skyline::libc::c_void =
        std::mem::transmute(L2CValue::Ptr(mh_kenzan_status as *const () as _).get_ptr());
    item.sv_set_status_func(
        L2CValue::I32(*ITEM_MASTERHAND_STATUS_KIND_KENZAN),
        L2CValue::I32(*ITEM_LUA_SCRIPT_STATUS_FUNC_STATUS),
        mh_kenzan_status_func,
    );
}

#[skyline::hook(replace = MH_WAIT_TIME_SETTING)]
unsafe fn mh_wait_time_setting(item: &mut L2CAgentBase) -> L2CValue {
    let lua_state = item.lua_state_agent;
    let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
    if WorkModule::is_flag(module_accessor, ITEM_INSTANCE_WORK_FLAG_PLAYER) {
        install_masterhand_kenzan_status(item);
    }
    original!()(item)
}

#[skyline::hook(replace = CH_FIRE_CHARIOT_MOTION, inline)]
unsafe fn ch_chariot_motion(ctx: &InlineCtx) {
    let agent_base: &mut L2CAgentBase =
        &mut *std::ptr::with_exposed_provenance_mut::<L2CAgentBase>(ctx.registers[20].x() as usize);
    if WorkModule::is_flag(agent_base.module_accessor, ITEM_INSTANCE_WORK_FLAG_PLAYER) == false {
        return;
    }
    let value: u64 = hash40("fire_chariot_start_5");
    asm!("mov x0, {}", in(reg) value);
}

#[skyline::hook(replace = CH_CHARIOT_SPEED, inline)]
unsafe fn ch_chariot_speed(ctx: &InlineCtx) {
    let agent_base: &mut L2CAgentBase =
        &mut *std::ptr::with_exposed_provenance_mut::<L2CAgentBase>(ctx.registers[22].x() as usize);
    if WorkModule::is_flag(agent_base.module_accessor, ITEM_INSTANCE_WORK_FLAG_PLAYER) == false {
        return;
    }
    let chariot_speed: f32 = 10.0;
    asm!("fmov s0, w8", in("w8") chariot_speed);
}

#[skyline::hook(replace = CH_CHARIOT_RADIUS_MIN, inline)]
unsafe fn ch_chariot_radius_min(ctx: &InlineCtx) {
    let agent_base: &mut L2CAgentBase =
        &mut *std::ptr::with_exposed_provenance_mut::<L2CAgentBase>(ctx.registers[22].x() as usize);
    if WorkModule::is_flag(agent_base.module_accessor, ITEM_INSTANCE_WORK_FLAG_PLAYER) == false {
        return;
    }
    let min_radius: f32 = 35.0;
    asm!("fmov s0, w8", in("w8") min_radius);
}

#[skyline::hook(replace = CH_CHARIOT_RADIUS_MAX, inline)]
unsafe fn ch_chariot_radius_max(ctx: &InlineCtx) {
    let agent_base: &mut L2CAgentBase =
        &mut *std::ptr::with_exposed_provenance_mut::<L2CAgentBase>(ctx.registers[22].x() as usize);
    if WorkModule::is_flag(agent_base.module_accessor, ITEM_INSTANCE_WORK_FLAG_PLAYER) == false {
        return;
    }
    let max_radius: f32 = 70.0;
    asm!("fmov s0, w8", in("w8") max_radius);
}

unsafe fn mh_kenzan_coroutine(item: &mut L2CAgentBase) -> L2CValue {
    let lua_state = item.lua_state_agent;
    let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
    let entry_id = boss_runtime::sanitize_entry_id(WorkModule::get_int(
        module_accessor,
        ITEM_INSTANCE_WORK_INT_ENTRY_ID,
    ) as usize);
    MASTER_KENZAN_SPAWNED[entry_id] = false;
    println!(
        "[PB][MasterHand][Kenzan] coroutine start status={} motion={} pos=({:.2},{:.2},{:.2})",
        StatusModule::status_kind(module_accessor),
        MotionModule::motion_kind(module_accessor),
        PostureModule::pos_x(module_accessor),
        PostureModule::pos_y(module_accessor),
        PostureModule::pos_z(module_accessor),
    );
    MotionModule::change_motion(
        module_accessor,
        Hash40::new("kenzan"),
        0.0,
        1.0,
        false,
        0.0,
        false,
        false,
    );
    smash::app::boss_private::main_energy_from_param(
        lua_state,
        ItemKind(*ITEM_KIND_MASTERHAND),
        Hash40::new("energy_param_kenzan"),
        0.0,
    );
    L2CValue::I32(0)
}

unsafe fn mh_kenzan_status(item: &mut L2CAgentBase) -> L2CValue {
    let lua_state = item.lua_state_agent;
    let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
    let entry_id = boss_runtime::sanitize_entry_id(WorkModule::get_int(
        module_accessor,
        ITEM_INSTANCE_WORK_INT_ENTRY_ID,
    ) as usize);
    if MotionModule::is_end(module_accessor) && !MASTER_KENZAN_SPAWNED[entry_id] {
        let spawn_x = PostureModule::pos_x(module_accessor)
            + (MASTER_KENZAN_SPAWN_X_OFFSET * PostureModule::lr(module_accessor));
        let kenzan_id = smash::app::boss_private::create_weapon(
            lua_state,
            ItemKind(*ITEM_KIND_MASTERHANDKENZAN),
            spawn_x,
            0.0,
            0.0,
            PostureModule::lr(module_accessor),
        ) as u32;
        println!(
            "[PB][MasterHand][Kenzan] motion end entry={} boss_id=0x{:x} spawn_x={:.2} spawn_offset={:.2} kenzan_id=0x{:x}",
            entry_id,
            BOSS_ID[entry_id],
            spawn_x,
            MASTER_KENZAN_SPAWN_X_OFFSET,
            kenzan_id,
        );
        if kenzan_id != 0 && sv_battle_object::is_active(kenzan_id) {
            let kenzan_boma = sv_battle_object::module_accessor(kenzan_id);
            if !kenzan_boma.is_null() {
                LinkModule::link(kenzan_boma, *ITEM_LINK_NO_MESSAGE, BOSS_ID[entry_id]);
                WorkModule::on_flag(kenzan_boma, ITEM_INSTANCE_WORK_FLAG_PLAYER);
                WorkModule::set_int(
                    kenzan_boma,
                    entry_id as i32,
                    ITEM_INSTANCE_WORK_INT_ENTRY_ID,
                );
            } else {
                println!("[PB][MasterHand][Kenzan] weapon accessor was null after create_weapon");
            }
        } else {
            println!("[PB][MasterHand][Kenzan] create_weapon failed or inactive");
        }
        MASTER_KENZAN_SPAWNED[entry_id] = true;
        StatusModule::change_status_request(
            module_accessor,
            *ITEM_MASTERHAND_STATUS_KIND_KENZAN_END,
            false,
        );
    }
    L2CValue::I32(0)
}

fn nro_hook(info: &skyline::nro::NroInfo) {
    if info.name == "item" {
        MASTERCRAZY_ITEM_HOOKS_ONCE.call_once(|| unsafe {
            let version = *crate::selection::TITLE_VERSION;
            let legacy_hooks = selection::supports_legacy_fixed_offsets(version);
            let module_base = (*info.module.ModuleObject).module_base as usize;
            let build_id = if version == (13, 0, 5) {
                std::ptr::read_unaligned((module_base + 0x40) as *const [u8; 32])
            } else {
                [0; 32]
            };
            if !supports_master_item_hooks(version, &build_id) {
                println!(
                    "[PB][HandItemHooks] version={}.{}.{} skipped=unverified_item_build native_item_code_unchanged",
                    version.0, version.1, version.2
                );
                return;
            }
            if legacy_hooks {
                CH_FIRE_CHARIOT_MOTION += module_base;
                skyline::install_hook!(ch_chariot_motion);
                CH_CHARIOT_SPEED += module_base;
                skyline::install_hook!(ch_chariot_speed);
                CH_CHARIOT_RADIUS_MAX += module_base;
                skyline::install_hook!(ch_chariot_radius_max);
                CH_CHARIOT_RADIUS_MIN += module_base;
                skyline::install_hook!(ch_chariot_radius_min);
            }
            MH_WAIT_TIME_SETTING += module_base;
            skyline::install_hook!(mh_wait_time_setting);
            MH_CHAKRAM_THROW_SUB += module_base;
            skyline::install_hook!(mh_chakram_throw_sub);
            MH_IRON_BALL_THROW_SUB += module_base;
            skyline::install_hook!(mh_iron_ball_throw_sub);
            MH_KENZAN_NEEDLE_SUB += module_base;
            skyline::install_hook!(mh_kenzan_needle_sub);
            println!(
                "[PB][HandItemHooks] version={}.{}.{} master_hooks=true chariot_hooks={} wait_time=0x54cd90 chakram=0x5643f0 iron_ball=0x569d50 kenzan_needle=0x56e7f0",
                version.0, version.1, version.2, legacy_hooks
            );
        });
    }
}

pub unsafe fn check_status() -> bool {
    MASTER_STATE[ENTRY_ID].exists_public
        || boss_runtime::any_exists_public(&raw const boss_runtime::MASTER_HAND_RUNTIME)
}

pub unsafe fn check_status_2() -> bool {
    CRAZY_STATE[ENTRY_ID_2].exists_public
        || boss_runtime::any_exists_public(&raw const boss_runtime::CRAZY_HAND_RUNTIME)
}

extern "C" fn once_per_fighter_frame(fighter: &mut L2CFighterCommon) {
    unsafe {
        let lua_state = fighter.lua_state_agent;
        let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
        if crate::should_quarantine_boss_frame(module_accessor) {
            return;
        }
        let fighter_kind = smash::app::utility::get_kind(module_accessor);
        if fighter_kind == *FIGHTER_KIND_MARIO {
            let selected_via_slot =
                selection::is_selected_css_boss(module_accessor, *ITEM_KIND_MASTERHAND);
            if !selected_via_slot {
                return;
            }
            ENTRY_ID = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
            // The paired entrance coordinator is the sole writer while the
            // native Entry2 pair is active. Returning before the ordinary
            // host/item logic prevents CPU recovery, entry setup, or a second
            // status request from competing with the synchronized entrance.
            if hand_entrance_owns_entry(ENTRY_ID, false) {
                hide_hand_host_entry_articles(module_accessor);
                return;
            }
            if !(0..ENTRY_ID)
                .any(|entry| BOSS_ID[entry] != 0 && sv_battle_object::is_active(BOSS_ID[entry]))
            {
                tick_finder_cooldown();
            }
            refresh_hand_partner(module_accessor, ENTRY_ID, false);
            let fighter_manager = boss_helpers::fighter_manager();

            if selected_via_slot {
                boss_helpers::clear_hidden_host_effects(module_accessor);
                let stage_id = smash::app::stage::get_stage_id();
                if boss_helpers::is_boss_preview_stage(stage_id) {
                    let lua_state = fighter.lua_state_agent;
                    let module_accessor =
                        smash::app::sv_system::battle_object_module_accessor(lua_state);
                    if ModelModule::scale(module_accessor) != 0.0001
                        || !ItemModule::is_have_item(module_accessor, 0)
                        || boss_helpers::needs_wol_preview_item(module_accessor, *ITEM_KIND_MASTERHAND)
                    {
                        ItemModule::remove_all(module_accessor);
                        ModelModule::set_scale(module_accessor, 0.0001);
                        let Some(boss_boma) = acquire_master_hand_item(module_accessor, ENTRY_ID) else {
                            return;
                        };
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::apply_classic_staffroll_item(
                                boss_boma,
                                "master_hand",
                            );
                        } else {
                            ModelModule::set_scale(boss_boma, 0.08);
                            MotionModule::change_motion(
                                boss_boma,
                                Hash40::new("wait"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                    }
                    if ModelModule::scale(module_accessor) == 0.0001 {
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::maintain_classic_staffroll_look(
                                module_accessor,
                                "master_hand",
                            );
                        } else {
                            MotionModule::change_motion(
                                module_accessor,
                                Hash40::new("none"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                            ModelModule::set_joint_rotate(
                                module_accessor,
                                Hash40::new("root"),
                                &mut Vector3f {
                                    x: -270.0,
                                    y: 180.0,
                                    z: -90.0,
                                },
                                smash::app::MotionNodeRotateCompose {
                                    _address: *MOTION_NODE_ROTATE_COMPOSE_BEFORE as u8,
                                },
                                ModelModule::rotation_order(module_accessor),
                            );
                        }
                    }
                } else if !boss_helpers::is_boss_passthrough_stage(stage_id) {
                    if restore_master_hand_after_item_wipe(module_accessor, fighter_manager).is_none() {
                        return;
                    }
                    if sv_information::is_ready_go() == false {
                        let entry = boss_helpers::entry_id(module_accessor);
                        let needs_entry_init = !hand_entrance_owns_entry(entry, false)
                            && boss_helpers::needs_hidden_host_entry_init(
                                module_accessor,
                                &raw const BOSS_ID,
                                entry,
                            );
                        if needs_entry_init {
                            MASTER_STATE[ENTRY_ID].dead = false;
                            MASTER_STATE[ENTRY_ID].controllable = true;
                            // This reset must happen once for a new hidden
                            // host, not on every pre-Ready-Go frame. The old
                            // unconditional call released HandEntrance while
                            // its native pair was already active.
                            reset_master_runtime_for_spawn();
                        }
                        let lua_state = fighter.lua_state_agent;
                        let module_accessor =
                            smash::app::sv_system::battle_object_module_accessor(lua_state);
                        let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                        ENTRY_ID = WorkModule::get_int(
                            module_accessor,
                            *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID,
                        ) as usize;
                        let needs_entry_init = !hand_entrance_owns_entry(ENTRY_ID, false)
                            && boss_helpers::needs_hidden_host_entry_init(
                                module_accessor,
                                &raw const BOSS_ID,
                                ENTRY_ID,
                            );
                        if needs_entry_init {
                            MASTER_STATE[ENTRY_ID].exists_public = true;
                            MASTER_STATE[ENTRY_ID].result_spawned = false;
                            CRAZY_STATE[ENTRY_ID_2].result_spawned = false;
                            MASTER_EXISTS[ENTRY_ID] = true;
                            let Some(boss_boma) = acquire_master_hand_item(module_accessor, ENTRY_ID) else {
                                return;
                            };
                            initialize_master_hand_boss(boss_boma, get_boss_intensity);
                            ModelModule::set_scale(module_accessor, 0.0001);
                            let host_pos = Vector3f {
                                x: PostureModule::pos_x(module_accessor),
                                y: PostureModule::pos_y(module_accessor),
                                z: PostureModule::pos_z(module_accessor),
                            };
                            PostureModule::set_pos(boss_boma, &host_pos);
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_STATUS_KIND_FOR_BOSS_START,
                                true,
                            );
                        }
                    }

                    if !smash::app::smashball::is_training_mode()
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                        && StatusModule::status_kind(module_accessor) != *FIGHTER_STATUS_KIND_DEAD
                        && !MASTER_STATE[ENTRY_ID].stop
                        && !CONFIG.options.boss_respawn.unwrap_or(false)
                    {
                        StatusModule::change_status_request_from_script(
                            module_accessor,
                            *FIGHTER_STATUS_KIND_DEAD,
                            true,
                        );
                    }
                    if !smash::app::smashball::is_training_mode()
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                        && StatusModule::status_kind(module_accessor)
                            != *FIGHTER_STATUS_KIND_STANDBY
                        && StatusModule::status_kind(module_accessor) != *FIGHTER_STATUS_KIND_DEAD
                        && MASTER_STATE[ENTRY_ID].stop
                        && !CONFIG.options.boss_respawn.unwrap_or(false)
                    {
                        StatusModule::change_status_request_from_script(
                            module_accessor,
                            *FIGHTER_STATUS_KIND_STANDBY,
                            true,
                        );
                        let x = 0.0;
                        let y = 0.0;
                        let z = 0.0;
                        let module_pos = Vector3f { x: x, y: y, z: z };
                        PostureModule::set_pos(module_accessor, &module_pos);
                    }

                    // Respawn in case of Squad Strike or Specific Circumstances

                    if sv_information::is_ready_go()
                        && !ItemModule::is_have_item(module_accessor, 0)
                        && ModelModule::scale(module_accessor) == 0.0001
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                    {
                        if smash::app::smashball::is_training_mode()
                            || CONFIG.options.boss_respawn.unwrap_or(false)
                        {
                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_FALL,
                                true,
                            );
                            MASTER_STATE[ENTRY_ID].dead = false;
                            MASTER_STATE[ENTRY_ID].controllable = true;
                            reset_master_runtime_for_spawn();
                            MASTER_TEAM[ENTRY_ID] = TeamModule::team_no(module_accessor);
                            let lua_state = fighter.lua_state_agent;
                            let module_accessor =
                                smash::app::sv_system::battle_object_module_accessor(lua_state);
                            let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                            ENTRY_ID = WorkModule::get_int(
                                module_accessor,
                                *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID,
                            ) as usize;
                            MASTER_STATE[ENTRY_ID].exists_public = true;
                            MASTER_STATE[ENTRY_ID].result_spawned = false;
                            CRAZY_STATE[ENTRY_ID_2].result_spawned = false;
                            MASTER_EXISTS[ENTRY_ID] = true;
                            let Some(boss_boma) = acquire_master_hand_item(module_accessor, ENTRY_ID) else {
                                return;
                            };
                            initialize_master_hand_boss(boss_boma, get_boss_intensity);
                            ModelModule::set_scale(module_accessor, 0.0001);
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE,
                                true,
                            );

                            let x = PostureModule::pos_x(module_accessor);
                            let y = PostureModule::pos_y(boss_boma);
                            let z = PostureModule::pos_z(module_accessor);
                            let module_pos = Vector3f { x: x, y: y, z: z };
                            PostureModule::set_pos(boss_boma, &module_pos);

                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == false
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                        }
                    }

                    // Flags and new damage stuff

                    if sv_information::is_ready_go() == true
                        && !MASTER_STATE[ENTRY_ID].dead
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        boss_helpers::ensure_boss_item_visible(boss_boma);
                        let x = PostureModule::pos_x(boss_boma);
                        let y = PostureModule::pos_y(boss_boma);
                        let z = PostureModule::pos_z(boss_boma);
                        MASTER_X_POS[ENTRY_ID] = x;
                        MASTER_Y_POS[ENTRY_ID] = y;
                        MASTER_Z_POS[ENTRY_ID] = z;
                        if WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP) != 999.0 {
                            let sub_hp = 999.0
                                - WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP);
                            DamageModule::add_damage(module_accessor, sub_hp, 0);
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
                        }
                        if configure_boss_owner_mode(boss_boma, ENTRY_ID) == Some(true) {
                            WorkModule::off_flag(
                                boss_boma,
                                *ITEM_INSTANCE_WORK_FLAG_AI_SOON_TO_BE_ATTACK,
                            );
                            WorkModule::off_flag(
                                boss_boma,
                                *ITEM_INSTANCE_WORK_FLAG_BOSS_KEYOFF_BGM,
                            );
                            WorkModule::off_flag(
                                boss_boma,
                                *ITEM_INSTANCE_WORK_FLAG_AI_IS_IN_EFFECT,
                            );
                        }
                        if lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                            // right
                            MASTER_FACING_LEFT[ENTRY_ID] = false;
                        }
                        if lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                            // left
                            MASTER_FACING_LEFT[ENTRY_ID] = true;
                        }
                        JostleModule::set_status(module_accessor, false);
                    }

                    if sv_information::is_ready_go()
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        if StatusModule::status_kind(boss_boma) == *ITEM_MASTERHAND_STATUS_KIND_BARK
                            && !CRAZY_USABLE[ENTRY_ID_2]
                            && !HAND_TEAM_AUTHORITY_ACTIVE
                        {
                            BARK[ENTRY_ID] = false;
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_WAIT_FEINT,
                                true,
                            );
                        }
                    }
                    if sv_information::is_ready_go() == true
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        if MotionModule::motion_kind(boss_boma) == hash40("wait")
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            SoundModule::stop_se(
                                boss_boma,
                                smash::phx::Hash40::new("se_boss_masterhand_chakram_fly"),
                                0,
                            );
                        }
                    }
                    // Team Attack Trigger
                    if sv_information::is_ready_go() == true
                        && !MASTER_STATE[ENTRY_ID].dead
                        && !(FINDER
                            && (ENTRY_ID == FINDER_MASTER_ENTRY || ENTRY_ID == FINDER_CRAZY_ENTRY))
                        && !HAND_TEAM_AUTHORITY_ACTIVE
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        if MotionModule::motion_kind(boss_boma) == hash40("wait")
                            && boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == true
                        {
                            if MASTER_STATE[ENTRY_ID].controllable == false
                                && smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                    == smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                || MASTER_STATE[ENTRY_ID].controllable
                                    && smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                                        == smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                            {
                                if boss_floor_dist(module_accessor, boss_boma) <= 40.0
                                    && boss_floor_dist(module_accessor, boss_boma) > 0.0
                                    && CRAZY_EXISTS[ENTRY_ID_2]
                                    && CRAZY_USABLE[ENTRY_ID_2]
                                    && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                {
                                    if lua_bind::PostureModule::lr(boss_boma) == -1.0 && CRAZY_FACING_RIGHT[ENTRY_ID_2] // Master Hand Facing left but Crazy Hand facing right, next line is opposite
                                    || lua_bind::PostureModule::lr(boss_boma) == 1.0 && !CRAZY_FACING_RIGHT[ENTRY_ID_2]
                                    {
                                        MASTER_STATE[ENTRY_ID].controllable = false;
                                        BARK[ENTRY_ID] = true;
                                        PUNCH[ENTRY_ID] = false;
                                        SHOCK[ENTRY_ID] = false;
                                        LASER[ENTRY_ID] = false;
                                        SCRATCH_BLOW[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_BARK,
                                            true,
                                        );
                                    }
                                }
                            } else if MASTER_STATE[ENTRY_ID].controllable == false
                                && smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                    == smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                || MASTER_STATE[ENTRY_ID].controllable
                                    && smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                                        == smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                            {
                                if boss_floor_dist(module_accessor, boss_boma) <= 50.0
                                    && boss_floor_dist(module_accessor, boss_boma) > 0.0
                                    && CRAZY_EXISTS[ENTRY_ID_2]
                                    && CRAZY_USABLE[ENTRY_ID_2]
                                    && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                {
                                    if lua_bind::PostureModule::lr(boss_boma) == -1.0 && CRAZY_FACING_RIGHT[ENTRY_ID_2] // Master Hand Facing left but Crazy Hand facing right, next line is opposite
                                    || lua_bind::PostureModule::lr(boss_boma) == 1.0 && !CRAZY_FACING_RIGHT[ENTRY_ID_2]
                                    {
                                        MASTER_STATE[ENTRY_ID].controllable = false;
                                        BARK[ENTRY_ID] = false;
                                        PUNCH[ENTRY_ID] = false;
                                        SHOCK[ENTRY_ID] = false;
                                        LASER[ENTRY_ID] = false;
                                        SCRATCH_BLOW[ENTRY_ID] = true;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW_START,
                                            true,
                                        );
                                    }
                                }
                            } else if MASTER_STATE[ENTRY_ID].controllable == false
                                && smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                    == smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                || MASTER_STATE[ENTRY_ID].controllable
                                    && smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                                        == smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                            {
                                if CRAZY_EXISTS[ENTRY_ID_2] == true
                                    && CRAZY_USABLE[ENTRY_ID_2]
                                    && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                {
                                    if lua_bind::PostureModule::lr(boss_boma) == -1.0 && CRAZY_FACING_RIGHT[ENTRY_ID_2] // Master Hand Facing left but Crazy Hand facing right, next line is opposite
                                    || lua_bind::PostureModule::lr(boss_boma) == 1.0 && !CRAZY_FACING_RIGHT[ENTRY_ID_2]
                                    {
                                        MASTER_STATE[ENTRY_ID].controllable = false;
                                        BARK[ENTRY_ID] = false;
                                        PUNCH[ENTRY_ID] = false;
                                        SHOCK[ENTRY_ID] = true;
                                        LASER[ENTRY_ID] = false;
                                        SCRATCH_BLOW[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK_START,
                                            true,
                                        );
                                    }
                                }
                            }
                        }
                    }

                    // STUBS AI

                    if sv_information::is_ready_go()
                        && !MASTER_STATE[ENTRY_ID].dead
                        && !(FINDER
                            && (ENTRY_ID == FINDER_MASTER_ENTRY || ENTRY_ID == FINDER_CRAZY_ENTRY))
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        crate::aim::tick(ENTRY_ID, fighter.lua_state_agent, module_accessor, boss_boma, !boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID));
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                            && StatusModule::status_kind(boss_boma)
                                != *ITEM_MASTERHAND_STATUS_KIND_GOOPAA
                            && StatusModule::status_kind(boss_boma)
                                != *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                        {
                            if MASTER_STATE[ENTRY_ID].controllable {
                                MotionModule::set_rate(boss_boma, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 1.0,
                                );
                                if StatusModule::status_kind(boss_boma)
                                    != *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_START
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_FALL
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_LOOP
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_END
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_TURN
                                {
                                    MotionModule::change_motion(
                                        boss_boma,
                                        smash::phx::Hash40::new("wait"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT,
                                        true,
                                    );
                                }
                                if StatusModule::status_kind(boss_boma)
                                    == *ITEM_MASTERHAND_STATUS_KIND_TURN
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_START
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_FALL
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_LOOP
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_DOWN_END
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_TURN
                                {
                                    MotionModule::change_motion(
                                        boss_boma,
                                        smash::phx::Hash40::new("wait"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    if sv_information::is_ready_go() == true {
                        if MASTER_STATE[ENTRY_ID].dead == true
                            && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID[boss_helpers::entry_id(module_accessor)],
                            );
                            if MASTER_STATE[ENTRY_ID].stop == false
                                && CONFIG.options.boss_respawn.unwrap_or(false)
                                && StatusModule::status_kind(module_accessor)
                                    != *FIGHTER_STATUS_KIND_STANDBY
                            {
                                StatusModule::change_status_request_from_script(
                                    module_accessor,
                                    *FIGHTER_STATUS_KIND_STANDBY,
                                    true,
                                );
                            }
                            MASTER_EXISTS[ENTRY_ID] = false;
                            if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_DEAD
                                || StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_DEAD
                                    && MotionModule::frame(boss_boma) > 250.0
                            {
                                HitModule::set_whole(
                                    module_accessor,
                                    smash::app::HitStatus(*HIT_STATUS_OFF),
                                    0,
                                );
                                HitModule::set_whole(
                                    boss_boma,
                                    smash::app::HitStatus(*HIT_STATUS_OFF),
                                    0,
                                );
                                ItemModule::remove_all(module_accessor);
                                if MASTER_STATE[ENTRY_ID].stop == false
                                    && CONFIG.options.boss_respawn.unwrap_or(false)
                                {
                                    StatusModule::change_status_request_from_script(
                                        module_accessor,
                                        *FIGHTER_STATUS_KIND_DEAD,
                                        true,
                                    );
                                    MASTER_STATE[ENTRY_ID].stop = true;
                                }
                                if MASTER_STATE[ENTRY_ID].stop == false
                                    && !CONFIG.options.boss_respawn.unwrap_or(false)
                                {
                                    boss_helpers::request_hidden_host_stock_drain(
                                        module_accessor,
                                        fighter_manager,
                                        ENTRY_ID,
                                        &raw mut MASTER_STATE[ENTRY_ID].stop,
                                    );
                                }
                            }
                        }
                    }

                    if MASTER_STATE[ENTRY_ID].dead == true {
                        if sv_information::is_ready_go() == true
                            && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID[boss_helpers::entry_id(module_accessor)],
                            );
                            if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_DEAD {
                                if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_STANDBY
                                {
                                    MASTER_EXISTS[ENTRY_ID] = false;
                                    if lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                                        // left
                                        let vec3 = Vector3f {
                                            x: 0.0,
                                            y: 0.0,
                                            z: 0.0,
                                        };
                                        PostureModule::set_rot(boss_boma, &vec3, 0);
                                    }
                                    if lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                                        // right
                                        let vec3 = Vector3f {
                                            x: 0.0,
                                            y: 180.0,
                                            z: 0.0,
                                        };
                                        PostureModule::set_rot(boss_boma, &vec3, 0);
                                    }
                                    if MotionModule::frame(boss_boma) == 0.0 {
                                        smash_script::macros::CAM_ZOOM_IN_arg5(
                                            fighter, 0.0, 0.0, 5.0, 0.0, 0.0,
                                        );
                                        smash_script::macros::EFFECT_OFF_KIND(
                                            fighter,
                                            Hash40::new("sys_dead"),
                                            true,
                                            false,
                                        );
                                        smash_script::macros::EFFECT(
                                            fighter,
                                            Hash40::new("sys_bg_criticalhit"),
                                            Hash40::new("top"),
                                            0,
                                            7,
                                            0,
                                            0,
                                            0,
                                            0,
                                            1,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            false,
                                        );
                                        smash_script::macros::EFFECT(
                                            fighter,
                                            Hash40::new("sys_bg_boss_finishhit"),
                                            Hash40::new("top"),
                                            0,
                                            7,
                                            0,
                                            0,
                                            0,
                                            0,
                                            1,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            false,
                                        );
                                    }
                                    if MotionModule::frame(boss_boma) == 0.5 {
                                        SlowModule::set_whole(module_accessor, 100, 0);
                                    }
                                    if MotionModule::frame(boss_boma) == 1.0 {
                                        SlowModule::clear_whole(module_accessor);
                                        SlowModule::set_whole(module_accessor, 10, 0);
                                        CameraModule::reset_all(module_accessor);
                                    }
                                    if MotionModule::frame(boss_boma) >= 1.1 {
                                        CameraModule::reset_all(module_accessor);
                                    }
                                    if MotionModule::frame(boss_boma) >= 5.0 {
                                        CameraModule::reset_all(module_accessor);
                                        smash_script::macros::CAM_ZOOM_OUT(fighter);
                                        smash_script::macros::EFFECT_OFF_KIND(
                                            fighter,
                                            Hash40::new("sys_bg_criticalhit"),
                                            true,
                                            false,
                                        );
                                        smash_script::macros::EFFECT_OFF_KIND(
                                            fighter,
                                            Hash40::new("sys_bg_boss_finishhit"),
                                            true,
                                            false,
                                        );
                                        SlowModule::clear_whole(module_accessor);
                                    }
                                    if MotionModule::frame(boss_boma)
                                        >= MotionModule::end_frame(boss_boma)
                                    {
                                        MASTER_STATE[ENTRY_ID].exists_public = false;
                                        hide_defeated_hand(boss_boma);
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_STATUS_KIND_STANDBY,
                                            true,
                                        );
                                    }
                                }
                            } else if StatusModule::status_kind(boss_boma)
                                == *ITEM_STATUS_KIND_STANDBY
                            {
                                hide_defeated_hand(boss_boma);
                            }
                        }
                    }

                    if sv_information::is_ready_go() == false {
                        if StatusModule::status_kind(module_accessor) == *FIGHTER_STATUS_KIND_ENTRY
                        {
                            FighterManager::set_cursor_whole(fighter_manager, false);
                            hide_hand_host_entry_articles(module_accessor);
                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_WAIT,
                                true,
                            );
                        }
                    }

                    if ModelModule::scale(module_accessor) == 0.0001
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_ENTRY
                            && !CRAZY_EXISTS[ENTRY_ID_2]
                        {
                            MotionModule::set_rate(boss_boma, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_ENTRY
                            && CRAZY_EXISTS[ENTRY_ID_2]
                        {
                            MASTER_STATE[ENTRY_ID].controllable = true;
                            MotionModule::set_rate(boss_boma, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                            MASTER_TEAM[ENTRY_ID] = TeamModule::team_no(module_accessor);
                            if MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2] {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MotionModule::change_motion(
                                    boss_boma,
                                    smash::phx::Hash40::new("entry2"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                            }
                        }
                        if MotionModule::motion_kind(boss_boma) == smash::hash40("entry2") {
                            MotionModule::set_rate(boss_boma, 1.5);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.5,
                            );
                        }
                    }

                    // SET FIGHTER LOOP

                    if sv_information::is_ready_go() == true {
                        if StatusModule::status_kind(module_accessor)
                            != *FIGHTER_STATUS_KIND_STANDBY
                        {
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_LANDING,
                            ); // I did yoink these transition terms and ability to hide the player cursor from Claude's awesome mod which can be found here: https://github.com/ClaudevonRiegan/Playable_Bosses
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_SPECIAL,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ITEM,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_SPECIAL,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_JUMP_AERIAL,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_TREAD_JUMP,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ITEM_THROW,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ATTACK,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_WALL_JUMP,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ESCAPE,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_CATCH,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_JUMP,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_GUARD,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ATTACK,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ESCAPE,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_CLIFF,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_LASSO,
                            );
                            FighterManager::set_cursor_whole(fighter_manager, false);
                            fighter.set_situation(SITUATION_KIND_AIR.into());
                            GroundModule::set_correct(
                                module_accessor,
                                smash::app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR),
                            );
                            MotionModule::change_motion(
                                module_accessor,
                                Hash40::new("fall"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                    }

                    if MASTER_STATE[ENTRY_ID].dead == false {
                        // SET POS AND STOPS OUT OF BOUNDS
                        if !(FINDER
                            && (ENTRY_ID == FINDER_MASTER_ENTRY || ENTRY_ID == FINDER_CRAZY_ENTRY))
                            && ModelModule::scale(module_accessor) == 0.0001
                            && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID[boss_helpers::entry_id(module_accessor)],
                            );
                            if FighterUtil::is_hp_mode(module_accessor) == true {
                                if StatusModule::status_kind(module_accessor)
                                    == *FIGHTER_STATUS_KIND_DEAD
                                    || StatusModule::status_kind(module_accessor) == 79
                                {
                                    if MASTER_STATE[ENTRY_ID].dead == false {
                                        MASTER_STATE[ENTRY_ID].controllable = false;
                                        MASTER_STATE[ENTRY_ID].dead = true;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_STATUS_KIND_DEAD,
                                            true,
                                        );
                                    }
                                }
                            }
                            let x = PostureModule::pos_x(boss_boma);
                            let y = PostureModule::pos_y(boss_boma);
                            let z = PostureModule::pos_z(boss_boma);
                            let boss_pos = Vector3f {
                                x: x,
                                y: y + 20.0,
                                z: z,
                            };
                            if !MASTER_STATE[ENTRY_ID].controllable
                                || boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == true
                            {
                                if PostureModule::pos_y(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0) + 160.0
                                {
                                    let boss_y_pos_2 = Vector3f {
                                        x: x,
                                        y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                {
                                    let boss_x_pos_1 = Vector3f {
                                        x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0) + 100.0
                                {
                                    let boss_x_pos_2 = Vector3f {
                                        x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    }
                                } else if PostureModule::pos_y(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                {
                                    let boss_y_pos_1 = Vector3f {
                                        x: x,
                                        y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: x,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    }
                                } else {
                                    PostureModule::set_pos(module_accessor, &boss_pos);
                                }
                            } else {
                                if PostureModule::pos_y(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0) + 160.0
                                {
                                    let boss_y_pos_2 = Vector3f {
                                        x: x,
                                        y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                {
                                    let boss_x_pos_1 = Vector3f {
                                        x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0) + 100.0
                                {
                                    let boss_x_pos_2 = Vector3f {
                                        x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    }
                                } else if PostureModule::pos_y(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                {
                                    let boss_y_pos_1 = Vector3f {
                                        x: x,
                                        y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    PostureModule::set_pos(boss_boma, &boss_y_pos_1);
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: x,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    }
                                } else {
                                    PostureModule::set_pos(module_accessor, &boss_pos);
                                }
                            }
                            if master_should_clamp_floor(boss_boma) {
                                boss_helpers::clamp_flying_boss_floor(
                                    module_accessor,
                                    boss_boma,
                                    MASTER_FLOAT_FLOOR_CLEARANCE,
                                );
                            }
                            let range = dead_range(fighter.lua_state_agent);
                            boss_helpers::sync_flying_boss_hidden_host(
                                module_accessor,
                                boss_boma,
                                range.x,
                                range.y,
                                range.z,
                                range.w,
                                100.0,
                            );
                        }
                    }

                    // DAMAGE MODULES

                    if BOSS_ID[boss_helpers::entry_id(module_accessor)] == 0 {
                        return;
                    }
                    let boss_boma = sv_battle_object::module_accessor(
                        BOSS_ID[boss_helpers::entry_id(module_accessor)],
                    );
                    HitModule::set_whole(
                        module_accessor,
                        smash::app::HitStatus(*HIT_STATUS_OFF),
                        0,
                    );
                    HitModule::set_whole(boss_boma, smash::app::HitStatus(*HIT_STATUS_NORMAL), 0);

                    for i in 0..10 {
                        if AttackModule::is_attack(boss_boma, i, false) {
                            AttackModule::set_target_category(
                                boss_boma,
                                i,
                                *COLLISION_CATEGORY_MASK_ALL as u32,
                            );
                        }
                    }
                    if MASTER_IRON_BALL_PURGE_LEFT[ENTRY_ID] > 0 {
                        purge_master_iron_balls(module_accessor, boss_boma);
                        MASTER_IRON_BALL_PURGE_LEFT[ENTRY_ID] -= 1;
                    } else if MASTER_LAST_IRON_BALL_ID[ENTRY_ID] != 0 {
                        if !sv_battle_object::is_active(MASTER_LAST_IRON_BALL_ID[ENTRY_ID]) {
                            MASTER_LAST_IRON_BALL_ID[ENTRY_ID] = 0;
                            MASTER_IRON_BALL_OFFSTAGE_FRAMES[ENTRY_ID] = 0;
                        } else {
                            let iron_ball_boma = sv_battle_object::module_accessor(
                                MASTER_LAST_IRON_BALL_ID[ENTRY_ID],
                            );
                            if !iron_ball_boma.is_null() {
                                if AttackModule::is_attack(iron_ball_boma, 0, false) {
                                    AttackModule::set_target_category(
                                        iron_ball_boma,
                                        0,
                                        *COLLISION_CATEGORY_MASK_ALL as u32,
                                    );
                                }
                                if MotionModule::motion_kind(iron_ball_boma) == hash40("appear") {
                                    AttackModule::clear_all(iron_ball_boma);
                                }
                                if StatusModule::status_kind(iron_ball_boma)
                                    == *ITEM_MASTERHANDIRONBALL_STATUS_KIND_MOVE1
                                {
                                    action(
                                        iron_ball_boma,
                                        *ITEM_MASTERHANDIRONBALL_ACTION_SET_BOUND,
                                        0.0,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        iron_ball_boma,
                                        *ITEM_MASTERHANDIRONBALL_STATUS_KIND_MOVE2,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    if sv_information::is_ready_go() == true {
                        if FighterUtil::is_hp_mode(module_accessor) == false {
                            let hp = CONFIG.options.master_hand_hp();
                            if DamageModule::damage(module_accessor, 0) >= hp {
                                // HEALTH
                                if MASTER_STATE[ENTRY_ID].dead == false {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    MASTER_STATE[ENTRY_ID].dead = true;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_STATUS_KIND_DEAD,
                                        true,
                                    );
                                    if FINDER
                                        && (ENTRY_ID == FINDER_MASTER_ENTRY
                                            || ENTRY_ID == FINDER_CRAZY_ENTRY)
                                    {
                                        clear_finder_runtime_with_reason("master_death");
                                    }
                                }
                            }
                        }
                    }

                    // FIXES SPAWN

                    if MASTER_STATE[ENTRY_ID].dead == false {
                        if sv_information::is_ready_go() == true {
                            if MASTER_STATE[ENTRY_ID].jump_start == false {
                                MASTER_STATE[ENTRY_ID].jump_start = true;
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == true
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE,
                                        true,
                                    );
                                } else {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_WAIT_TIME,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    if sv_information::is_ready_go() == true && !MASTER_STATE[ENTRY_ID].dead {
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                        {
                            if smash::app::lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                                // right
                                let master_pos = Vector3f {
                                    x: CRAZY_X_POS[ENTRY_ID_2] + 100.0,
                                    y: CRAZY_Y_POS[ENTRY_ID_2],
                                    z: CRAZY_Z_POS[ENTRY_ID_2],
                                };
                                PostureModule::set_pos(boss_boma, &master_pos);
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                                // left
                                let master_pos = Vector3f {
                                    x: CRAZY_X_POS[ENTRY_ID_2] - 100.0,
                                    y: CRAZY_Y_POS[ENTRY_ID_2],
                                    z: CRAZY_Z_POS[ENTRY_ID_2],
                                };
                                PostureModule::set_pos(boss_boma, &master_pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_MASTERHAND_STATUS_KIND_BARK
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 95.0
                                && MotionModule::frame(boss_boma)
                                    <= MotionModule::end_frame(boss_boma) - 92.0
                            {
                                MotionModule::set_rate(boss_boma, 0.1);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 0.1,
                                );
                            } else {
                                MotionModule::set_rate(boss_boma, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 1.0,
                                );
                            }
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == false
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                    BARK[ENTRY_ID] = false;
                                }
                            }
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == true
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    BARK[ENTRY_ID] = false;
                                }
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 10.0
                            {
                                LASER[ENTRY_ID] = false;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 10.0
                            {
                                SCRATCH_BLOW[ENTRY_ID] = false;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_GOOPAA
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 10.0
                            {
                                PUNCH[ENTRY_ID] = false;
                            }
                        }
                        sync_hand_team_authority_from_flags(boss_boma, ENTRY_ID);
                        let hand_team_active = hand_team_authority_active_for_boma(boss_boma);
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == true {
                            MASTER_STATE[ENTRY_ID].controllable = false;
                        }
                        if !hand_team_active
                            && boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == true
                            && StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
                        {
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE,
                                true,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_DOWN_LOOP
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                            let stunned = !CONFIG.options.full_stun_duration.unwrap_or(false);
                            if stunned {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_DOWN_END,
                                    true,
                                );
                            }
                            MASTER_STATE[ENTRY_ID].controllable = false;
                        }
                        if MotionModule::motion_kind(boss_boma)
                            == smash::hash40("electroshock_start")
                            && SHOCK[ENTRY_ID]
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                            MASTER_STATE[ENTRY_ID].controllable = false;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                                && !MASTER_STATE[ENTRY_ID].dead
                            {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK,
                                    true,
                                );
                            }
                        }
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                            && StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK_END
                            && !MASTER_STATE[ENTRY_ID].controllable
                            && SHOCK[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                                SHOCK[ENTRY_ID] = false;
                            }
                        }
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == true
                            && StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK_END
                            && SHOCK[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                SHOCK[ENTRY_ID] = false;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WAIT_FEINT
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WAIT_TIME
                            || StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_WAIT
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
                            || MASTER_STATE[ENTRY_ID].controllable
                        {
                            MASTER_USABLE[ENTRY_ID] = true;
                        } else {
                            MASTER_USABLE[ENTRY_ID] = false;
                        }

                        if PUNCH[ENTRY_ID]
                            && StatusModule::status_kind(boss_boma)
                                != *ITEM_MASTERHAND_STATUS_KIND_GOOPAA
                            && CRAZY_EXISTS[ENTRY_ID_2]
                            && !MASTER_STATE[ENTRY_ID].dead
                            && MASTER_USABLE[ENTRY_ID]
                        {
                            MASTER_STATE[ENTRY_ID].controllable = false;
                            if smash::app::lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                                // right
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == true
                                {
                                    let master_pos = Vector3f {
                                        x: CRAZY_X_POS[ENTRY_ID_2] - 130.0,
                                        y: CRAZY_Y_POS[ENTRY_ID_2] + 15.0,
                                        z: CRAZY_Z_POS[ENTRY_ID_2],
                                    };
                                    PostureModule::set_pos(boss_boma, &master_pos);
                                } else {
                                    let master_pos = Vector3f {
                                        x: CRAZY_X_POS[ENTRY_ID_2] - 130.0,
                                        y: CRAZY_Y_POS[ENTRY_ID_2] + 10.0,
                                        z: CRAZY_Z_POS[ENTRY_ID_2],
                                    };
                                    PostureModule::set_pos(boss_boma, &master_pos);
                                }
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                                // left
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == true
                                {
                                    let master_pos = Vector3f {
                                        x: CRAZY_X_POS[ENTRY_ID_2] + 130.0,
                                        y: CRAZY_Y_POS[ENTRY_ID_2] + 15.0,
                                        z: CRAZY_Z_POS[ENTRY_ID_2],
                                    };
                                    PostureModule::set_pos(boss_boma, &master_pos);
                                } else {
                                    let master_pos = Vector3f {
                                        x: CRAZY_X_POS[ENTRY_ID_2] + 130.0,
                                        y: CRAZY_Y_POS[ENTRY_ID_2] + 10.0,
                                        z: CRAZY_Z_POS[ENTRY_ID_2],
                                    };
                                    PostureModule::set_pos(boss_boma, &master_pos);
                                }
                            }
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_GOOPAA,
                                true,
                            );
                        }
                        if PUNCH[ENTRY_ID]
                            && !MASTER_STATE[ENTRY_ID].dead
                            && StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_GOOPAA
                            && MASTER_USABLE[ENTRY_ID]
                        {
                            MotionModule::set_rate(boss_boma, 1.15);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.15,
                            );
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == true
                            {
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID],
                                    y: CRAZY_Y_POS[ENTRY_ID_2] + 15.0,
                                    z: CRAZY_Z_POS[ENTRY_ID_2],
                                };
                                PostureModule::set_pos(boss_boma, &master_pos);
                            } else {
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID],
                                    y: CRAZY_Y_POS[ENTRY_ID_2] + 10.0,
                                    z: CRAZY_Z_POS[ENTRY_ID_2],
                                };
                                PostureModule::set_pos(boss_boma, &master_pos);
                            }
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 10.0
                            {
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == false
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                        }

                        if (FINDER
                            && (ENTRY_ID == FINDER_MASTER_ENTRY || ENTRY_ID == FINDER_CRAZY_ENTRY))
                            && CRAZY_EXISTS[ENTRY_ID_2]
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            // The native Finder status owns the hand motion,
                            // partner synchronization, and camera/dead-area
                            // work. Do not replay the motion or pin the hand
                            // in place from this per-frame hook.
                            MASTER_STATE[ENTRY_ID].controllable = false;
                        } else if !(FINDER
                            && (ENTRY_ID == FINDER_MASTER_ENTRY || ENTRY_ID == FINDER_CRAZY_ENTRY))
                            && MotionModule::motion_kind(boss_boma) == hash40("finder")
                        {
                            crate::boss_log!(
                                "[PB][Finder][MasterRuntime] recover_after_clear status={} frame={:.1}/{:.1}",
                                StatusModule::status_kind(boss_boma),
                                MotionModule::frame(boss_boma),
                                MotionModule::end_frame(boss_boma)
                            );
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE,
                                    true,
                                );
                            } else {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            MotionModule::change_motion(
                                boss_boma,
                                Hash40::new("wait"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }

                        if LASER[ENTRY_ID]
                            && StatusModule::status_kind(boss_boma)
                                != *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                            && CRAZY_EXISTS[ENTRY_ID_2]
                            && !MASTER_STATE[ENTRY_ID].dead
                            && MASTER_USABLE[ENTRY_ID]
                        {
                            MASTER_STATE[ENTRY_ID].controllable = false;
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                            if smash::app::lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                                // right
                                let master_pos = Vector3f {
                                    x: CRAZY_X_POS[ENTRY_ID_2] + 130.0,
                                    y: CRAZY_Y_POS[ENTRY_ID_2],
                                    z: CRAZY_Z_POS[ENTRY_ID_2],
                                };
                                PostureModule::set_pos(boss_boma, &master_pos);
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                                // left
                                let master_pos = Vector3f {
                                    x: CRAZY_X_POS[ENTRY_ID_2] - 130.0,
                                    y: CRAZY_Y_POS[ENTRY_ID_2],
                                    z: CRAZY_Z_POS[ENTRY_ID_2],
                                };
                                PostureModule::set_pos(boss_boma, &master_pos);
                            }
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START,
                                true,
                            );
                        }
                        if LASER[ENTRY_ID]
                            && !MASTER_STATE[ENTRY_ID].dead
                            && StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                            && MASTER_USABLE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 10.0
                            {
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == false
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SATELLITE_GUN_START
                        {
                            MotionModule::set_rate(boss_boma, 1.4);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SATELLITE_GUN_FIRING
                        {
                            MotionModule::set_rate(boss_boma, 2.4);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SATELLITE_GUN_HOLD
                        {
                            MotionModule::set_rate(boss_boma, 2.4);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SATELLITE_GUN_SHOOT
                        {
                            MotionModule::set_rate(boss_boma, 2.4);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SATELLITE_GUN_END
                        {
                            MotionModule::set_rate(boss_boma, 1.4);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBI_BEAM
                        {
                            MotionModule::set_rate(boss_boma, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );

                            //Boss Control Stick Movement
                            // X Controllable
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            // Y Controllable
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            let pos = Vector3f {
                                x: CONTROLLER_X_MASTER[ENTRY_ID] * 0.75,
                                y: CONTROLLER_Y_MASTER[ENTRY_ID] * 0.75,
                                z: 0.0,
                            };
                            PostureModule::add_pos(boss_boma, &pos);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW_LOOP
                        {
                            MotionModule::set_rate(boss_boma, 1.2);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.2,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW
                        {
                            MotionModule::set_rate(boss_boma, 1.2);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.2,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_START
                        {
                            MotionModule::set_rate(boss_boma, 1.5);
                            //BOSS POSITION
                            //Boss Control Stick Movement
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 1.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 1.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOLD
                        {
                            WorkModule::off_flag(boss_boma, *ITEM_INSTANCE_WORK_FLAG_TARGET_FOUND);
                            WorkModule::set_float(
                                boss_boma,
                                0.0,
                                *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_X,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                0.0,
                                *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_Y,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                0.0,
                                *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_Z,
                            );
                            MotionModule::set_rate(boss_boma, 2.0);
                            //BOSS POSITION
                            //Boss Control Stick Movement
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 1.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 1.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOMING
                        {
                            MotionModule::set_rate(boss_boma, 2.0);
                            //BOSS POSITION
                            //Boss Control Stick Movement
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 1.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 1.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_END
                        {
                            MotionModule::set_rate(boss_boma, 2.0);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_HIPPATAKU_HOLD
                        {
                            MotionModule::set_rate(boss_boma, 1.2);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.2,
                            );
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == false
                            {
                                PostureModule::set_pos(
                                    boss_boma,
                                    &Vector3f {
                                        x: PostureModule::pos_x(boss_boma),
                                        y: Y_POS[ENTRY_ID],
                                        z: PostureModule::pos_z(boss_boma),
                                    },
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_HIPPATAKU
                            || StatusModule::status_kind(boss_boma) == 78
                        {
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == false
                            {
                                PostureModule::set_pos(
                                    boss_boma,
                                    &Vector3f {
                                        x: PostureModule::pos_x(boss_boma),
                                        y: Y_POS[ENTRY_ID],
                                        z: PostureModule::pos_z(boss_boma),
                                    },
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START
                        {
                            //Boss Control Stick Movement
                            // X Controllable
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            // Y Controllable
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            let pos = Vector3f {
                                x: CONTROLLER_X_MASTER[ENTRY_ID],
                                y: CONTROLLER_Y_MASTER[ENTRY_ID],
                                z: 0.0,
                            };
                            PostureModule::add_pos(boss_boma, &pos);
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING
                        {
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.75,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.75,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.75,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.75,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_PAINT_BALL_START
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            //Boss Control Stick Movement
                            // X Controllable
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            // Y Controllable
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            let pos = Vector3f {
                                x: CONTROLLER_X_MASTER[ENTRY_ID] * 0.75,
                                y: CONTROLLER_Y_MASTER[ENTRY_ID] * 0.75,
                                z: 0.0,
                            };
                            PostureModule::add_pos(boss_boma, &pos);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_PAINT_BALL
                        {
                            MASTER_STATE[ENTRY_ID].controllable = false;
                            MotionModule::set_rate(boss_boma, 1.1);
                            //Boss Control Stick Movement
                            // X Controllable
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            // Y Controllable
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            let pos = Vector3f {
                                x: CONTROLLER_X_MASTER[ENTRY_ID] * 0.75,
                                y: CONTROLLER_Y_MASTER[ENTRY_ID] * 0.75,
                                z: 0.0,
                            };
                            PostureModule::add_pos(boss_boma, &pos);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_PRE_MOVE
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL
                        {
                            MotionModule::set_rate(boss_boma, 1.3);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_START
                        {
                            MotionModule::set_rate(boss_boma, 1.3);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                            //Boss Control Stick Movement
                            // X Controllable
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            // Y Controllable
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            let pos = Vector3f {
                                x: CONTROLLER_X_MASTER[ENTRY_ID] * 0.75,
                                y: CONTROLLER_Y_MASTER[ENTRY_ID] * 0.75,
                                z: 0.0,
                            };
                            PostureModule::add_pos(boss_boma, &pos);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL
                        {
                            MotionModule::set_rate(boss_boma, 1.3);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                            //Boss Control Stick Movement
                            // X Controllable
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            // Y Controllable
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            let pos = Vector3f {
                                x: CONTROLLER_X_MASTER[ENTRY_ID] * 0.75,
                                y: CONTROLLER_Y_MASTER[ENTRY_ID] * 0.75,
                                z: 0.0,
                            };
                            PostureModule::add_pos(boss_boma, &pos);
                        }
                        if (StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_START
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_PRE_MOVE)
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            track_attached_master_iron_balls(module_accessor, boss_boma);
                            if boss_floor_y(module_accessor, boss_boma).is_none() {
                                MASTER_IRON_BALL_OFFSTAGE_FRAMES[ENTRY_ID] += 1;
                                if MASTER_IRON_BALL_OFFSTAGE_FRAMES[ENTRY_ID]
                                    > MASTER_IRON_BALL_OFFSTAGE_LIMIT
                                {
                                    cancel_master_iron_ball(
                                        module_accessor,
                                        boss_boma,
                                        "offstage_timeout",
                                    );
                                }
                            } else {
                                MASTER_IRON_BALL_OFFSTAGE_FRAMES[ENTRY_ID] = 0;
                            }
                            if WorkModule::is_flag(
                                boss_boma,
                                *ITEM_MASTERHAND_INSTANCE_WORK_FLAG_IRON_BALL_THROW,
                            ) && MASTER_IRON_BALL_PURGE_LEFT[ENTRY_ID] == 0
                            {
                                release_held_iron_balls(module_accessor);
                                release_held_iron_balls(boss_boma);
                                despawn_tracked_master_iron_balls();
                                let mut throw_joint = Vector3f {
                                    x: PostureModule::pos_x(boss_boma),
                                    y: PostureModule::pos_y(boss_boma),
                                    z: PostureModule::pos_z(boss_boma),
                                };
                                let throw_joint = ModelModule::joint_global_position(
                                    boss_boma,
                                    Hash40::new("throw"),
                                    &mut throw_joint,
                                    true,
                                );
                                let iron_ball_id = smash::app::boss_private::create_weapon(
                                    lua_state,
                                    ItemKind(*ITEM_KIND_MASTERHANDIRONBALL),
                                    throw_joint.x,
                                    throw_joint.y - 1.0,
                                    throw_joint.z,
                                    lua_bind::PostureModule::lr(boss_boma),
                                ) as u32;
                                if iron_ball_id != 0 && sv_battle_object::is_active(iron_ball_id) {
                                    track_master_iron_ball(iron_ball_id);
                                    let iron_ball_boma =
                                        sv_battle_object::module_accessor(iron_ball_id);
                                    if !iron_ball_boma.is_null() {
                                        LinkModule::remove_model_constraint(iron_ball_boma, true);
                                        if LinkModule::is_link(iron_ball_boma, *ITEM_LINK_NO_HAVE) {
                                            LinkModule::unlink(iron_ball_boma, *ITEM_LINK_NO_HAVE);
                                        }
                                        action(
                                            iron_ball_boma,
                                            *ITEM_MASTERHANDIRONBALL_ACTION_SET_BOUND,
                                            0.0,
                                        );
                                        StatusModule::change_status_request_from_script(
                                            iron_ball_boma,
                                            *ITEM_MASTERHANDIRONBALL_STATUS_KIND_MOVE2,
                                            true,
                                        );
                                    }
                                }
                                WorkModule::off_flag(
                                    boss_boma,
                                    *ITEM_MASTERHAND_INSTANCE_WORK_FLAG_IRON_BALL_CREATE,
                                );
                                WorkModule::off_flag(
                                    boss_boma,
                                    *ITEM_MASTERHAND_INSTANCE_WORK_FLAG_IRON_BALL_THROW,
                                );
                            }
                        } else {
                            MASTER_IRON_BALL_OFFSTAGE_FRAMES[ENTRY_ID] = 0;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_DRILL_START
                        {
                            MotionModule::set_rate(boss_boma, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_DRILL_END
                        {
                            MotionModule::set_rate(boss_boma, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_HIKOUKI_START
                        {
                            MotionModule::set_rate(boss_boma, 1.3);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.3,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_HIKOUKI
                        {
                            MotionModule::set_rate(boss_boma, 1.1);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.1,
                            );
                            //Boss Control Stick Movement
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.2,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.2,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_HIKOUKI_END
                        {
                            MotionModule::set_rate(boss_boma, 1.4);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.4,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_DOWN_START
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DOWN_LOOP
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DOWN_FALL
                            || StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DOWN_LANDING
                        {
                            MASTER_STATE[ENTRY_ID].controllable = false;
                        }
                        if MotionModule::is_end(boss_boma)
                            && MotionModule::motion_kind(boss_boma) == hash40("teleport_end")
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == true
                            {
                                MotionModule::change_motion(
                                    boss_boma,
                                    Hash40::new("wait"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE,
                                    true,
                                );
                            } else {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MotionModule::change_motion(
                                    boss_boma,
                                    Hash40::new("wait"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                        }
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                        {
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_CANCEL
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MotionModule::set_rate(boss_boma, 2.0);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 2.0,
                                    );
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if MotionModule::motion_kind(boss_boma) == smash::hash40("wait") {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_GOOPAA
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_ENERGY_SHOT_RUSH_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_WAIT_TIME,
                                        true,
                                    );
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_THROW_END_1
                            {
                                MotionModule::set_rate(boss_boma, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 1.0,
                                );
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_SATELLITE_GUN_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_MISS_END
                            {
                                MotionModule::set_rate(boss_boma, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 1.0,
                                );
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DRILL_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_KENZAN_START
                                || StatusModule::status_kind(boss_boma)
                                    == *ITEM_MASTERHAND_STATUS_KIND_KENZAN_PRE_MOVE
                                || StatusModule::status_kind(boss_boma)
                                    == *ITEM_MASTERHAND_STATUS_KIND_KENZAN
                            {
                                if let Some(floor_y) = boss_floor_y(module_accessor, boss_boma) {
                                    let target_y = floor_y + MASTER_KENZAN_GROUND_CLEARANCE;
                                    PostureModule::set_pos(
                                        boss_boma,
                                        &Vector3f {
                                            x: PostureModule::pos_x(boss_boma),
                                            y: target_y,
                                            z: PostureModule::pos_z(boss_boma),
                                        },
                                    );
                                    PostureModule::set_pos(
                                        module_accessor,
                                        &Vector3f {
                                            x: PostureModule::pos_x(boss_boma),
                                            y: target_y,
                                            z: PostureModule::pos_z(boss_boma),
                                        },
                                    );
                                    if MotionModule::frame(boss_boma) <= 1.0 {
                                        println!(
                                            "[PB][MasterHand][Kenzan] active status={} frame={:.2} y={:.2} target_y={:.2}",
                                            StatusModule::status_kind(boss_boma),
                                            MotionModule::frame(boss_boma),
                                            PostureModule::pos_y(boss_boma),
                                            target_y,
                                        );
                                    }
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_KENZAN_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_KENZAN_SPAWNED[ENTRY_ID] = false;
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                != *ITEM_MASTERHAND_STATUS_KIND_KENZAN_START
                                && StatusModule::status_kind(boss_boma)
                                    != *ITEM_MASTERHAND_STATUS_KIND_KENZAN
                                && StatusModule::status_kind(boss_boma)
                                    != *ITEM_MASTERHAND_STATUS_KIND_KENZAN_END
                                && StatusModule::status_kind(boss_boma)
                                    != *ITEM_MASTERHAND_STATUS_KIND_KENZAN_PRE_MOVE
                            {
                                MASTER_KENZAN_SPAWNED[ENTRY_ID] = false;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_YUBI_BEAM
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_HIKOUKI_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_END
                            {
                                if MASTER_IRON_BALL_SMOOTH_CANCEL[ENTRY_ID] {
                                    let tail_start_frame = (MotionModule::end_frame(boss_boma)
                                        - MASTER_IRON_BALL_END_TAIL_FRAMES)
                                        .max(0.0);
                                    if MotionModule::frame(boss_boma) < tail_start_frame {
                                        MotionModule::set_frame(boss_boma, tail_start_frame, false);
                                    }
                                    println!(
                                        "[PB][MasterHand][IronBall] smooth end tail_start={:.2} current={:.2}",
                                        tail_start_frame,
                                        MotionModule::frame(boss_boma),
                                    );
                                    MASTER_IRON_BALL_SMOOTH_CANCEL[ENTRY_ID] = false;
                                }
                                MotionModule::set_rate(boss_boma, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 1.0,
                                );
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_PAINT_BALL_END
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_WAIT {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DOWN_START
                            {
                                MASTER_STATE[ENTRY_ID].controllable = false;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_DOWN_END
                            {
                                MASTER_STATE[ENTRY_ID].controllable = false;
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_COMPOUND_ATTACK_WAIT
                            {
                                MASTER_STATE[ENTRY_ID].controllable = !(FINDER
                                    && (ENTRY_ID == FINDER_MASTER_ENTRY
                                        || ENTRY_ID == FINDER_CRAZY_ENTRY));
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WAIT_TIME
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_PH_RANDOM_TIME_WAIT
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_RND_WAIT
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WAIT_TO_POINT
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_HIPPATAKU
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_WAIT_FEINT
                            {
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                        }

                        if MASTER_STATE[ENTRY_ID].controllable
                            && StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_TURN
                        {
                            MotionModule::set_rate(boss_boma, 1.4);
                        }
                        if MASTER_STATE[ENTRY_ID].controllable
                            && StatusModule::status_kind(boss_boma)
                                != *ITEM_MASTERHAND_STATUS_KIND_TURN
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOMING
                        {
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOLD,
                                    true,
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_DRILL_ATTACK
                        {
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) {
                                MotionModule::set_rate(boss_boma, 4.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 4.0,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) == false
                            {
                                MotionModule::set_rate(boss_boma, 2.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 2.0,
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_DRILL_START
                        {
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) {
                                MotionModule::set_rate(boss_boma, 3.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 3.0,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) == false
                            {
                                MotionModule::set_rate(boss_boma, 2.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 2.0,
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_START
                        {
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_END_START,
                                    true,
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_HOMING
                        {
                            WorkModule::set_float(
                                boss_boma,
                                0.0,
                                *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_X,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                0.0,
                                *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_Y,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                0.0,
                                *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_Z,
                            );
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_END_START,
                                    true,
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING
                        {
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == false
                            {
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_SPECIAL,
                                ) == false
                                {
                                    MULTIPLE_BULLETS[ENTRY_ID] = 0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU,
                                        true,
                                    );
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_SPECIAL,
                                ) == true
                                {
                                    MULTIPLE_BULLETS[ENTRY_ID] = 2;
                                }
                            } else {
                                MULTIPLE_BULLETS[ENTRY_ID] = 2;
                            }
                        }

                        if !MASTER_STATE[ENTRY_ID].dead
                            && !StopModule::is_stop(boss_boma)
                            && take_master_bullet_followup(
                                &mut MULTIPLE_BULLETS[ENTRY_ID],
                                StatusModule::status_kind(boss_boma),
                            )
                        {
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU,
                                true,
                            );
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU
                        {
                            if MULTIPLE_BULLETS[ENTRY_ID] != 0 {
                                MotionModule::set_rate(boss_boma, 5.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 5.0,
                                );
                            }
                            if MULTIPLE_BULLETS[ENTRY_ID] == 0 {
                                MotionModule::set_rate(boss_boma, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 1.0,
                                );
                            }
                        }

                        if MASTER_STATE[ENTRY_ID].controllable {
                            MULTIPLE_BULLETS[ENTRY_ID] = 0;
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_START
                        {
                            //Boss Control Stick Movement
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_HOMING
                        {
                            //Boss Control Stick Movement
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if MotionModule::motion_kind(boss_boma) == smash::hash40("teleport_start")
                            && MotionModule::is_end(boss_boma)
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                            MotionModule::change_motion(
                                boss_boma,
                                Hash40::new("teleport_end"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_HOMING
                        {
                            MotionModule::set_rate(boss_boma, 1.25);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.25,
                            );
                            //Boss Control Stick Movement
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_SPECIAL,
                            ) {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_CANCEL,
                                    true,
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_CENTER_MOVE
                        {
                            MotionModule::set_rate(boss_boma, 4.4);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 4.4,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_START
                            || MotionModule::motion_kind(boss_boma) == hash40("chakram_start")
                            || MotionModule::motion_kind(boss_boma)
                                == hash40("chakram_start_reverse")
                        {
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                        }
                        if MotionModule::frame(boss_boma)
                            >= MotionModule::end_frame(boss_boma) - 2.0
                            && MotionModule::motion_kind(boss_boma) == hash40("chakram_start")
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            MotionModule::change_motion(
                                boss_boma,
                                Hash40::new("chakram_end"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                        if MotionModule::frame(boss_boma)
                            >= MotionModule::end_frame(boss_boma) - 2.0
                            && MotionModule::motion_kind(boss_boma)
                                == hash40("chakram_start_reverse")
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            MotionModule::change_motion(
                                boss_boma,
                                Hash40::new("chakram_end"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                        if MotionModule::frame(boss_boma)
                            >= MotionModule::end_frame(boss_boma) - 20.0
                            && StatusModule::status_kind(boss_boma)
                                == *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_START
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT,
                                true,
                            );
                            MotionModule::change_motion(
                                boss_boma,
                                Hash40::new("chakram_start_reverse"),
                                MotionModule::end_frame(boss_boma) - 19.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                        if MotionModule::frame(boss_boma)
                            == MotionModule::end_frame(boss_boma) - 18.0
                            && MotionModule::motion_kind(boss_boma)
                                == hash40("chakram_start_reverse")
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            ItemModule::remove_item(module_accessor, 0);
                            let positions = master_chakram_positions(Vector3f {
                                x: PostureModule::pos_x(boss_boma),
                                y: PostureModule::pos_y(boss_boma),
                                z: PostureModule::pos_z(boss_boma),
                            });
                            let lr = PostureModule::lr(boss_boma);
                            spawn_master_chakram(
                                module_accessor,
                                &positions[0],
                                lr,
                                *ITEM_MASTERHANDCHAKRAM_ACTION_SHOOT3,
                            );
                            spawn_master_chakram(
                                module_accessor,
                                &positions[1],
                                lr,
                                *ITEM_MASTERHANDCHAKRAM_ACTION_SHOOT2,
                            );
                            SoundModule::play_se(
                                boss_boma,
                                Hash40::new("se_boss_masterhand_chakram_fly"),
                                true,
                                false,
                                false,
                                false,
                                smash::app::enSEType(0),
                            );
                        }
                        if MotionModule::frame(boss_boma)
                            >= MotionModule::end_frame(boss_boma) - 2.0
                            && MotionModule::motion_kind(boss_boma) == hash40("chakram_end")
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            SoundModule::stop_se(
                                boss_boma,
                                smash::phx::Hash40::new("se_boss_masterhand_chakram_fly"),
                                0,
                            );
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_WAIT_FEINT,
                                    true,
                                );
                            } else {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_WAIT_FEINT,
                                    true,
                                );
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MotionModule::change_motion(
                                    boss_boma,
                                    Hash40::new("wait"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                                MASTER_STATE[ENTRY_ID].controllable = true;
                            }
                        }
                        if MotionModule::motion_kind(boss_boma) == hash40("chakram_end")
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            MASTER_STATE[ENTRY_ID].controllable = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_PRE_MOVE
                            && !MASTER_STATE[ENTRY_ID].dead
                        {
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_START,
                                true,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_CAPTURE
                        {
                            MotionModule::set_rate(boss_boma, 4.75);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 4.75,
                            );
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_MASTERHAND_STATUS_KIND_NIGIRU
                        {
                            MotionModule::set_rate(boss_boma, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_MASTERHAND_STATUS_KIND_TURN
                        {
                            //Boss Control Stick Movement
                            // X Controllable
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_x(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_x(module_accessor) == 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_x(module_accessor) < 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_x(module_accessor) > 0.0
                            {
                                CONTROLLER_X_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            // Y Controllable
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                < ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID]
                                > ControlModule::get_stick_y(module_accessor) * CONTROL_SPEED_MUL
                                && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                && ControlModule::get_stick_y(module_accessor) == 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                            }
                            if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                }
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                && ControlModule::get_stick_y(module_accessor) < 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }
                            if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                && ControlModule::get_stick_y(module_accessor) > 0.0
                            {
                                CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                    (ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL)
                                        * CONTROL_SPEED_MUL_2;
                            }

                            let pos = Vector3f {
                                x: CONTROLLER_X_MASTER[ENTRY_ID] * 0.75,
                                y: CONTROLLER_Y_MASTER[ENTRY_ID] * 0.75,
                                z: 0.0,
                            };
                            PostureModule::add_pos(boss_boma, &pos);
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == false
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MotionModule::set_rate(boss_boma, 1.0);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 1.0,
                                    );
                                    MASTER_STATE[ENTRY_ID].controllable = true;
                                }
                            }
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == true
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 10.0
                                {
                                    MotionModule::set_rate(boss_boma, 1.0);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 1.0,
                                    );
                                }
                            }
                        }
                        if MotionModule::frame(boss_boma) <= 0.0
                            && MotionModule::motion_kind(boss_boma) == hash40("teleport_end")
                        {
                            //Boss Control Stick Movement
                            if ControlModule::get_stick_x(module_accessor) <= 0.5 {
                                let pos = Vector3f {
                                    x: -100.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                            if ControlModule::get_stick_x(module_accessor) >= -0.5 {
                                let pos = Vector3f {
                                    x: 100.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                            if ControlModule::get_stick_y(module_accessor) <= 0.5 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: -50.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                            if ControlModule::get_stick_y(module_accessor) >= -0.5 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: 50.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                    }
                    if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                        && StatusModule::status_kind(boss_boma)
                            != *ITEM_MASTERHAND_STATUS_KIND_GOOPAA
                        && StatusModule::status_kind(boss_boma) != *ITEM_MASTERHAND_STATUS_KIND_TURN
                        && StatusModule::status_kind(boss_boma)
                            != *ITEM_MASTERHAND_STATUS_KIND_WFINGER_BEAM_START
                    {
                        if MASTER_STATE[ENTRY_ID].controllable == true {
                            if MASTER_STATE[ENTRY_ID].dead == false {
                                //Boss Control Stick Movement
                                // X Controllable
                                if CONTROLLER_X_MASTER[ENTRY_ID]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_MASTER[ENTRY_ID] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_MASTER[ENTRY_ID]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_MASTER[ENTRY_ID] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                    && CONTROLLER_X_MASTER[ENTRY_ID] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                        && CONTROLLER_X_MASTER[ENTRY_ID] < 0.06
                                    {
                                        CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_MASTER[ENTRY_ID] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_MASTER[ENTRY_ID] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_MASTER[ENTRY_ID]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_MASTER[ENTRY_ID]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                    && CONTROLLER_Y_MASTER[ENTRY_ID] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                        && CONTROLLER_Y_MASTER[ENTRY_ID] < 0.06
                                    {
                                        CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_MASTER[ENTRY_ID] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_MASTER[ENTRY_ID] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_MASTER[ENTRY_ID] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                let pos = Vector3f {
                                    x: CONTROLLER_X_MASTER[ENTRY_ID] * 0.75,
                                    y: CONTROLLER_Y_MASTER[ENTRY_ID] * 0.75,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);

                                // Boss Moves
                                if PostureModule::lr(boss_boma) == 1.0 {
                                    // right
                                    if ControlModule::get_stick_x(module_accessor) < -0.95 {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_TURN,
                                            true,
                                        );
                                    }
                                }
                                if PostureModule::lr(boss_boma) == -1.0 {
                                    // left
                                    if ControlModule::get_stick_x(module_accessor) > 0.95 {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_TURN,
                                            true,
                                        );
                                    }
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_JUMP,
                                ) {
                                    if CRAZY_EXISTS[ENTRY_ID_2] == true
                                        && CRAZY_USABLE[ENTRY_ID_2]
                                        && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                    {
                                        if lua_bind::PostureModule::lr(boss_boma) == -1.0 && CRAZY_FACING_RIGHT[ENTRY_ID_2] // Master Hand Facing left but Crazy Hand facing right, next line is opposite
                                        || lua_bind::PostureModule::lr(boss_boma) == 1.0 && !CRAZY_FACING_RIGHT[ENTRY_ID_2]
                                        {
                                            MASTER_STATE[ENTRY_ID].controllable = false;
                                            BARK[ENTRY_ID] = false;
                                            PUNCH[ENTRY_ID] = false;
                                            SHOCK[ENTRY_ID] = true;
                                            LASER[ENTRY_ID] = false;
                                            SCRATCH_BLOW[ENTRY_ID] = false;
                                            CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                            CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                            let z = PostureModule::pos_z(boss_boma);
                                            let module_pos = Vector3f {
                                                x: 50.0,
                                                y: 25.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(boss_boma, &module_pos);
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_MASTERHAND_STATUS_KIND_ELECTROSHOCK_START,
                                                true,
                                            );
                                        }
                                    }
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_SPECIAL,
                                ) {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START,
                                        true,
                                    );
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_GUARD,
                                ) && MotionModule::motion_kind(boss_boma)
                                    != smash::hash40("teleport_start")
                                    && MotionModule::motion_kind(boss_boma)
                                        != smash::hash40("teleport_end")
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_MASTERHAND_STATUS_KIND_TURN
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    MotionModule::set_rate(boss_boma, 1.0);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 1.0,
                                    );
                                    MotionModule::change_motion(
                                        boss_boma,
                                        Hash40::new("teleport_start"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_ATTACK,
                                ) {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    if boss_floor_dist(module_accessor, boss_boma) <= 50.0
                                        && boss_floor_dist(module_accessor, boss_boma) > 0.0
                                    {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_NIGIRU_CAPTURE,
                                            true,
                                        );
                                    } else {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_PAINT_BALL_START,
                                            true,
                                        );
                                    }
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW
                                    != 0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_YUBI_BEAM,
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI
                                    != 0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    if boss_floor_dist(module_accessor, boss_boma) <= 50.0
                                        && boss_floor_dist(module_accessor, boss_boma) > 0.0
                                    {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_SATELLITE_GUN_START,
                                            true,
                                        );
                                    } else {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_HIKOUKI_START,
                                            true,
                                        );
                                    }
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S
                                    != 0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_START,
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                    != 0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    if boss_floor_dist(module_accessor, boss_boma) <= 55.0
                                        && boss_floor_dist(module_accessor, boss_boma) > 0.0
                                    {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_START,
                                            true,
                                        );
                                    } else {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_ENERGY_SHOT_START_UP,
                                            true,
                                        );
                                    }
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                    != 0
                                {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_DRILL_START,
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                    != 0
                                {
                                    Y_POS[ENTRY_ID] = PostureModule::pos_y(boss_boma);
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_HIPPATAKU_HOLD,
                                        true,
                                    );
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_APPEAL_HI,
                                ) {
                                    if boss_floor_dist(module_accessor, boss_boma) <= 40.0
                                        && boss_floor_dist(module_accessor, boss_boma) > 0.0
                                        && CRAZY_EXISTS[ENTRY_ID_2]
                                        && CRAZY_USABLE[ENTRY_ID_2]
                                        && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                    {
                                        if lua_bind::PostureModule::lr(boss_boma) == -1.0 && CRAZY_FACING_RIGHT[ENTRY_ID_2] // Master Hand Facing left but Crazy Hand facing right, next line is opposite
                                        || lua_bind::PostureModule::lr(boss_boma) == 1.0 && !CRAZY_FACING_RIGHT[ENTRY_ID_2]
                                        {
                                            MASTER_STATE[ENTRY_ID].controllable = false;
                                            BARK[ENTRY_ID] = true;
                                            PUNCH[ENTRY_ID] = false;
                                            SHOCK[ENTRY_ID] = false;
                                            LASER[ENTRY_ID] = false;
                                            SCRATCH_BLOW[ENTRY_ID] = false;
                                            CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                            CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_MASTERHAND_STATUS_KIND_BARK,
                                                true,
                                            );
                                        }
                                    }
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_APPEAL_LW,
                                ) {
                                    if boss_floor_dist(module_accessor, boss_boma) <= 50.0
                                        && boss_floor_dist(module_accessor, boss_boma) > 0.0
                                        && CRAZY_EXISTS[ENTRY_ID_2]
                                        && CRAZY_USABLE[ENTRY_ID_2]
                                        && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                    {
                                        if lua_bind::PostureModule::lr(boss_boma) == -1.0 && CRAZY_FACING_RIGHT[ENTRY_ID_2] // Master Hand Facing left but Crazy Hand facing right, next line is opposite
                                        || lua_bind::PostureModule::lr(boss_boma) == 1.0 && !CRAZY_FACING_RIGHT[ENTRY_ID_2]
                                        {
                                            MASTER_STATE[ENTRY_ID].controllable = false;
                                            BARK[ENTRY_ID] = false;
                                            PUNCH[ENTRY_ID] = false;
                                            SHOCK[ENTRY_ID] = false;
                                            LASER[ENTRY_ID] = false;
                                            SCRATCH_BLOW[ENTRY_ID] = true;
                                            CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                            CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_MASTERHAND_STATUS_KIND_SCRATCH_BLOW_START,
                                                true,
                                            );
                                        }
                                    } else {
                                        MASTER_STATE[ENTRY_ID].controllable = false;
                                        CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                        CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_START,
                                            true,
                                        );
                                    }
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_APPEAL_S_L,
                                ) {
                                    let floor_dist = boss_floor_dist(module_accessor, boss_boma);
                                    if floor_dist <= 50.0 && floor_dist > 0.0 {
                                        if let Some(floor_y) =
                                            boss_floor_y(module_accessor, boss_boma)
                                        {
                                            let target_y = floor_y + MASTER_KENZAN_GROUND_CLEARANCE;
                                            println!(
                                                "[PB][MasterHand][Kenzan] trigger floor_dist={:.2} floor_y={:.2} current_y={:.2} target_y={:.2}",
                                                floor_dist,
                                                floor_y,
                                                PostureModule::pos_y(boss_boma),
                                                target_y,
                                            );
                                            let grounded_pos = Vector3f {
                                                x: PostureModule::pos_x(boss_boma),
                                                y: target_y,
                                                z: PostureModule::pos_z(boss_boma),
                                            };
                                            PostureModule::set_pos(boss_boma, &grounded_pos);
                                            PostureModule::set_pos(module_accessor, &grounded_pos);
                                        }
                                        MASTER_STATE[ENTRY_ID].controllable = false;
                                        CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                        CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                        MASTER_KENZAN_SPAWNED[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_MASTERHAND_STATUS_KIND_KENZAN_START,
                                            true,
                                        );
                                    }
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_APPEAL_S_R,
                                ) {
                                    MASTER_STATE[ENTRY_ID].controllable = false;
                                    CONTROLLER_X_MASTER[ENTRY_ID] = 0.0;
                                    CONTROLLER_Y_MASTER[ENTRY_ID] = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_START,
                                        true,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

extern "C" fn once_per_fighter_frame_2(fighter: &mut L2CFighterCommon) {
    unsafe {
        let lua_state = fighter.lua_state_agent;
        let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
        if crate::should_quarantine_boss_frame(module_accessor) {
            return;
        }
        let fighter_kind = smash::app::utility::get_kind(module_accessor);
        if fighter_kind == *FIGHTER_KIND_MARIO {
            let selected_via_slot =
                selection::is_selected_css_boss(module_accessor, *ITEM_KIND_CRAZYHAND);
            if !selected_via_slot {
                return;
            }
            ENTRY_ID_2 = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
            if hand_entrance_owns_entry(ENTRY_ID_2, true) {
                hide_hand_host_entry_articles(module_accessor);
                return;
            }
            refresh_hand_partner(module_accessor, ENTRY_ID_2, true);
            let fighter_manager = boss_helpers::fighter_manager();

            if selected_via_slot {
                boss_helpers::clear_hidden_host_effects(module_accessor);
                let stage_id = smash::app::stage::get_stage_id();
                if boss_helpers::is_boss_preview_stage(stage_id) {
                    let lua_state = fighter.lua_state_agent;
                    let module_accessor =
                        smash::app::sv_system::battle_object_module_accessor(lua_state);
                    if ModelModule::scale(module_accessor) != 0.0001
                        || !ItemModule::is_have_item(module_accessor, 0)
                        || boss_helpers::needs_wol_preview_item(module_accessor, *ITEM_KIND_CRAZYHAND)
                    {
                        ItemModule::remove_all(module_accessor);
                        ModelModule::set_scale(module_accessor, 0.0001);
                        let Some(boss_boma_2) = acquire_crazy_hand_item(module_accessor, ENTRY_ID_2) else {
                            return;
                        };
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::apply_classic_staffroll_item(
                                boss_boma_2,
                                "crazy_hand",
                            );
                        } else {
                            ModelModule::set_scale(boss_boma_2, 0.08);
                            MotionModule::change_motion(
                                boss_boma_2,
                                Hash40::new("wait"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                    }
                    if ModelModule::scale(module_accessor) == 0.0001 {
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::maintain_classic_staffroll_look(
                                module_accessor,
                                "crazy_hand",
                            );
                        } else {
                            MotionModule::change_motion(
                                module_accessor,
                                Hash40::new("none"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                            ModelModule::set_joint_rotate(
                                module_accessor,
                                Hash40::new("root"),
                                &mut Vector3f {
                                    x: -270.0,
                                    y: 180.0,
                                    z: -90.0,
                                },
                                smash::app::MotionNodeRotateCompose {
                                    _address: *MOTION_NODE_ROTATE_COMPOSE_BEFORE as u8,
                                },
                                ModelModule::rotation_order(module_accessor),
                            );
                        }
                    }
                } else if !boss_helpers::is_boss_passthrough_stage(stage_id) {
                    if restore_crazy_hand_after_item_wipe(module_accessor, fighter_manager).is_none() {
                        return;
                    }
                    if sv_information::is_ready_go() == false {
                        let entry = boss_helpers::entry_id(module_accessor);
                        let needs_entry_init = !hand_entrance_owns_entry(entry, true)
                            && boss_helpers::needs_hidden_host_entry_init(
                                module_accessor,
                                &raw const BOSS_ID_2,
                                entry,
                            );
                        if needs_entry_init {
                            CRAZY_STATE[ENTRY_ID_2].dead = false;
                            CRAZY_STATE[ENTRY_ID_2].controllable = true;
                            // See the Master Hand path above: resetting the
                            // shared runtime per frame cancels a valid pair
                            // entrance and causes request/reset thrashing.
                            reset_crazy_runtime_for_spawn();
                        }
                        let lua_state = fighter.lua_state_agent;
                        let module_accessor =
                            smash::app::sv_system::battle_object_module_accessor(lua_state);
                        let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                        ENTRY_ID_2 = WorkModule::get_int(
                            module_accessor,
                            *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID,
                        ) as usize;
                        let needs_entry_init = !hand_entrance_owns_entry(ENTRY_ID_2, true)
                            && boss_helpers::needs_hidden_host_entry_init(
                                module_accessor,
                                &raw const BOSS_ID_2,
                                ENTRY_ID_2,
                            );
                        if needs_entry_init {
                            CRAZY_STATE[ENTRY_ID_2].exists_public = true;
                            MASTER_STATE[ENTRY_ID].result_spawned = false;
                            CRAZY_STATE[ENTRY_ID_2].result_spawned = false;
                            CRAZY_EXISTS[ENTRY_ID_2] = true;
                            let Some(boss_boma_2) = acquire_crazy_hand_item(module_accessor, ENTRY_ID_2) else {
                                return;
                            };
                            initialize_crazy_hand_boss(boss_boma_2, get_boss_intensity);
                            ModelModule::set_scale(module_accessor, 0.0001);
                            let host_pos = Vector3f {
                                x: PostureModule::pos_x(module_accessor),
                                y: PostureModule::pos_y(module_accessor),
                                z: PostureModule::pos_z(module_accessor),
                            };
                            PostureModule::set_pos(boss_boma_2, &host_pos);
                            StatusModule::change_status_request_from_script(
                                boss_boma_2,
                                *ITEM_STATUS_KIND_FOR_BOSS_START,
                                true,
                            );
                        }
                    }

                    if !smash::app::smashball::is_training_mode()
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                        && StatusModule::status_kind(module_accessor) != *FIGHTER_STATUS_KIND_DEAD
                        && !CRAZY_STATE[ENTRY_ID_2].stop
                        && !CONFIG.options.boss_respawn.unwrap_or(false)
                    {
                        StatusModule::change_status_request_from_script(
                            module_accessor,
                            *FIGHTER_STATUS_KIND_DEAD,
                            true,
                        );
                    }
                    if !smash::app::smashball::is_training_mode()
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                        && StatusModule::status_kind(module_accessor)
                            != *FIGHTER_STATUS_KIND_STANDBY
                        && StatusModule::status_kind(module_accessor) != *FIGHTER_STATUS_KIND_DEAD
                        && CRAZY_STATE[ENTRY_ID_2].stop
                        && !CONFIG.options.boss_respawn.unwrap_or(false)
                    {
                        StatusModule::change_status_request_from_script(
                            module_accessor,
                            *FIGHTER_STATUS_KIND_STANDBY,
                            true,
                        );
                        let x = 0.0;
                        let y = 0.0;
                        let z = 0.0;
                        let module_pos = Vector3f { x: x, y: y, z: z };
                        PostureModule::set_pos(module_accessor, &module_pos);
                    }

                    // Respawn in case of Squad Strike or Specific Circumstances

                    if sv_information::is_ready_go()
                        && !ItemModule::is_have_item(module_accessor, 0)
                        && ModelModule::scale(module_accessor) == 0.0001
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                    {
                        if smash::app::smashball::is_training_mode()
                            || CONFIG.options.boss_respawn.unwrap_or(false)
                        {
                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_FALL,
                                true,
                            );
                            CRAZY_STATE[ENTRY_ID_2].dead = false;
                            CRAZY_STATE[ENTRY_ID_2].controllable = true;
                            reset_crazy_runtime_for_spawn();
                            CRAZY_EXISTS[ENTRY_ID_2] = true;
                            CRAZY_TEAM[ENTRY_ID_2] = TeamModule::team_no(module_accessor);
                            let lua_state = fighter.lua_state_agent;
                            let module_accessor =
                                smash::app::sv_system::battle_object_module_accessor(lua_state);
                            let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                            ENTRY_ID_2 = WorkModule::get_int(
                                module_accessor,
                                *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID,
                            ) as usize;
                            CRAZY_STATE[ENTRY_ID_2].exists_public = true;
                            MASTER_STATE[ENTRY_ID].result_spawned = false;
                            CRAZY_STATE[ENTRY_ID_2].result_spawned = false;
                            let Some(boss_boma_2) = acquire_crazy_hand_item(module_accessor, ENTRY_ID_2) else {
                                return;
                            };
                            initialize_crazy_hand_boss(boss_boma_2, get_boss_intensity);
                            ModelModule::set_scale(module_accessor, 0.0001);
                            StatusModule::change_status_request_from_script(
                                boss_boma_2,
                                *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE,
                                true,
                            );

                            let x = PostureModule::pos_x(module_accessor);
                            let y = PostureModule::pos_y(boss_boma_2);
                            let z = PostureModule::pos_z(module_accessor);
                            let module_pos = Vector3f { x: x, y: y, z: z };
                            PostureModule::set_pos(boss_boma_2, &module_pos);

                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                == false
                            {
                                CRAZY_STATE[ENTRY_ID_2].controllable = true;
                            }
                        }
                    }

                    // Flags and new damage stuff

                    if sv_information::is_ready_go() == true
                        && !CRAZY_STATE[ENTRY_ID_2].dead
                        && BOSS_ID_2[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                        );
                        boss_helpers::ensure_boss_item_visible(boss_boma);
                        let x = PostureModule::pos_x(boss_boma);
                        let y = PostureModule::pos_y(boss_boma);
                        let z = PostureModule::pos_z(boss_boma);
                        CRAZY_X_POS[ENTRY_ID_2] = x;
                        CRAZY_Y_POS[ENTRY_ID_2] = y;
                        CRAZY_Z_POS[ENTRY_ID_2] = z;
                        if WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP) != 999.0 {
                            let sub_hp = 999.0
                                - WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP);
                            DamageModule::add_damage(module_accessor, sub_hp, 0);
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
                        }
                        if configure_boss_owner_mode(boss_boma, ENTRY_ID_2) == Some(true) {
                            WorkModule::off_flag(
                                boss_boma,
                                *ITEM_INSTANCE_WORK_FLAG_AI_SOON_TO_BE_ATTACK,
                            );
                            WorkModule::off_flag(
                                boss_boma,
                                *ITEM_INSTANCE_WORK_FLAG_BOSS_KEYOFF_BGM,
                            );
                            WorkModule::off_flag(
                                boss_boma,
                                *ITEM_INSTANCE_WORK_FLAG_AI_IS_IN_EFFECT,
                            );
                        }
                        if lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                            // right
                            CRAZY_FACING_RIGHT[ENTRY_ID_2] = true;
                        }
                        if lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                            // left
                            CRAZY_FACING_RIGHT[ENTRY_ID_2] = false;
                        }
                        JostleModule::set_status(module_accessor, false);
                    }

                    // STUBS AI

                    if sv_information::is_ready_go()
                        && !CRAZY_STATE[ENTRY_ID_2].dead
                        && BOSS_ID_2[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                            == false
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                            );
                            if CRAZY_STATE[ENTRY_ID_2].controllable {
                                MotionModule::set_rate(boss_boma, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma, 1.0,
                                );
                                if StatusModule::status_kind(boss_boma)
                                    != *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_START
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_FALL
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_LOOP
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_END
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_START
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_LOOP
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW
                                {
                                    MotionModule::change_motion(
                                        boss_boma,
                                        smash::phx::Hash40::new("wait"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                        true,
                                    );
                                }
                                if StatusModule::status_kind(boss_boma)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_START
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_FALL
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_LOOP
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_DOWN_END
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_START
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_LOOP
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW
                                {
                                    MotionModule::change_motion(
                                        boss_boma,
                                        smash::phx::Hash40::new("wait"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    // Team Attack Trigger
                    if sv_information::is_ready_go() == true
                        && !CRAZY_STATE[ENTRY_ID_2].dead
                        && !(FINDER
                            && (ENTRY_ID_2 == FINDER_MASTER_ENTRY
                                || ENTRY_ID_2 == FINDER_CRAZY_ENTRY))
                        && !HAND_TEAM_AUTHORITY_ACTIVE
                        && BOSS_ID_2[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma_2 = sv_battle_object::module_accessor(
                            BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                        );
                        if MotionModule::motion_kind(boss_boma_2) == hash40("wait")
                            && boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                == true
                        {
                            if CRAZY_STATE[ENTRY_ID_2].controllable == false
                                && smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                    == smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                || CRAZY_STATE[ENTRY_ID_2].controllable
                                    && smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                                        == smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                            {
                                if boss_floor_dist(module_accessor, boss_boma_2) <= 50.0
                                    && boss_floor_dist(module_accessor, boss_boma_2) > 0.0
                                    && MASTER_EXISTS[ENTRY_ID]
                                    && MASTER_USABLE[ENTRY_ID]
                                    && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                {
                                    if lua_bind::PostureModule::lr(boss_boma_2) == 1.0 && MASTER_FACING_LEFT[ENTRY_ID] // Crazy Hand Facing right but Master Hand facing left, next line is opposite
                                    || lua_bind::PostureModule::lr(boss_boma_2) == -1.0 && !MASTER_FACING_LEFT[ENTRY_ID]
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        BARK[ENTRY_ID_2] = false;
                                        PUNCH[ENTRY_ID_2] = false;
                                        SHOCK[ENTRY_ID_2] = false;
                                        LASER[ENTRY_ID_2] = true;
                                        SCRATCH_BLOW[ENTRY_ID_2] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_WFINGER_BEAM_START,
                                            true,
                                        );
                                    }
                                }
                            } else if CRAZY_STATE[ENTRY_ID_2].controllable == false
                                && smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                    == smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                || CRAZY_STATE[ENTRY_ID_2].controllable
                                    && smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                                        == smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                            {
                                if MASTER_EXISTS[ENTRY_ID]
                                    && MASTER_USABLE[ENTRY_ID]
                                    && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                    && StatusModule::status_kind(boss_boma_2)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                {
                                    if lua_bind::PostureModule::lr(boss_boma_2) == 1.0 && MASTER_FACING_LEFT[ENTRY_ID] // Crazy Hand Facing right but Master Hand facing left, next line is opposite
                                    || lua_bind::PostureModule::lr(boss_boma_2) == -1.0 && !MASTER_FACING_LEFT[ENTRY_ID]
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        BARK[ENTRY_ID_2] = false;
                                        PUNCH[ENTRY_ID_2] = true;
                                        SHOCK[ENTRY_ID_2] = false;
                                        LASER[ENTRY_ID_2] = false;
                                        SCRATCH_BLOW[ENTRY_ID_2] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                            true,
                                        );
                                        MotionModule::change_motion(
                                            boss_boma_2,
                                            Hash40::new("taggoopaa"),
                                            0.0,
                                            1.0,
                                            false,
                                            0.0,
                                            false,
                                            false,
                                        );
                                    }
                                }
                            } else if CRAZY_STATE[ENTRY_ID_2].controllable == false
                                && smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                    == smash::app::sv_math::rand(hash40("fighter"), 500) as f32
                                || CRAZY_STATE[ENTRY_ID_2].controllable
                                    && smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                                        == smash::app::sv_math::rand(hash40("fighter"), 900) as f32
                            {
                                let floor_dist = boss_floor_dist(module_accessor, boss_boma_2);
                                if floor_dist > 0.0
                                    && floor_dist <= 50.0
                                    && MASTER_EXISTS[ENTRY_ID]
                                    && MASTER_USABLE[ENTRY_ID]
                                    && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                    && StatusModule::status_kind(boss_boma_2)
                                        != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                {
                                    if lua_bind::PostureModule::lr(boss_boma_2) == 1.0
                                        && MASTER_FACING_LEFT[ENTRY_ID]
                                        || lua_bind::PostureModule::lr(boss_boma_2) == -1.0
                                            && !MASTER_FACING_LEFT[ENTRY_ID]
                                    {
                                        let finder_started =
                                            start_finder_pair(fighter.lua_state_agent, boss_boma_2);
                                        if finder_started {
                                            let master_boma = current_master_boma();
                                            crate::boss_log!(
                                                "[PB][Finder] cpu_trigger started=true floor={:.1} crazy_status={} crazy_motion=0x{:x} master_status={} master_motion=0x{:x}",
                                                floor_dist,
                                                StatusModule::status_kind(boss_boma_2),
                                                MotionModule::motion_kind(boss_boma_2),
                                                if master_boma.is_null() { -1 } else { StatusModule::status_kind(master_boma) },
                                                if master_boma.is_null() { 0 } else { MotionModule::motion_kind(master_boma) }
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if sv_information::is_ready_go() == true {
                        if CRAZY_STATE[ENTRY_ID_2].dead == true
                            && BOSS_ID_2[boss_helpers::entry_id(module_accessor)] != 0
                        {
                            let boss_boma_2 = sv_battle_object::module_accessor(
                                BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                            );
                            if CRAZY_STATE[ENTRY_ID_2].stop == false
                                && CONFIG.options.boss_respawn.unwrap_or(false)
                                && StatusModule::status_kind(module_accessor)
                                    != *FIGHTER_STATUS_KIND_STANDBY
                            {
                                StatusModule::change_status_request_from_script(
                                    module_accessor,
                                    *FIGHTER_STATUS_KIND_STANDBY,
                                    true,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2) != *ITEM_STATUS_KIND_DEAD
                                || StatusModule::status_kind(boss_boma_2) == *ITEM_STATUS_KIND_DEAD
                                    && MotionModule::frame(boss_boma_2) > 250.0
                            {
                                HitModule::set_whole(
                                    module_accessor,
                                    smash::app::HitStatus(*HIT_STATUS_OFF),
                                    0,
                                );
                                HitModule::set_whole(
                                    boss_boma_2,
                                    smash::app::HitStatus(*HIT_STATUS_OFF),
                                    0,
                                );
                                ItemModule::remove_all(module_accessor);
                                if CRAZY_STATE[ENTRY_ID_2].stop == false
                                    && CONFIG.options.boss_respawn.unwrap_or(false)
                                {
                                    StatusModule::change_status_request_from_script(
                                        module_accessor,
                                        *FIGHTER_STATUS_KIND_DEAD,
                                        true,
                                    );
                                    CRAZY_STATE[ENTRY_ID_2].stop = true;
                                }
                                if CRAZY_STATE[ENTRY_ID_2].stop == false
                                    && !CONFIG.options.boss_respawn.unwrap_or(false)
                                {
                                    boss_helpers::request_hidden_host_stock_drain(
                                        module_accessor,
                                        fighter_manager,
                                        ENTRY_ID_2,
                                        &raw mut CRAZY_STATE[ENTRY_ID_2].stop,
                                    );
                                }
                            }
                        }
                    }

                    if CRAZY_STATE[ENTRY_ID_2].dead == true {
                        if sv_information::is_ready_go() == true
                            && BOSS_ID_2[boss_helpers::entry_id(module_accessor)] != 0
                        {
                            let boss_boma_2 = sv_battle_object::module_accessor(
                                BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                            );
                            if StatusModule::status_kind(boss_boma_2) == *ITEM_STATUS_KIND_DEAD {
                                if StatusModule::status_kind(boss_boma_2)
                                    != *ITEM_STATUS_KIND_STANDBY
                                {
                                    CRAZY_EXISTS[ENTRY_ID_2] = false;
                                    if lua_bind::PostureModule::lr(boss_boma_2) == -1.0 {
                                        // left
                                        let vec3 = Vector3f {
                                            x: 0.0,
                                            y: 180.0,
                                            z: 0.0,
                                        };
                                        PostureModule::set_rot(boss_boma_2, &vec3, 0);
                                    }
                                    if lua_bind::PostureModule::lr(boss_boma_2) == 1.0 {
                                        // right
                                        let vec3 = Vector3f {
                                            x: 0.0,
                                            y: 0.0,
                                            z: 0.0,
                                        };
                                        PostureModule::set_rot(boss_boma_2, &vec3, 0);
                                    }
                                    if MotionModule::frame(boss_boma_2) == 0.0 {
                                        smash_script::macros::CAM_ZOOM_IN_arg5(
                                            fighter, 0.0, 0.0, 5.0, 0.0, 0.0,
                                        );
                                        smash_script::macros::EFFECT_OFF_KIND(
                                            fighter,
                                            Hash40::new("sys_dead"),
                                            true,
                                            false,
                                        );
                                        smash_script::macros::EFFECT(
                                            fighter,
                                            Hash40::new("sys_bg_criticalhit"),
                                            Hash40::new("top"),
                                            0,
                                            7,
                                            0,
                                            0,
                                            0,
                                            0,
                                            1,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            false,
                                        );
                                        smash_script::macros::EFFECT(
                                            fighter,
                                            Hash40::new("sys_bg_boss_finishhit"),
                                            Hash40::new("top"),
                                            0,
                                            7,
                                            0,
                                            0,
                                            0,
                                            0,
                                            1,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            0,
                                            false,
                                        );
                                    }
                                    if MotionModule::frame(boss_boma_2) == 0.5 {
                                        SlowModule::set_whole(module_accessor, 100, 0);
                                    }
                                    if MotionModule::frame(boss_boma_2) == 1.0 {
                                        SlowModule::clear_whole(module_accessor);
                                        SlowModule::set_whole(module_accessor, 10, 0);
                                    }
                                    if MotionModule::frame(boss_boma_2) >= 1.1 {
                                        CameraModule::reset_all(module_accessor);
                                    }
                                    if MotionModule::frame(boss_boma_2) >= 5.0 {
                                        CameraModule::reset_all(module_accessor);
                                        smash_script::macros::CAM_ZOOM_OUT(fighter);
                                        smash_script::macros::EFFECT_OFF_KIND(
                                            fighter,
                                            Hash40::new("sys_bg_criticalhit"),
                                            true,
                                            false,
                                        );
                                        smash_script::macros::EFFECT_OFF_KIND(
                                            fighter,
                                            Hash40::new("sys_bg_boss_finishhit"),
                                            true,
                                            false,
                                        );
                                        SlowModule::clear_whole(module_accessor);
                                    }
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2)
                                    {
                                        MASTER_STATE[ENTRY_ID].exists_public = false;
                                        hide_defeated_hand(boss_boma_2);
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_STATUS_KIND_STANDBY,
                                            true,
                                        );
                                    }
                                }
                            } else if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_STATUS_KIND_STANDBY
                            {
                                hide_defeated_hand(boss_boma_2);
                            }
                        }
                    }

                    if sv_information::is_ready_go() == false {
                        if StatusModule::status_kind(module_accessor) == *FIGHTER_STATUS_KIND_ENTRY
                        {
                            FighterManager::set_cursor_whole(fighter_manager, false);
                            hide_hand_host_entry_articles(module_accessor);
                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_WAIT,
                                true,
                            );
                        }
                    }

                    if ModelModule::scale(module_accessor) == 0.0001
                        && !CRAZY_STATE[ENTRY_ID_2].dead
                        && BOSS_ID_2[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma_2 = sv_battle_object::module_accessor(
                            BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                        );
                        if StatusModule::status_kind(boss_boma_2) == *ITEM_STATUS_KIND_ENTRY
                            && !MASTER_EXISTS[ENTRY_ID]
                        {
                            MotionModule::set_rate(boss_boma_2, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                2.0,
                            );
                        }
                        if StatusModule::status_kind(boss_boma_2) == *ITEM_STATUS_KIND_ENTRY
                            && MASTER_EXISTS[ENTRY_ID]
                        {
                            CRAZY_STATE[ENTRY_ID_2].controllable = true;
                            MotionModule::set_rate(boss_boma_2, 2.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                2.0,
                            );
                            CRAZY_TEAM[ENTRY_ID_2] = TeamModule::team_no(module_accessor);
                            if MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2] {
                                StatusModule::change_status_request_from_script(
                                    boss_boma_2,
                                    *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    smash::phx::Hash40::new("entry2"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                            }
                        }
                        if MotionModule::motion_kind(boss_boma_2) == smash::hash40("entry2") {
                            MotionModule::set_rate(boss_boma_2, 1.5);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                1.5,
                            );
                        }
                    }

                    //DAMAGE MODULES

                    if BOSS_ID_2[boss_helpers::entry_id(module_accessor)] == 0 {
                        return;
                    }
                    let boss_boma_2 = sv_battle_object::module_accessor(
                        BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                    );
                    HitModule::set_whole(
                        module_accessor,
                        smash::app::HitStatus(*HIT_STATUS_OFF),
                        0,
                    );
                    HitModule::set_whole(boss_boma_2, smash::app::HitStatus(*HIT_STATUS_NORMAL), 0);

                    let mut has_active_attack = false;
                    for i in 0..10 {
                        if AttackModule::is_attack(boss_boma_2, i, false) {
                            has_active_attack = true;
                            AttackModule::set_target_category(
                                boss_boma_2,
                                i,
                                *COLLISION_CATEGORY_MASK_ALL as u32,
                            );
                        }
                    }
                    if has_active_attack
                        && StatusModule::status_kind(boss_boma_2)
                            == *ITEM_CRAZYHAND_STATUS_KIND_KUMO
                        && crazy_kumo_should_clear_attack(
                            MotionModule::frame(boss_boma_2),
                            MotionModule::end_frame(boss_boma_2),
                        )
                    {
                        AttackModule::clear_all(boss_boma_2);
                    }

                    if sv_information::is_ready_go() == true {
                        if FighterUtil::is_hp_mode(module_accessor) == false {
                            let hp = CONFIG.options.crazy_hand_hp();
                            if DamageModule::damage(module_accessor, 0) >= hp {
                                // HEALTH
                                if CRAZY_STATE[ENTRY_ID_2].dead == false {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                    CRAZY_STATE[ENTRY_ID_2].dead = true;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_STATUS_KIND_DEAD,
                                        true,
                                    );
                                    if FINDER
                                        && (ENTRY_ID_2 == FINDER_MASTER_ENTRY
                                            || ENTRY_ID_2 == FINDER_CRAZY_ENTRY)
                                    {
                                        clear_finder_runtime_with_reason("crazy_death");
                                    }
                                }
                            }
                        }
                    }

                    // SET FIGHTER LOOP

                    if sv_information::is_ready_go() == true {
                        if StatusModule::status_kind(module_accessor)
                            != *FIGHTER_STATUS_KIND_STANDBY
                        {
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_LANDING,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_SPECIAL,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ITEM,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_SPECIAL,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_JUMP_AERIAL,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_TREAD_JUMP,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ITEM_THROW,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ATTACK,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_WALL_JUMP,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ESCAPE,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_CATCH,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_JUMP,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_GUARD,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ATTACK,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ESCAPE,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_CLIFF,
                            );
                            WorkModule::enable_transition_term_forbid_group(
                                module_accessor,
                                *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_LASSO,
                            );
                            FighterManager::set_cursor_whole(fighter_manager, false);
                            fighter.set_situation(SITUATION_KIND_AIR.into());
                            GroundModule::set_correct(
                                module_accessor,
                                smash::app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR),
                            );
                            MotionModule::change_motion(
                                module_accessor,
                                Hash40::new("fall"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                    }

                    if CRAZY_STATE[ENTRY_ID_2].dead == false {
                        // SET POS AND STOPS OUT OF BOUNDS
                        if !(FINDER
                            && (ENTRY_ID_2 == FINDER_MASTER_ENTRY
                                || ENTRY_ID_2 == FINDER_CRAZY_ENTRY))
                            && ModelModule::scale(module_accessor) == 0.0001
                            && BOSS_ID_2[boss_helpers::entry_id(module_accessor)] != 0
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID_2[boss_helpers::entry_id(module_accessor)],
                            );
                            if FighterUtil::is_hp_mode(module_accessor) == true {
                                if StatusModule::status_kind(module_accessor)
                                    == *FIGHTER_STATUS_KIND_DEAD
                                    || StatusModule::status_kind(module_accessor) == 79
                                {
                                    if CRAZY_STATE[ENTRY_ID_2].dead == false {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CRAZY_STATE[ENTRY_ID_2].dead = true;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_STATUS_KIND_DEAD,
                                            true,
                                        );
                                    }
                                }
                            }
                            let x = PostureModule::pos_x(boss_boma);
                            let y = PostureModule::pos_y(boss_boma);
                            let z = PostureModule::pos_z(boss_boma);
                            let boss_pos = Vector3f {
                                x: x,
                                y: y + 20.0,
                                z: z,
                            };
                            if !CRAZY_STATE[ENTRY_ID_2].controllable
                                || boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                    == true
                            {
                                if PostureModule::pos_y(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0) + 160.0
                                {
                                    let boss_y_pos_2 = Vector3f {
                                        x: x,
                                        y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                {
                                    let boss_x_pos_1 = Vector3f {
                                        x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0) + 100.0
                                {
                                    let boss_x_pos_2 = Vector3f {
                                        x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    }
                                } else if PostureModule::pos_y(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                {
                                    let boss_y_pos_1 = Vector3f {
                                        x: x,
                                        y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: x,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    }
                                } else {
                                    PostureModule::set_pos(module_accessor, &boss_pos);
                                }
                            } else {
                                if PostureModule::pos_y(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0) + 160.0
                                {
                                    let boss_y_pos_2 = Vector3f {
                                        x: x,
                                        y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                    PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                {
                                    let boss_x_pos_1 = Vector3f {
                                        x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                    PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    }
                                } else if PostureModule::pos_x(boss_boma)
                                    <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0) + 100.0
                                {
                                    let boss_x_pos_2 = Vector3f {
                                        x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0,
                                        y: y,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                    PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    if PostureModule::pos_y(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                    {
                                        let boss_y_pos_1 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_1);
                                    }
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: y,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    }
                                } else if PostureModule::pos_y(boss_boma)
                                    >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                {
                                    let boss_y_pos_1 = Vector3f {
                                        x: x,
                                        y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                        z: z,
                                    };
                                    PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                    PostureModule::set_pos(boss_boma, &boss_y_pos_1);
                                    if PostureModule::pos_y(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                            + 160.0
                                    {
                                        let boss_y_pos_2 = Vector3f {
                                            x: x,
                                            y: (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                    {
                                        let boss_x_pos_1 = Vector3f {
                                            x: dead_range(fighter.lua_state_agent).x.abs() - 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_1);
                                    }
                                    if PostureModule::pos_x(boss_boma)
                                        <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                            + 100.0
                                    {
                                        let boss_x_pos_2 = Vector3f {
                                            x: (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0,
                                            y: dead_range(fighter.lua_state_agent).y.abs() - 100.0,
                                            z: z,
                                        };
                                        PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                        PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                    }
                                } else {
                                    PostureModule::set_pos(module_accessor, &boss_pos);
                                }
                            }
                            let crazy_floor_clearance = if StatusModule::status_kind(boss_boma)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NOTAUTSU
                            {
                                CRAZY_NOTAUTSU_GROUND_CLEARANCE
                            } else if StatusModule::status_kind(boss_boma)
                                == *ITEM_CRAZYHAND_STATUS_KIND_KUMO
                            {
                                CRAZY_KUMO_GROUND_CLEARANCE
                            } else {
                                CRAZY_FLOAT_FLOOR_CLEARANCE
                            };
                            if crazy_should_clamp_floor(boss_boma) {
                                boss_helpers::clamp_flying_boss_floor(
                                    module_accessor,
                                    boss_boma,
                                    crazy_floor_clearance,
                                );
                            }
                            let range = dead_range(fighter.lua_state_agent);
                            boss_helpers::sync_flying_boss_hidden_host(
                                module_accessor,
                                boss_boma,
                                range.x,
                                range.y,
                                range.z,
                                range.w,
                                100.0,
                            );
                        }
                    }

                    sync_hand_team_authority_from_flags(boss_boma_2, ENTRY_ID_2);
                    let hand_team_active_2 = hand_team_authority_active_for_boma(boss_boma_2);
                    if StatusModule::status_kind(boss_boma_2)
                        == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE
                        || StatusModule::status_kind(boss_boma_2)
                            == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_FEINT
                        || StatusModule::status_kind(boss_boma_2)
                            == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TIME
                        || StatusModule::status_kind(boss_boma_2) == *ITEM_STATUS_KIND_WAIT
                        || StatusModule::status_kind(boss_boma_2)
                            == *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT
                        || CRAZY_STATE[ENTRY_ID_2].controllable
                    {
                        CRAZY_USABLE[ENTRY_ID_2] = true;
                    } else {
                        CRAZY_USABLE[ENTRY_ID_2] = false;
                    }
                    if !(FINDER
                        && (ENTRY_ID_2 == FINDER_MASTER_ENTRY || ENTRY_ID_2 == FINDER_CRAZY_ENTRY))
                        && !hand_team_active_2
                        && boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2) == true
                        && StatusModule::status_kind(boss_boma_2)
                            == *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT
                    {
                        StatusModule::change_status_request_from_script(
                            boss_boma_2,
                            *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE,
                            true,
                        );
                    }
                    if ENTRY_ID_2 == FINDER_CRAZY_ENTRY {
                        update_finder_runtime(fighter.lua_state_agent);
                    }
                    log_hand_team_status();

                    if !(FINDER
                        && (ENTRY_ID_2 == FINDER_MASTER_ENTRY || ENTRY_ID_2 == FINDER_CRAZY_ENTRY))
                    {
                        if BARK[ENTRY_ID_2]
                            && !CRAZY_STATE[ENTRY_ID_2].dead
                            && MASTER_EXISTS[ENTRY_ID]
                            && MotionModule::motion_kind(boss_boma_2) != smash::hash40("bark")
                            && CRAZY_USABLE[ENTRY_ID_2]
                        {
                            MotionModule::set_rate(boss_boma_2, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                1.0,
                            );
                            CRAZY_STATE[ENTRY_ID_2].controllable = false;
                            StatusModule::change_status_request_from_script(
                                boss_boma_2,
                                *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                true,
                            );
                            MotionModule::change_motion(
                                boss_boma_2,
                                Hash40::new("bark"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }

                        if MotionModule::motion_kind(boss_boma_2) == hash40("bark") {
                            if !sync_hand_team_bark_partner(boss_boma_2) {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == 1.0 {
                                // right
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID] + 30.0,
                                    y: MASTER_Y_POS[ENTRY_ID],
                                    z: MASTER_Z_POS[ENTRY_ID],
                                };
                                PostureModule::set_pos(boss_boma_2, &master_pos);
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == -1.0 {
                                // left
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID] - 30.0,
                                    y: MASTER_Y_POS[ENTRY_ID],
                                    z: MASTER_Z_POS[ENTRY_ID],
                                };
                                PostureModule::set_pos(boss_boma_2, &master_pos);
                            }
                        }

                        if SCRATCH_BLOW[ENTRY_ID_2]
                            && !CRAZY_STATE[ENTRY_ID_2].dead
                            && MASTER_EXISTS[ENTRY_ID]
                            && MotionModule::motion_kind(boss_boma_2) != smash::hash40("bark")
                            && CRAZY_USABLE[ENTRY_ID_2]
                        {
                            CRAZY_STATE[ENTRY_ID_2].controllable = false;
                            MotionModule::set_rate(boss_boma_2, 1.2);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                1.2,
                            );
                            StatusModule::change_status_request_from_script(
                                boss_boma_2,
                                *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_START,
                                true,
                            );
                        }

                        if MotionModule::motion_kind(boss_boma_2)
                            == smash::hash40("electroshock_start")
                            || MotionModule::motion_kind(boss_boma_2)
                                == smash::hash40("electroshock")
                            || MotionModule::motion_kind(boss_boma_2)
                                == smash::hash40("electroshock_end")
                        {
                            MotionModule::set_rate(boss_boma_2, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                1.0,
                            );
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == 1.0 {
                                // right
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID] + 100.0,
                                    y: MASTER_Y_POS[ENTRY_ID],
                                    z: MASTER_Z_POS[ENTRY_ID],
                                };
                                PostureModule::set_pos(boss_boma_2, &master_pos);
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == -1.0 {
                                // left
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID] - 100.0,
                                    y: MASTER_Y_POS[ENTRY_ID],
                                    z: MASTER_Z_POS[ENTRY_ID],
                                };
                                PostureModule::set_pos(boss_boma_2, &master_pos);
                            }
                        }

                        if StatusModule::status_kind(boss_boma_2)
                            == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_START
                        {
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == 1.0 {
                                // right
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID] - 200.0,
                                    y: MASTER_Y_POS[ENTRY_ID],
                                    z: MASTER_Z_POS[ENTRY_ID],
                                };
                                PostureModule::set_pos(boss_boma_2, &master_pos);
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == -1.0 {
                                // left
                                let master_pos = Vector3f {
                                    x: MASTER_X_POS[ENTRY_ID] + 200.0,
                                    y: MASTER_Y_POS[ENTRY_ID],
                                    z: MASTER_Z_POS[ENTRY_ID],
                                };
                                PostureModule::set_pos(boss_boma_2, &master_pos);
                            }
                        }

                        if MotionModule::is_end(boss_boma_2)
                            && MotionModule::motion_kind(boss_boma_2) == hash40("teleport_end")
                            && !CRAZY_STATE[ENTRY_ID_2].dead
                        {
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                == true
                            {
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    Hash40::new("wait"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                                StatusModule::change_status_request_from_script(
                                    boss_boma_2,
                                    *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE,
                                    true,
                                );
                            } else {
                                StatusModule::change_status_request_from_script(
                                    boss_boma_2,
                                    *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    Hash40::new("wait"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                                CRAZY_STATE[ENTRY_ID_2].controllable = true;
                            }
                        }

                        let crazy_bark_motion =
                            MotionModule::motion_kind(boss_boma_2) == hash40("bark");
                        let paired_bark_active = crazy_bark_motion
                            && HAND_TEAM_ACTION == HAND_TEAM_ACTION_BARK
                            && hand_team_authority_active_for_boma(boss_boma_2);
                        if crazy_bark_motion
                            && !CRAZY_STATE[ENTRY_ID_2].dead
                            && bark_partner_should_finish(
                                paired_bark_active,
                                BARK[ENTRY_ID_2],
                                MotionModule::frame(boss_boma_2),
                                MotionModule::end_frame(boss_boma_2),
                            )
                        {
                            MotionModule::set_rate(boss_boma_2, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                1.0,
                            );
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                == true
                            {
                                BARK[ENTRY_ID_2] = false;
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    Hash40::new("wait"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                                StatusModule::change_status_request_from_script(
                                    boss_boma_2,
                                    *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE,
                                    true,
                                );
                            } else {
                                BARK[ENTRY_ID_2] = false;
                                CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                StatusModule::change_status_request_from_script(
                                    boss_boma_2,
                                    *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    Hash40::new("wait"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                            }
                        }

                        if sv_information::is_ready_go() == true {
                            if SHOCK[ENTRY_ID_2]
                                && !CRAZY_STATE[ENTRY_ID_2].dead
                                && MASTER_EXISTS[ENTRY_ID]
                                && MotionModule::motion_kind(boss_boma_2)
                                    != smash::hash40("electroshock_start")
                                && MotionModule::motion_kind(boss_boma_2)
                                    != smash::hash40("electroshock")
                                && MotionModule::motion_kind(boss_boma_2)
                                    != smash::hash40("electroshock_end")
                                && CRAZY_USABLE[ENTRY_ID_2]
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                                CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                let z = PostureModule::pos_z(boss_boma_2);
                                let module_pos = Vector3f {
                                    x: 50.0,
                                    y: 25.0,
                                    z: z,
                                };
                                PostureModule::set_pos(boss_boma_2, &module_pos);
                                StatusModule::change_status_request_from_script(
                                    boss_boma_2,
                                    *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                    true,
                                );
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    Hash40::new("electroshock_start"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                            }

                            if MotionModule::is_end(boss_boma_2)
                                && MotionModule::motion_kind(boss_boma_2)
                                    == hash40("electroshock_start")
                            {
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    Hash40::new("electroshock"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                            }

                            if MotionModule::is_end(boss_boma_2)
                                && MotionModule::motion_kind(boss_boma_2) == hash40("electroshock")
                            {
                                MotionModule::change_motion(
                                    boss_boma_2,
                                    Hash40::new("electroshock_end"),
                                    0.0,
                                    1.0,
                                    false,
                                    0.0,
                                    false,
                                    false,
                                );
                            }

                            if MotionModule::is_end(boss_boma_2)
                                && MotionModule::motion_kind(boss_boma_2)
                                    == hash40("electroshock_end")
                                && !CRAZY_STATE[ENTRY_ID_2].dead
                            {
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                    == false
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    SHOCK[ENTRY_ID_2] = false;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                        true,
                                    );
                                    MotionModule::change_motion(
                                        boss_boma_2,
                                        Hash40::new("wait"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                } else {
                                    SHOCK[ENTRY_ID_2] = false;
                                    MotionModule::change_motion(
                                        boss_boma_2,
                                        Hash40::new("wait"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE,
                                        true,
                                    );
                                }
                            }
                        }

                        // FIXES SPAWN

                        if CRAZY_STATE[ENTRY_ID_2].dead == false {
                            if sv_information::is_ready_go() == true {
                                if CRAZY_STATE[ENTRY_ID_2].jump_start == false {
                                    CRAZY_STATE[ENTRY_ID_2].jump_start = true;
                                    if boss_helpers::is_operation_cpu_entry(
                                        fighter_manager,
                                        ENTRY_ID_2,
                                    ) == true
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE,
                                            true,
                                        );
                                    } else {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TIME,
                                            true,
                                        );
                                    }
                                }
                            }
                        }

                        if sv_information::is_ready_go() == true && !CRAZY_STATE[ENTRY_ID_2].dead {
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DOWN_LOOP
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                                let stunned = !CONFIG.options.full_stun_duration.unwrap_or(false);
                                if stunned {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_CRAZYHAND_STATUS_KIND_DOWN_END,
                                        true,
                                    );
                                }
                                CRAZY_STATE[ENTRY_ID_2].controllable = false;
                            }
                            if CRAZY_STATE[ENTRY_ID_2].controllable
                                && StatusModule::status_kind(boss_boma_2)
                                    != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_YUBI_BEAM
                            {
                                //Boss Control Stick Movement
                                MotionModule::set_rate(boss_boma_2, 2.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    2.0,
                                );
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2] * 0.75,
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2] * 0.75,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DRILL_START
                            {
                                MotionModule::set_rate(boss_boma_2, 2.2);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    2.2,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DRILL_END
                            {
                                MotionModule::set_rate(boss_boma_2, 2.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    2.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_LOOP
                            {
                                MotionModule::set_rate(boss_boma_2, 1.2);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.2,
                                );
                            }
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                == false
                            {
                                if StatusModule::status_kind(boss_boma_2)
                                    != *ITEM_CRAZYHAND_STATUS_KIND_FIRE_CHARIOT_START
                                {
                                    reset_crazy_fire_chariot_latches(ENTRY_ID_2);
                                } else {
                                    if MotionModule::frame(boss_boma_2) >= 40.0
                                        && !CRAZY_FIRE_CHARIOT_PINKY_LATCH[ENTRY_ID_2]
                                    {
                                        WorkModule::set_flag(
                                            boss_boma_2,
                                            true,
                                            *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FIRE_CHARIOT_PINKY,
                                        );
                                        CRAZY_FIRE_CHARIOT_PINKY_LATCH[ENTRY_ID_2] = true;
                                    }
                                    if MotionModule::frame(boss_boma_2) >= 55.0
                                        && !CRAZY_FIRE_CHARIOT_THUMB_LATCH[ENTRY_ID_2]
                                    {
                                        WorkModule::set_flag(
                                            boss_boma_2,
                                            true,
                                            *ITEM_CRAZYHAND_INSTANCE_WORK_FLAG_FIRE_CHARIOT_THUMB,
                                        );
                                        CRAZY_FIRE_CHARIOT_THUMB_LATCH[ENTRY_ID_2] = true;
                                    }
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2) == 117 {
                                if MotionModule::frame(boss_boma_2)
                                    == MotionModule::end_frame(boss_boma_2) - 2.0
                                {
                                    PostureModule::set_pos(
                                        boss_boma_2,
                                        &Vector3f {
                                            x: 0.0,
                                            y: 20.0,
                                            z: 0.0,
                                        },
                                    );
                                    lua_bind::PostureModule::set_lr(boss_boma_2, 1.0);
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_CRAZYHAND_STATUS_KIND_FIRE_CHARIOT_START,
                                        true,
                                    );
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_FIRE_CHARIOT_LOOP
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW
                            {
                                MotionModule::set_rate(boss_boma_2, 1.2);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.2,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_START
                            {
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2] * 2.0,
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2] * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }

                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_LOOP
                            {
                                WorkModule::set_float(
                                    boss_boma_2,
                                    0.0,
                                    *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_X,
                                );
                                WorkModule::set_float(
                                    boss_boma_2,
                                    0.0,
                                    *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_Y,
                                );
                                WorkModule::set_float(
                                    boss_boma_2,
                                    0.0,
                                    *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_Z,
                                );
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2] * 2.0,
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2] * 2.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_WFINGER_BEAM_START
                            {
                                //Boss Control Stick Movement
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_LOOK_START
                            {
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2],
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2],
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_LOOK_LOOP
                            {
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2],
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2],
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_LOOK_END
                            {
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2],
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2],
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_BOMB_ATTACK_START
                            {
                                MotionModule::set_rate(boss_boma_2, 1.2);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.2,
                                );
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2],
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2],
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_BOMB_ATTACK
                            {
                                MotionModule::set_rate(boss_boma_2, 1.2);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.2,
                                );
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2] * 0.5,
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2] * 0.5,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DOWN_START
                                || StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DOWN_LOOP
                                || StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DOWN_FALL
                                || StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DOWN_LANDING
                            {
                                CRAZY_STATE[ENTRY_ID_2].controllable = false;
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DIG_START
                            {
                                MotionModule::set_rate(boss_boma_2, 1.175);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.175,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DIG_LOOP
                            {
                                MotionModule::set_rate(boss_boma_2, 1.7);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.7,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DIG_END
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_MISS_END
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_FIRE_CHARIOT_START
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_THROW_END_2
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_THROW_END_3
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_CAPTURE
                            {
                                MotionModule::set_rate(boss_boma_2, 4.75);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    4.75,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_HIKOUKI_START
                            {
                                MotionModule::set_rate(boss_boma_2, 1.4);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.4,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_HIPPATAKU_HOLD
                            {
                                MotionModule::set_rate(boss_boma_2, 1.2);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.2,
                                );
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                    == false
                                {
                                    PostureModule::set_pos(
                                        boss_boma_2,
                                        &Vector3f {
                                            x: PostureModule::pos_x(boss_boma_2),
                                            y: Y_POS_2[ENTRY_ID_2],
                                            z: PostureModule::pos_z(boss_boma_2),
                                        },
                                    );
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_HIPPATAKU
                                || StatusModule::status_kind(boss_boma_2) == 84
                                || StatusModule::status_kind(boss_boma_2) == 85
                            {
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                    == false
                                {
                                    PostureModule::set_pos(
                                        boss_boma_2,
                                        &Vector3f {
                                            x: PostureModule::pos_x(boss_boma_2),
                                            y: Y_POS_2[ENTRY_ID_2],
                                            z: PostureModule::pos_z(boss_boma_2),
                                        },
                                    );
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_HIKOUKI
                            {
                                MotionModule::set_rate(boss_boma_2, 1.4);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.4,
                                );
                                //Boss Control Stick Movement
                                if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                    let pos = Vector3f {
                                        x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                        y: 0.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }

                                if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                    let pos = Vector3f {
                                        x: ControlModule::get_stick_x(module_accessor) * 2.0,
                                        y: 0.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }

                                if ControlModule::get_stick_y(module_accessor) <= 0.001 {
                                    let pos = Vector3f {
                                        x: 0.0,
                                        y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }

                                if ControlModule::get_stick_y(module_accessor) >= -0.001 {
                                    let pos = Vector3f {
                                        x: 0.0,
                                        y: ControlModule::get_stick_y(module_accessor) * 2.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_HOMING
                            {
                                MotionModule::set_rate(boss_boma_2, 1.25);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.25,
                                );
                                // Boss Control Movement
                                // X Controllable
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_x(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_x(module_accessor) == 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_x(module_accessor) < 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_x(module_accessor) > 0.0
                                {
                                    CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }

                                // Y Controllable
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    < ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                    > ControlModule::get_stick_y(module_accessor)
                                        * CONTROL_SPEED_MUL
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                    && ControlModule::get_stick_y(module_accessor) == 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                }
                                if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                    }
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                    && ControlModule::get_stick_y(module_accessor) < 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                    && ControlModule::get_stick_y(module_accessor) > 0.0
                                {
                                    CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                        (ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL)
                                            * CONTROL_SPEED_MUL_2;
                                }
                                let pos = Vector3f {
                                    x: CONTROLLER_X_CRAZY[ENTRY_ID_2],
                                    y: CONTROLLER_Y_CRAZY[ENTRY_ID_2],
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma_2, &pos);
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_CENTER_MOVE
                            {
                                MotionModule::set_rate(boss_boma_2, 4.4);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    4.4,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU
                            {
                                MotionModule::set_rate(boss_boma_2, 2.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    2.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_HIKOUKI_END
                            {
                                MotionModule::set_rate(boss_boma_2, 1.4);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.4,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_LOOP
                            {
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_ATTACK,
                                ) {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_END,
                                        true,
                                    );
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DIG_LOOP
                            {
                                StatusModule::change_status_request_from_script(
                                    boss_boma_2,
                                    *ITEM_CRAZYHAND_STATUS_KIND_DIG_END,
                                    true,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_DRILL_ATTACK
                            {
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_ATTACK,
                                ) {
                                    MotionModule::set_rate(boss_boma_2, 4.0);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma_2,
                                        4.0,
                                    );
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_ATTACK,
                                ) == false
                                {
                                    MotionModule::set_rate(boss_boma_2, 2.2);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma_2,
                                        2.2,
                                    );
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_START
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_END
                            {
                                MotionModule::set_rate(boss_boma_2, 1.5);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.5,
                                );
                            }
                            if MotionModule::frame(boss_boma_2)
                                >= MotionModule::end_frame(boss_boma_2)
                            {
                                MotionModule::set_rate(boss_boma_2, 1.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_WFINGER_BEAM_START
                            {
                                if MotionModule::frame(boss_boma_2)
                                    >= MotionModule::end_frame(boss_boma_2) - 10.0
                                {
                                    LASER[ENTRY_ID_2] = false;
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW
                            {
                                if MotionModule::frame(boss_boma_2)
                                    >= MotionModule::end_frame(boss_boma_2) - 10.0
                                {
                                    SCRATCH_BLOW[ENTRY_ID_2] = false;
                                }
                            }
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                                == false
                            {
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DOWN_END
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_WFINGER_BEAM_START
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_CANCEL
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_COMPOUND_ATTACK_WAIT
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = !(FINDER
                                        && (ENTRY_ID_2 == FINDER_MASTER_ENTRY
                                            || ENTRY_ID_2 == FINDER_CRAZY_ENTRY));
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TIME
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                                if MotionModule::motion_kind(boss_boma_2) == smash::hash40("wait") {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_RND_WAIT
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_CHASE
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TO_POINT
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_PH_RANDOM_TIME_WAIT
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_CRAZYHAND_STATUS_KIND_PH_RANDOM_TIME_WAIT,
                                        true,
                                    );
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_YUBI_BEAM
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_WAIT_FEINT
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                                if StatusModule::status_kind(boss_boma_2) == *ITEM_STATUS_KIND_WAIT
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_THROW_END_2
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_THROW_END_3
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_HIKOUKI_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_BOMB_ATTACK_END
                                {
                                    MotionModule::set_rate(boss_boma_2, 1.0);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma_2,
                                        1.0,
                                    );
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DRILL_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DIG_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_MISS_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_FIRE_CHARIOT_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_GRAVITY_BALL_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT
                                    && !hand_team_active_2
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_KUMO
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_NOTAUTSU
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_LOOK_END
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if MotionModule::motion_kind(boss_boma_2)
                                    == smash::hash40("teleport_start")
                                    && MotionModule::is_end(boss_boma_2)
                                {
                                    MotionModule::set_rate(boss_boma_2, 1.0);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma_2,
                                        1.0,
                                    );
                                    MotionModule::change_motion(
                                        boss_boma_2,
                                        Hash40::new("teleport_end"),
                                        0.0,
                                        1.0,
                                        false,
                                        0.0,
                                        false,
                                        false,
                                    );
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                {
                                    // Boss Control Movement
                                    // X Controllable
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                        < ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                        && ControlModule::get_stick_x(module_accessor) > 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                        > ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                        && ControlModule::get_stick_x(module_accessor) < 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_x(module_accessor) == 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_x(module_accessor) == 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                    }
                                    if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                        if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                            && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                        {
                                            CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        }
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && ControlModule::get_stick_x(module_accessor) < 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                        && ControlModule::get_stick_x(module_accessor) > 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }

                                    // Y Controllable
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                        < ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                        && ControlModule::get_stick_y(module_accessor) > 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                        > ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                        && ControlModule::get_stick_y(module_accessor) < 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_y(module_accessor) == 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_y(module_accessor) == 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                    }
                                    if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                        if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                            && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                        {
                                            CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        }
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && ControlModule::get_stick_y(module_accessor) < 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                        && ControlModule::get_stick_y(module_accessor) > 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    let pos = Vector3f {
                                        x: CONTROLLER_X_CRAZY[ENTRY_ID_2],
                                        y: CONTROLLER_Y_CRAZY[ENTRY_ID_2],
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                    if boss_helpers::is_operation_cpu_entry(
                                        fighter_manager,
                                        ENTRY_ID_2,
                                    ) == false
                                    {
                                        if MotionModule::frame(boss_boma_2)
                                            >= MotionModule::end_frame(boss_boma_2) - 10.0
                                        {
                                            MotionModule::set_rate(boss_boma_2, 1.0);
                                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(boss_boma_2, 1.0);
                                            CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                        }
                                    }
                                    if boss_helpers::is_operation_cpu_entry(
                                        fighter_manager,
                                        ENTRY_ID_2,
                                    ) == true
                                    {
                                        if MotionModule::frame(boss_boma_2)
                                            >= MotionModule::end_frame(boss_boma_2) - 10.0
                                        {
                                            MotionModule::set_rate(boss_boma_2, 1.0);
                                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(boss_boma_2, 1.0);
                                        }
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_HIPPATAKU
                                {
                                    if MotionModule::frame(boss_boma_2)
                                        >= MotionModule::end_frame(boss_boma_2) - 10.0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                                if StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_DOWN_START
                                {
                                    CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_KUMO_PRE_MOVE
                            {
                                MotionModule::set_rate(boss_boma_2, 2.0);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    2.0,
                                );
                            }

                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_NOTAUTSU
                            {
                                MotionModule::set_rate(boss_boma_2, 1.2);
                                smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                    boss_boma_2,
                                    1.2,
                                );
                                //Boss Control Stick Movement
                                if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                    let pos = Vector3f {
                                        x: ControlModule::get_stick_x(module_accessor) * 0.75,
                                        y: 0.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }

                                if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                    let pos = Vector3f {
                                        x: ControlModule::get_stick_x(module_accessor) * 0.75,
                                        y: 0.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }
                                if boss_floor_y(module_accessor, boss_boma_2).is_none() {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma_2,
                                        *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TIME,
                                        true,
                                    );
                                    CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma_2)
                                == *ITEM_CRAZYHAND_STATUS_KIND_KUMO
                            {
                                CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                if !CRAZY_KUMO_ACTIVE[ENTRY_ID_2] {
                                    CRAZY_KUMO_ACTIVE[ENTRY_ID_2] = true;
                                    CRAZY_KUMO_ENDING[ENTRY_ID_2] = false;
                                    CRAZY_KUMO_START_Y[ENTRY_ID_2] =
                                        PostureModule::pos_y(boss_boma_2);
                                }
                                if let Some(floor_y) = boss_floor_y(module_accessor, boss_boma_2) {
                                    if !CRAZY_KUMO_ENDING[ENTRY_ID_2] {
                                        let next_y = crazy_kumo_y_for_motion_frame(
                                            CRAZY_KUMO_START_Y[ENTRY_ID_2],
                                            floor_y,
                                            MotionModule::frame(boss_boma_2),
                                        );
                                        PostureModule::set_pos(
                                            boss_boma_2,
                                            &Vector3f {
                                                x: PostureModule::pos_x(boss_boma_2),
                                                y: next_y,
                                                z: PostureModule::pos_z(boss_boma_2),
                                            },
                                        );
                                    }
                                } else {
                                    if !CRAZY_KUMO_ENDING[ENTRY_ID_2] {
                                        let tail_start_frame =
                                            (MotionModule::end_frame(boss_boma_2)
                                                - CRAZY_KUMO_END_TAIL_FRAMES)
                                                .max(MotionModule::frame(boss_boma_2));
                                        MotionModule::set_frame(
                                            boss_boma_2,
                                            tail_start_frame,
                                            false,
                                        );
                                        MotionModule::set_rate(boss_boma_2, 1.0);
                                        smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma_2,
                                        1.0,
                                    );
                                        CRAZY_KUMO_ENDING[ENTRY_ID_2] = true;
                                        println!(
                                        "[PB][CrazyHand][Kumo] graceful offstage end tail_start={:.2}",
                                        tail_start_frame,
                                    );
                                    }
                                    if MotionModule::is_end(boss_boma_2) {
                                        CRAZY_KUMO_ACTIVE[ENTRY_ID_2] = false;
                                        CRAZY_KUMO_ENDING[ENTRY_ID_2] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TIME,
                                            true,
                                        );
                                        CRAZY_STATE[ENTRY_ID_2].controllable = true;
                                    }
                                }
                            } else {
                                CRAZY_KUMO_ACTIVE[ENTRY_ID_2] = false;
                                CRAZY_KUMO_ENDING[ENTRY_ID_2] = false;
                            }
                            if CRAZY_STATE[ENTRY_ID_2].controllable
                                && StatusModule::status_kind(boss_boma_2)
                                    == *ITEM_CRAZYHAND_STATUS_KIND_TURN
                            {
                                MotionModule::set_rate(boss_boma_2, 1.4);
                            }
                            if MotionModule::frame(boss_boma_2) <= 0.0
                                && MotionModule::motion_kind(boss_boma_2) == hash40("teleport_end")
                            {
                                //Boss Control Stick Movement
                                if ControlModule::get_stick_x(module_accessor) <= 0.5 {
                                    let pos = Vector3f {
                                        x: -100.0,
                                        y: 0.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }
                                if ControlModule::get_stick_x(module_accessor) >= -0.5 {
                                    let pos = Vector3f {
                                        x: 100.0,
                                        y: 0.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }
                                if ControlModule::get_stick_y(module_accessor) <= 0.5 {
                                    let pos = Vector3f {
                                        x: 0.0,
                                        y: -50.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }
                                if ControlModule::get_stick_y(module_accessor) >= -0.5 {
                                    let pos = Vector3f {
                                        x: 0.0,
                                        y: 50.0,
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                }
                            }
                        }
                        if MotionModule::motion_kind(boss_boma_2) == smash::hash40("taggoopaa") {
                            MotionModule::set_rate(boss_boma_2, 1.3);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma_2,
                                1.3,
                            );
                            let x = PostureModule::pos_x(boss_boma_2);
                            CRAZY_STATE[ENTRY_ID_2].controllable = false;
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == 1.0 {
                                // right
                                if MotionModule::frame(boss_boma_2) >= 120.0 {
                                    if MotionModule::frame(boss_boma_2) <= 140.0 {
                                        let pos = Vector3f {
                                            x: -0.5,
                                            y: 0.0,
                                            z: 0.0,
                                        };
                                        PostureModule::add_pos(boss_boma_2, &pos);
                                    }
                                }
                                if MotionModule::frame(boss_boma_2) >= 130.0 {
                                    if MotionModule::frame(boss_boma_2) <= 140.0 {
                                        if x < MASTER_X_POS[ENTRY_ID] - 25.0 {
                                            let pos = Vector3f {
                                                x: 14.75,
                                                y: 0.0,
                                                z: 0.0,
                                            };
                                            PostureModule::add_pos(boss_boma_2, &pos);
                                        }
                                    }
                                }
                            }
                            if smash::app::lua_bind::PostureModule::lr(boss_boma_2) == -1.0 {
                                // left
                                if MotionModule::frame(boss_boma_2) >= 120.0 {
                                    if MotionModule::frame(boss_boma_2) <= 140.0 {
                                        let pos = Vector3f {
                                            x: 0.5,
                                            y: 0.0,
                                            z: 0.0,
                                        };
                                        PostureModule::add_pos(boss_boma_2, &pos);
                                    }
                                }
                                if MotionModule::frame(boss_boma_2) >= 130.0 {
                                    if MotionModule::frame(boss_boma_2) <= 140.0 {
                                        if x > MASTER_X_POS[ENTRY_ID] + 25.0 {
                                            let pos = Vector3f {
                                                x: -14.75,
                                                y: 0.0,
                                                z: 0.0,
                                            };
                                            PostureModule::add_pos(boss_boma_2, &pos);
                                        }
                                    }
                                }
                            }
                        }
                        if MotionModule::is_end(boss_boma_2)
                            && MotionModule::motion_kind(boss_boma_2) == hash40("taggoopaa")
                            && !CRAZY_STATE[ENTRY_ID_2].dead
                        {
                            PUNCH[ENTRY_ID_2] = false;
                            StatusModule::change_status_request_from_script(
                                boss_boma_2,
                                *ITEM_CRAZYHAND_STATUS_KIND_WAIT_TELEPORT,
                                true,
                            );
                        }
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID_2)
                            == false
                            && StatusModule::status_kind(boss_boma_2)
                                != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_START
                            && StatusModule::status_kind(boss_boma_2)
                                != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW_LOOP
                            && StatusModule::status_kind(boss_boma_2)
                                != *ITEM_CRAZYHAND_STATUS_KIND_SCRATCH_BLOW
                            && StatusModule::status_kind(boss_boma_2)
                                != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                        {
                            if CRAZY_STATE[ENTRY_ID_2].controllable == true {
                                if CRAZY_STATE[ENTRY_ID_2].dead == false {
                                    // Boss Control Movement
                                    // X Controllable
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                        < ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] >= 0.0
                                        && ControlModule::get_stick_x(module_accessor) > 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2]
                                        > ControlModule::get_stick_x(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] <= 0.0
                                        && ControlModule::get_stick_x(module_accessor) < 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_x(module_accessor) == 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                        && CONTROLLER_X_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_x(module_accessor) == 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                    }
                                    if ControlModule::get_stick_x(module_accessor) == 0.0 {
                                        if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                            && CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.06
                                        {
                                            CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        }
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] > 0.0
                                        && ControlModule::get_stick_x(module_accessor) < 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_X_CRAZY[ENTRY_ID_2] < 0.0
                                        && ControlModule::get_stick_x(module_accessor) > 0.0
                                    {
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_x(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }

                                    // Y Controllable
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                        < ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] >= 0.0
                                        && ControlModule::get_stick_y(module_accessor) > 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2]
                                        > ControlModule::get_stick_y(module_accessor)
                                            * CONTROL_SPEED_MUL
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] <= 0.0
                                        && ControlModule::get_stick_y(module_accessor) < 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_y(module_accessor) == 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] -= CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                        && CONTROLLER_Y_CRAZY[ENTRY_ID_2] != 0.0
                                        && ControlModule::get_stick_y(module_accessor) == 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] += CONTROL_SPEED_MUL_2;
                                    }
                                    if ControlModule::get_stick_y(module_accessor) == 0.0 {
                                        if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                            && CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.06
                                        {
                                            CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        }
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] > 0.0
                                        && ControlModule::get_stick_y(module_accessor) < 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    if CONTROLLER_Y_CRAZY[ENTRY_ID_2] < 0.0
                                        && ControlModule::get_stick_y(module_accessor) > 0.0
                                    {
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] +=
                                            (ControlModule::get_stick_y(module_accessor)
                                                * CONTROL_SPEED_MUL)
                                                * CONTROL_SPEED_MUL_2;
                                    }
                                    let pos = Vector3f {
                                        x: CONTROLLER_X_CRAZY[ENTRY_ID_2],
                                        y: CONTROLLER_Y_CRAZY[ENTRY_ID_2],
                                        z: 0.0,
                                    };
                                    PostureModule::add_pos(boss_boma_2, &pos);
                                    //Boss Moves
                                    if PostureModule::lr(boss_boma_2) == 1.0 {
                                        // right
                                        if ControlModule::get_stick_x(module_accessor) < -0.95 {
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_TURN,
                                                true,
                                            );
                                        }
                                    }
                                    if PostureModule::lr(boss_boma_2) == -1.0 {
                                        // left
                                        if ControlModule::get_stick_x(module_accessor) > 0.95 {
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_TURN,
                                                true,
                                            );
                                        }
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_JUMP,
                                    ) && MASTER_EXISTS[ENTRY_ID]
                                        && MASTER_USABLE[ENTRY_ID]
                                        && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                        && StatusModule::status_kind(boss_boma_2)
                                            != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                    {
                                        if lua_bind::PostureModule::lr(boss_boma_2) == 1.0 && MASTER_FACING_LEFT[ENTRY_ID] // Crazy Hand Facing right but Master Hand facing left, next line is opposite
                                    || lua_bind::PostureModule::lr(boss_boma_2) == -1.0 && !MASTER_FACING_LEFT[ENTRY_ID]
                                        {
                                            let floor_dist =
                                                boss_floor_dist(module_accessor, boss_boma_2);
                                            if floor_dist > 0.0 && floor_dist <= 50.0 {
                                                CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                                BARK[ENTRY_ID_2] = false;
                                                PUNCH[ENTRY_ID_2] = true;
                                                SHOCK[ENTRY_ID_2] = false;
                                                LASER[ENTRY_ID_2] = false;
                                                SCRATCH_BLOW[ENTRY_ID_2] = false;
                                                CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                                CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                                StatusModule::change_status_request_from_script(
                                                    boss_boma_2,
                                                    *ITEM_CRAZYHAND_STATUS_KIND_DEBUG_WAIT,
                                                    true,
                                                );
                                                MotionModule::change_motion(
                                                    boss_boma_2,
                                                    Hash40::new("taggoopaa"),
                                                    0.0,
                                                    1.0,
                                                    false,
                                                    0.0,
                                                    false,
                                                    false,
                                                );
                                            }
                                        }
                                    }
                                    let cat1 = ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    );
                                    let finder_entry = ENTRY_ID_2.min(7);
                                    let finder_chord = cat1 & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_N
                                        != 0
                                        && ControlModule::check_button_on(
                                            fighter.module_accessor,
                                            *CONTROL_PAD_BUTTON_GUARD,
                                        );
                                    let finder_edge =
                                        finder_chord && !FINDER_TRIGGER_LATCH[finder_entry];
                                    FINDER_TRIGGER_LATCH[finder_entry] = finder_chord;
                                    if finder_edge
                                        && !(FINDER
                                            && (ENTRY_ID_2 == FINDER_MASTER_ENTRY
                                                || ENTRY_ID_2 == FINDER_CRAZY_ENTRY))
                                    {
                                        let floor_dist =
                                            boss_floor_dist(module_accessor, boss_boma_2);
                                        let finder_started =
                                            start_finder_pair(fighter.lua_state_agent, boss_boma_2);
                                        let (_, master_boma) = finder_master_entry_boma();
                                        crate::boss_log!(
                                            "[PB][Finder] trigger_edge chord=special_n+guard started={} floor={:.1} master_status={} crazy_status={} master_motion=0x{:x} crazy_motion=0x{:x}",
                                            finder_started,
                                            floor_dist,
                                            if master_boma.is_null() {
                                                -1
                                            } else {
                                                StatusModule::status_kind(master_boma)
                                            },
                                            StatusModule::status_kind(boss_boma_2),
                                            if master_boma.is_null() {
                                                0
                                            } else {
                                                MotionModule::motion_kind(master_boma)
                                            },
                                            MotionModule::motion_kind(boss_boma_2)
                                        );
                                    }
                                    // Finder is deliberately a B+Guard chord. Plain B must
                                    // remain Crazy Hand's native bomb-drop opener; this status
                                    // already has the normal movement/recovery handling below.
                                    if cat1 & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_N != 0
                                        && ControlModule::check_button_trigger(
                                            fighter.module_accessor,
                                            *CONTROL_PAD_BUTTON_SPECIAL,
                                        )
                                        && !finder_chord
                                        && !(FINDER
                                            && (ENTRY_ID_2 == FINDER_MASTER_ENTRY
                                                || ENTRY_ID_2 == FINDER_CRAZY_ENTRY))
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_BOMB_ATTACK_START,
                                            true,
                                        );
                                        crate::boss_log!(
                                            "[PB][CrazyHand] neutral_special action=bomb_drop status={}",
                                            *ITEM_CRAZYHAND_STATUS_KIND_BOMB_ATTACK_START
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_GUARD,
                                    ) && MotionModule::motion_kind(boss_boma_2)
                                        != smash::hash40("teleport_start")
                                        && MotionModule::motion_kind(boss_boma_2)
                                            != smash::hash40("teleport_end")
                                        && StatusModule::status_kind(boss_boma_2)
                                            != *ITEM_CRAZYHAND_STATUS_KIND_TURN
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        MotionModule::set_rate(boss_boma_2, 1.0);
                                        smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(boss_boma_2, 1.0);
                                        MotionModule::change_motion(
                                            boss_boma_2,
                                            Hash40::new("teleport_start"),
                                            0.0,
                                            1.0,
                                            false,
                                            0.0,
                                            false,
                                            false,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_ATTACK,
                                    ) {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        if boss_floor_dist(module_accessor, boss_boma_2) <= 30.0
                                            && boss_floor_dist(module_accessor, boss_boma_2) > 5.0
                                        {
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_DIG_START,
                                                true,
                                            );
                                        } else {
                                            Y_POS_2[ENTRY_ID_2] = PostureModule::pos_y(boss_boma_2);
                                            StatusModule::change_status_request(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_HIPPATAKU_HOLD,
                                                true,
                                            );
                                        }
                                    }
                                    if cat1 & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW != 0 {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_YUBI_BEAM,
                                            true,
                                        );
                                    }
                                    if cat1 & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI != 0 {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        if boss_floor_dist(module_accessor, boss_boma_2) <= 50.0
                                            && boss_floor_dist(module_accessor, boss_boma_2) > 0.0
                                        {
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_FIRE_CHARIOT_READY,
                                                true,
                                            );
                                        } else {
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_LOOK_START,
                                                true,
                                            );
                                        }
                                    }
                                    if cat1 & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S != 0 {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_GROW_FINGER_START,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                        != 0
                                    {
                                        let floor_dist =
                                            boss_floor_dist(module_accessor, boss_boma_2);
                                        if floor_dist > 0.0 && floor_dist <= 50.0 {
                                            CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                            CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                            CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                            CRAZY_KUMO_ACTIVE[ENTRY_ID_2] = false;
                                            CRAZY_KUMO_ENDING[ENTRY_ID_2] = false;
                                            CRAZY_KUMO_START_Y[ENTRY_ID_2] =
                                                PostureModule::pos_y(boss_boma_2);
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_KUMO,
                                                true,
                                            );
                                        } else {
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_NIGIRU_CAPTURE,
                                                true,
                                            );
                                        }
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                        != 0
                                    {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_DRILL_START,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                        != 0
                                    {
                                        Y_POS_2[ENTRY_ID_2] = PostureModule::pos_y(boss_boma_2);
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_HIPPATAKU_HOLD,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_HI,
                                    ) {
                                        if boss_floor_dist(module_accessor, boss_boma_2) <= 50.0
                                            && boss_floor_dist(module_accessor, boss_boma_2) > 0.0
                                            && MASTER_EXISTS[ENTRY_ID]
                                            && MASTER_USABLE[ENTRY_ID]
                                            && MASTER_TEAM[ENTRY_ID] == CRAZY_TEAM[ENTRY_ID_2]
                                        {
                                            if lua_bind::PostureModule::lr(boss_boma_2) == 1.0 && MASTER_FACING_LEFT[ENTRY_ID] // Crazy Hand Facing right but Master Hand facing left, next line is opposite
                                        || lua_bind::PostureModule::lr(boss_boma_2) == -1.0 && !MASTER_FACING_LEFT[ENTRY_ID]
                                            {
                                                CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                                BARK[ENTRY_ID_2] = false;
                                                PUNCH[ENTRY_ID_2] = false;
                                                SHOCK[ENTRY_ID_2] = false;
                                                LASER[ENTRY_ID_2] = true;
                                                SCRATCH_BLOW[ENTRY_ID_2] = false;
                                                CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                                CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                                StatusModule::change_status_request_from_script(
                                                    boss_boma_2,
                                                    *ITEM_CRAZYHAND_STATUS_KIND_WFINGER_BEAM_START,
                                                    true,
                                                );
                                            }
                                        }
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_LW,
                                    ) {
                                        if boss_floor_dist(module_accessor, boss_boma_2) <= 30.0
                                            && boss_floor_dist(module_accessor, boss_boma_2) > 0.0
                                        {
                                            CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                            CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                            CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma_2,
                                                *ITEM_CRAZYHAND_STATUS_KIND_NOTAUTSU,
                                                true,
                                            );
                                        }
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_S_L,
                                    ) {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_GRAVITY_BALL_START,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_S_R,
                                    ) {
                                        CRAZY_STATE[ENTRY_ID_2].controllable = false;
                                        CONTROLLER_X_CRAZY[ENTRY_ID_2] = 0.0;
                                        CONTROLLER_Y_CRAZY[ENTRY_ID_2] = 0.0;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma_2,
                                            *ITEM_CRAZYHAND_STATUS_KIND_HIKOUKI_START,
                                            true,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    maybe_finish_hand_team_authority("native_pair_complete");
                }
            }
        }
    }
}

pub fn install() {
    MASTERCRAZY_NRO_HOOK_ONCE.call_once(|| {
        let _ = skyline::nro::add_hook(nro_hook);
    });
}

pub unsafe fn master_frame(fighter: &mut L2CFighterCommon) {
    if crate::should_quarantine_boss_frame(fighter.module_accessor) {
        return;
    }
    once_per_fighter_frame(fighter);
    if ENTRY_ID == boss_helpers::entry_id(fighter.module_accessor) {
        sync_hand_team_authority_from_flags(current_master_boma(), ENTRY_ID);
    }
}

pub unsafe fn crazy_frame(fighter: &mut L2CFighterCommon) {
    if crate::should_quarantine_boss_frame(fighter.module_accessor) {
        return;
    }
    once_per_fighter_frame_2(fighter);
    if ENTRY_ID_2 == boss_helpers::entry_id(fighter.module_accessor) {
        sync_hand_team_authority_from_flags(current_crazy_boma(), ENTRY_ID_2);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        bark_partner_frame_correction, bark_partner_should_finish, crazy_kumo_should_clear_attack,
        crazy_kumo_y_for_motion_frame, hand_player_control_flag, master_chakram_positions,
        supports_master_item_hooks, take_master_bullet_followup, CRAZY_FLOAT_FLOOR_CLEARANCE,
        CRAZY_KUMO_ASCENT, CRAZY_NOTAUTSU_GROUND_CLEARANCE, HAND_ITEM_BUILD_ID,
    };
    use smash::{lib::lua_const::*, phx::Vector3f};

    fn assert_near(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 0.001, "{actual} != {expected}");
    }

    #[test]
    fn team_partner_must_be_a_distinct_host_on_the_same_team() {
        use super::hand_partner_allowed as allowed;
        assert!(allowed(0, 1, Some(2), Some(2), None));
        assert!(allowed(1, 0, Some(2), Some(2), Some((0, 1))));
        assert!(!allowed(0, 0, Some(2), Some(2), None));
        assert!(!allowed(0, 1, Some(2), Some(3), None));
        assert!(!allowed(0, 1, None, None, None));
        assert!(!allowed(0, 8, Some(2), Some(2), None));
        assert!(!allowed(2, 1, Some(2), Some(2), Some((0, 1))));
        assert!(!allowed(2, 3, Some(2), Some(2), Some((0, 1))));
    }

    #[test]
    fn team_completion_clears_both_commands_without_touching_other_hands() {
        for master in 0..8 {
            for crazy in 0..8 {
                if master == crazy {
                    continue;
                }
                for finishing_entry in [master, crazy] {
                    let mut flags = [true; 8];
                    super::sync_hand_team_signal(&mut flags, master, crazy);
                    assert_eq!(flags, [true; 8]);

                    flags[finishing_entry] = false;
                    super::sync_hand_team_signal(&mut flags, master, crazy);
                    for entry in 0..8 {
                        assert_eq!(flags[entry], entry != master && entry != crazy);
                    }
                    assert!(bark_partner_should_finish(true, flags[crazy], 42.0, 120.0));

                    // Later callbacks must not resurrect the completed shock/bark command.
                    let completed = flags;
                    super::sync_hand_team_signal(&mut flags, master, crazy);
                    assert_eq!(flags, completed);

                    flags[master] = true;
                    flags[crazy] = true;
                    super::sync_hand_team_signal(&mut flags, master, crazy);
                    assert_eq!(flags, [true; 8]);
                }
            }
        }
    }

    #[test]
    fn invalid_hand_pairs_do_not_change_commands() {
        for (master, crazy) in [(8, 0), (0, 8), (usize::MAX, 1), (1, usize::MAX), (2, 2)] {
            let mut flags = [true, false, true, false, true, false, true, false];
            let before = flags;
            super::sync_hand_team_signal(&mut flags, master, crazy);
            assert_eq!(flags, before);
        }
    }

    #[test]
    fn duplicate_hands_do_not_share_attacks_projectiles_or_damage_state() {
        unsafe {
            super::MASTER_STATE[0].dead = true;
            super::MASTER_STATE[1].dead = false;
            super::BARK[0] = true;
            super::BARK[1] = false;
            super::MASTER_KENZAN_SPAWNED[0] = true;
            super::MASTER_KENZAN_SPAWNED[1] = false;
            super::MASTER_IRON_BALL_IDS[0][0] = 123;
            super::CRAZY_KUMO_ACTIVE[0] = true;
            super::CRAZY_KUMO_ACTIVE[1] = false;
            assert!(!super::MASTER_STATE[1].dead);
            assert_eq!(super::shared_hand_action(0), super::HAND_TEAM_ACTION_BARK);
            assert_eq!(super::shared_hand_action(1), 0);
            assert!(!super::MASTER_KENZAN_SPAWNED[1]);
            assert_eq!(super::MASTER_IRON_BALL_IDS[1][0], 0);
            assert!(!super::CRAZY_KUMO_ACTIVE[1]);
            super::MASTER_STATE[0] = crate::boss_runtime::BossCommonRuntime::new();
            super::BARK[0] = false;
            super::MASTER_KENZAN_SPAWNED[0] = false;
            super::MASTER_IRON_BALL_IDS[0][0] = 0;
            super::CRAZY_KUMO_ACTIVE[0] = false;
        }
    }

    #[test]
    fn cpu_hand_ownership_refreshes_without_overriding_pair_control() {
        assert_eq!(hand_player_control_flag(None, false), None);
        for cpu in [None, Some(false), Some(true)] {
            assert_eq!(hand_player_control_flag(cpu, true), None);
        }
        for cpu_slots in [[false, true], [true, false], [true, true], [false, false]] {
            let mut player_flags = [true, true];
            for slot in 0..2 {
                if let Some(player_owned) = hand_player_control_flag(Some(cpu_slots[slot]), false) {
                    player_flags[slot] = player_owned;
                }
            }
            assert_eq!(player_flags, cpu_slots.map(|cpu| !cpu));
        }

        let mut player_owned = true;
        for (cpu, paired, expected) in [
            (None, false, true),
            (Some(true), false, false),
            (Some(false), false, true),
            (Some(true), true, true),
            (Some(true), false, false),
        ] {
            if let Some(value) = hand_player_control_flag(cpu, paired) {
                player_owned = value;
            }
            assert_eq!(player_owned, expected);
        }
    }

    #[test]
    fn master_item_hooks_preserve_legacy_and_require_the_verified_1305_module() {
        for patch in 1..=4 {
            assert!(supports_master_item_hooks((13, 0, patch), &[0; 32]));
        }
        assert!(supports_master_item_hooks((13, 0, 5), &HAND_ITEM_BUILD_ID));
        for byte in 0..32 {
            let mut other_build = HAND_ITEM_BUILD_ID;
            other_build[byte] ^= 1;
            assert!(!supports_master_item_hooks((13, 0, 5), &other_build));
        }
        for version in [(0, 0, 0), (13, 0, 0), (13, 0, 6), (14, 0, 0)] {
            assert!(!supports_master_item_hooks(version, &HAND_ITEM_BUILD_ID));
        }
    }

    #[test]
    fn chakrams_follow_the_hand_with_the_original_height_and_pair_spacing() {
        for (x, y, z) in [(-180.0, -75.0, 0.0), (170.0, 120.0, 3.0), (0.0, 0.1, 0.0)] {
            let rings = master_chakram_positions(Vector3f { x, y, z });
            assert_near(rings[0].y, y + 20.0);
            assert_near(rings[0].y - rings[1].y, 10.0);
            for ring in rings {
                assert_near(ring.x, x);
                assert_near(ring.z, z);
            }
        }
    }

    #[test]
    fn charged_bullets_are_slot_local_and_do_not_restart_interrupted_moves() {
        let mut remaining = [2, 2];
        for status in [
            *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING,
            *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU,
        ] {
            assert!(!take_master_bullet_followup(&mut remaining[0], status));
            assert_eq!(remaining, [2, 2]);
        }
        for expected in [1, 0] {
            assert!(take_master_bullet_followup(
                &mut remaining[0],
                *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END
            ));
            assert_eq!(remaining, [expected, 2]);
        }
        assert!(!take_master_bullet_followup(
            &mut remaining[0],
            *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END
        ));
        for interrupted in [
            *ITEM_MASTERHAND_STATUS_KIND_DOWN_START,
            *ITEM_MASTERHAND_STATUS_KIND_WAIT_TIME,
            *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START,
            *ITEM_STATUS_KIND_DEAD,
        ] {
            remaining[1] = 2;
            assert!(!take_master_bullet_followup(&mut remaining[1], interrupted));
            assert_eq!(remaining, [0, 0]);
            assert!(!take_master_bullet_followup(
                &mut remaining[1],
                *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END
            ));
        }
    }

    #[test]
    fn kumo_height_is_idempotent_during_a_delayed_motion_frame() {
        let first = crazy_kumo_y_for_motion_frame(10.0, 0.0, 5.0);
        let delayed = crazy_kumo_y_for_motion_frame(10.0, 0.0, 5.0);

        assert_near(first, 46.0);
        assert_near(delayed, first);
    }

    #[test]
    fn kumo_descent_catches_up_when_motion_frames_skip() {
        let top_y = 10.0 + CRAZY_KUMO_ASCENT;

        assert_near(crazy_kumo_y_for_motion_frame(10.0, 0.0, 109.0), top_y);
        assert_near(crazy_kumo_y_for_motion_frame(10.0, 0.0, 110.0), top_y - 6.0);
        assert_near(
            crazy_kumo_y_for_motion_frame(10.0, 0.0, 113.0),
            top_y - 24.0,
        );
    }

    #[test]
    fn kumo_descent_finishes_at_the_live_floor() {
        assert_near(crazy_kumo_y_for_motion_frame(0.1, 0.0, 121.0), 0.1);
        assert_near(crazy_kumo_y_for_motion_frame(20.1, 20.0, 121.0), 20.1);
    }

    #[test]
    fn kumo_hitbox_ends_six_frames_before_the_non_attacking_tail() {
        assert!(!crazy_kumo_should_clear_attack(113.99, 165.0));
        assert!(crazy_kumo_should_clear_attack(114.0, 165.0));
        assert!(!crazy_kumo_should_clear_attack(f32::NAN, 165.0));
    }

    #[test]
    fn notautsu_uses_move_specific_body_clearance() {
        assert_near(CRAZY_NOTAUTSU_GROUND_CLEARANCE, 10.0);
        assert!(CRAZY_NOTAUTSU_GROUND_CLEARANCE > CRAZY_FLOAT_FLOOR_CLEARANCE);
    }

    #[test]
    fn paired_bark_rewinds_crazy_to_master_after_impact_pause() {
        let correction = bark_partner_frame_correction(42.0, 48.0, 120.0);

        assert_near(correction.expect("Crazy should be corrected"), 42.0);
    }

    #[test]
    fn paired_bark_does_not_finish_while_master_is_still_attacking() {
        assert!(!bark_partner_should_finish(true, true, 119.0, 120.0));
        assert!(bark_partner_should_finish(true, false, 42.0, 120.0));
    }

    #[test]
    fn standalone_bark_keeps_its_native_completion_rule() {
        assert!(!bark_partner_should_finish(false, true, 109.0, 120.0));
        assert!(bark_partner_should_finish(false, true, 110.0, 120.0));
    }
}
