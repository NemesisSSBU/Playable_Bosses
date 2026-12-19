use crate::boss_helpers;
use crate::boss_runtime::{self, BossCommonRuntime, CommonRuntimeSyncGuard};
use crate::config::CONFIG;
use crate::selection;
use smash::app::lua_bind::*;
use smash::app::sv_battle_object;
use smash::app::sv_information;
use smash::app::BattleObjectModuleAccessor;
use smash::app::FighterUtil;
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::Hash40;
use smash::phx::Vector3f;
use std::u32;

static mut CONTROLLABLE: bool = true;
static mut STOP: bool = false;
static mut ENTRY_ID: usize = 0;
static mut BOSS_ID: [u32; 8] = [0; 8];
static mut ENTRY_POSITION_PENDING: [bool; 8] = [false; 8];
static mut DEAD: bool = false;
static mut RESULT_SPAWNED: bool = false;
static mut EXISTS_PUBLIC: bool = false;
static mut FRESH_CONTROL: bool = false;
static mut JUMP_START: bool = false;
static mut DEBUG_LAST_STAGE: [i32; 8] = [-1; 8];
static mut DEBUG_LAST_FIGHTER_STATUS: [i32; 8] = [i32::MIN; 8];
static mut DEBUG_LAST_BOSS_STATUS: [i32; 8] = [i32::MIN; 8];
static mut DEBUG_LAST_FLAGS: [u16; 8] = [u16::MAX; 8];
static mut DEBUG_LAST_TRACKED_ID: [u32; 8] = [u32::MAX; 8];
static mut DEBUG_LAST_HAVE_ITEM_ID: [u32; 8] = [u32::MAX; 8];
static mut DEBUG_LAST_SCALE_BITS: [u32; 8] = [u32::MAX; 8];
// Preview-only diagnostic state. Changes in the held item or its attachment
// produce one WOL snapshot for comparison with the stage-0x135 A/B probe.
static mut WOL_PREVIEW_ATTACHMENT_SIGNATURE: [u64; 8] = [0; 8];
static mut CONTROLLER_X: f32 = 0.0;
static mut CONTROLLER_Y: f32 = 0.0;
const HIDDEN_HOST_SCALE: f32 = 0.0001;
const PREVIEW_MASTERHAND_SCALE: f32 = 0.08;
const DEFAULT_CONTROL_SPEED_MUL: f32 = 2.0;
const DEFAULT_CONTROL_SPEED_MUL_2: f32 = 0.05;
// 3.0.3/3.1.1 kept the hand 100 units inside a symmetric |dead_range.x| box,
// so it could not sit off-camera against Galeem/Dharkon. These insets are
// measured from the real blast rectangle (left, right, top, bottom).
const WOL_MH_BOUND_INSET_X: f32 = 24.0;
const WOL_MH_ENTRY_HEIGHT_FACTOR: f32 = 0.5;

extern "C" {
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10dead_rangeEP9lua_State"]
    pub fn dead_range(lua_state: u64) -> smash::phx::Vector4f;
}

pub unsafe fn check_status() -> bool {
    EXISTS_PUBLIC
        || boss_runtime::any_exists_public(&raw const boss_runtime::PLAYABLE_MASTERHAND_RUNTIME)
}

#[inline(always)]
unsafe fn load_playable_masterhand_runtime(slot: *mut BossCommonRuntime) {
    if slot.is_null() {
        return;
    }
    CONTROLLABLE = (*slot).controllable;
    STOP = (*slot).stop;
    DEAD = (*slot).dead;
    RESULT_SPAWNED = (*slot).result_spawned;
    EXISTS_PUBLIC = (*slot).exists_public;
    FRESH_CONTROL = (*slot).fresh_control;
    JUMP_START = (*slot).jump_start;
    CONTROLLER_X = (*slot).controller_x;
    CONTROLLER_Y = (*slot).controller_y;
}

#[inline(always)]
unsafe fn store_playable_masterhand_runtime(slot: *mut BossCommonRuntime) {
    if slot.is_null() {
        return;
    }
    (*slot).controllable = CONTROLLABLE;
    (*slot).stop = STOP;
    (*slot).dead = DEAD;
    (*slot).result_spawned = RESULT_SPAWNED;
    (*slot).exists_public = EXISTS_PUBLIC;
    (*slot).fresh_control = FRESH_CONTROL;
    (*slot).jump_start = JUMP_START;
    (*slot).controller_x = CONTROLLER_X;
    (*slot).controller_y = CONTROLLER_Y;
}

#[inline(always)]
unsafe fn reset_playable_masterhand_controls() {
    FRESH_CONTROL = false;
    JUMP_START = false;
    CONTROLLER_X = 0.0;
    CONTROLLER_Y = 0.0;
}

#[inline(always)]
unsafe fn reset_playable_masterhand_state(entry_id: usize) {
    CONTROLLABLE = true;
    STOP = false;
    ENTRY_ID = entry_id;
    ENTRY_POSITION_PENDING[entry_id] = false;
    DEAD = false;
    RESULT_SPAWNED = false;
    EXISTS_PUBLIC = true;
    reset_playable_masterhand_controls();
}

pub(super) unsafe fn hud_cap(entry: usize, options: &crate::config::Options) -> Option<f32> {
    tracked_world_masterhand(entry).map(|_| crate::party::hp(entry, options.wol_master_hand_hp()))
}

pub unsafe fn reset_match_state(entry_id: usize) {
    let entry = boss_runtime::sanitize_entry_id(entry_id);
    if crate::debug::enabled()
        && (BOSS_ID[entry] != 0 || DEAD || RESULT_SPAWNED || STOP || EXISTS_PUBLIC)
    {
        crate::boss_log!(
            "[PB][WOL_MH][Reset] entry={} tracked_id=0x{:x} controllable={} stop={} dead={} result_spawned={} exists_public={} fresh_control={} jump_start={} controller=({:.2},{:.2})",
            entry,
            BOSS_ID[entry],
            core::ptr::addr_of!(CONTROLLABLE).read(),
            core::ptr::addr_of!(STOP).read(),
            core::ptr::addr_of!(DEAD).read(),
            core::ptr::addr_of!(RESULT_SPAWNED).read(),
            core::ptr::addr_of!(EXISTS_PUBLIC).read(),
            core::ptr::addr_of!(FRESH_CONTROL).read(),
            core::ptr::addr_of!(JUMP_START).read(),
            core::ptr::addr_of!(CONTROLLER_X).read(),
            core::ptr::addr_of!(CONTROLLER_Y).read()
        );
    }
    CONTROLLABLE = true;
    STOP = false;
    ENTRY_ID = entry;
    BOSS_ID[entry] = 0;
    ENTRY_POSITION_PENDING[entry] = false;
    *(core::ptr::addr_of_mut!(WOL_PREVIEW_ATTACHMENT_SIGNATURE) as *mut u64).add(entry) = 0;
    DEAD = false;
    RESULT_SPAWNED = false;
    EXISTS_PUBLIC = false;
    reset_playable_masterhand_controls();
    crate::wol_pilot::clear(entry);
}

#[inline(always)]
unsafe fn log_wol_preview_attachment_once(
    module_accessor: *mut BattleObjectModuleAccessor,
    stage_id: i32,
    entry: usize,
) {
    if !crate::debug::enabled()
        || stage_id != boss_helpers::STAGE_ID_BOSS_PREVIEW
        || module_accessor.is_null()
        || entry >= 8
    {
        return;
    }

    let slot0_held = ItemModule::is_have_item(module_accessor, 0);
    let presentation_id = if slot0_held {
        ItemModule::get_have_item_id(module_accessor, 0) as u32
    } else {
        0
    };
    let signature = ((presentation_id as u64) << 1) | if slot0_held { 1 } else { 0 };
    let signatures = core::ptr::addr_of_mut!(WOL_PREVIEW_ATTACHMENT_SIGNATURE) as *mut u64;
    if *signatures.add(entry) == signature {
        return;
    }
    *signatures.add(entry) = signature;

    let object_active = presentation_id != 0 && sv_battle_object::is_active(presentation_id);
    let presentation_boma = if object_active {
        sv_battle_object::module_accessor(presentation_id)
    } else {
        core::ptr::null_mut()
    };
    let (kind, position, rotation, lr, status) = if presentation_boma.is_null() {
        (-1, [0.0; 3], [0.0; 3], 0.0, -1)
    } else {
        (
            smash::app::utility::get_kind(&mut *presentation_boma),
            [
                PostureModule::pos_x(presentation_boma),
                PostureModule::pos_y(presentation_boma),
                PostureModule::pos_z(presentation_boma),
            ],
            [
                PostureModule::rot_x(presentation_boma, 0),
                PostureModule::rot_y(presentation_boma, 0),
                PostureModule::rot_z(presentation_boma, 0),
            ],
            PostureModule::lr(presentation_boma),
            StatusModule::status_kind(presentation_boma),
        )
    };
    crate::boss_log!(
        "[PB][MasterHandWolAttachment] stage=0x{:x} entry={} slot0_held={} presentation_object_id=0x{:x} object_active={} kind={} boss_position=({:.3},{:.3},{:.3}) boss_rotation=({:.1},{:.1},{:.1}) boss_lr={:.3} boss_status={} host_position=({:.3},{:.3},{:.3}) host_root_recipe=(-270.0,180.0,-90.0) host_scale={:.4} forced_boss_position_write=false",
        stage_id,
        entry,
        slot0_held,
        presentation_id,
        object_active,
        kind,
        position[0],
        position[1],
        position[2],
        rotation[0],
        rotation[1],
        rotation[2],
        lr,
        status,
        PostureModule::pos_x(module_accessor),
        PostureModule::pos_y(module_accessor),
        PostureModule::pos_z(module_accessor),
        ModelModule::scale(module_accessor),
    );
}

#[inline(always)]
unsafe fn ensure_preview_masterhand(module_accessor: *mut BattleObjectModuleAccessor) {
    let staffroll = boss_helpers::is_classic_staffroll_stage(smash::app::stage::get_stage_id());
    if ModelModule::scale(module_accessor) != HIDDEN_HOST_SCALE
        || !ItemModule::is_have_item(module_accessor, 0)
        || boss_helpers::needs_wol_preview_item(module_accessor, *ITEM_KIND_MASTERHAND)
    {
        ItemModule::remove_all(module_accessor);
        // 3.0.3 order: acquire the presentation item while the host is still at
        // its normal scale, and only then hide the host. 3.1.0 swapped these, so
        // `have_item` ran on an already-shrunk host and the new item inherited
        // the 0.0001 scale (see `ensure_boss_item_visible`), adding a rescale +
        // visibility cycle to every preview spawn -- including the Classic Mode
        // staffroll, where this function runs as the credits begin.
        let Some(boss_boma) = boss_helpers::acquire_boss_item(
            module_accessor,
            &raw mut BOSS_ID,
            *ITEM_KIND_MASTERHAND,
        ) else {
            return;
        };
        ModelModule::set_scale(module_accessor, HIDDEN_HOST_SCALE);
        if staffroll {
            crate::amiibo_preview::apply_classic_staffroll_item(boss_boma, "wol_master_hand");
        } else {
            ModelModule::set_scale(boss_boma, PREVIEW_MASTERHAND_SCALE);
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
    if ModelModule::scale(module_accessor) == HIDDEN_HOST_SCALE {
        if staffroll {
            crate::amiibo_preview::maintain_classic_staffroll_look(
                module_accessor,
                "wol_master_hand",
            );
            return;
        }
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

#[inline(always)]
unsafe fn log_playable_masterhand_transition_snapshot(
    module_accessor: *mut BattleObjectModuleAccessor,
    fighter_manager: *mut smash::app::FighterManager,
    selected_via_slot: bool,
) {
    if module_accessor.is_null() || !crate::debug::enabled() {
        return;
    }

    let entry_id = ENTRY_ID.min(7);
    let ready_go = sv_information::is_ready_go();
    let result_mode = !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager);
    let fighter_status = StatusModule::status_kind(module_accessor);

    if !selected_via_slot
        && !result_mode
        && ready_go
        && fighter_status != *FIGHTER_STATUS_KIND_ENTRY
    {
        return;
    }

    let hidden_host = boss_helpers::is_hidden_host(module_accessor);
    let cpu_entry = boss_helpers::is_operation_cpu_entry(fighter_manager, entry_id);
    let stage_id = smash::app::stage::get_stage_id();
    let tracked_id = BOSS_ID[entry_id];
    let tracked_active = tracked_id != 0 && sv_battle_object::is_active(tracked_id);
    let boss_status = if tracked_active {
        let boss_boma = sv_battle_object::module_accessor(tracked_id);
        if boss_boma.is_null() {
            i32::MIN + 1
        } else {
            StatusModule::status_kind(boss_boma)
        }
    } else {
        -1
    };
    let have_item_id = if ItemModule::is_have_item(module_accessor, 0) {
        ItemModule::get_have_item_id(module_accessor, 0) as u32
    } else {
        0
    };
    let scale_bits = ModelModule::scale(module_accessor).to_bits();
    let flags = (selected_via_slot as u16)
        | ((cpu_entry as u16) << 1)
        | ((ready_go as u16) << 2)
        | ((result_mode as u16) << 3)
        | ((hidden_host as u16) << 4)
        | ((EXISTS_PUBLIC as u16) << 5)
        | ((CONTROLLABLE as u16) << 6)
        | ((DEAD as u16) << 7)
        | ((STOP as u16) << 8)
        | ((RESULT_SPAWNED as u16) << 9)
        | ((tracked_active as u16) << 10);

    if DEBUG_LAST_STAGE[entry_id] == stage_id
        && DEBUG_LAST_FIGHTER_STATUS[entry_id] == fighter_status
        && DEBUG_LAST_BOSS_STATUS[entry_id] == boss_status
        && DEBUG_LAST_FLAGS[entry_id] == flags
        && DEBUG_LAST_TRACKED_ID[entry_id] == tracked_id
        && DEBUG_LAST_HAVE_ITEM_ID[entry_id] == have_item_id
        && DEBUG_LAST_SCALE_BITS[entry_id] == scale_bits
    {
        return;
    }

    DEBUG_LAST_STAGE[entry_id] = stage_id;
    DEBUG_LAST_FIGHTER_STATUS[entry_id] = fighter_status;
    DEBUG_LAST_BOSS_STATUS[entry_id] = boss_status;
    DEBUG_LAST_FLAGS[entry_id] = flags;
    DEBUG_LAST_TRACKED_ID[entry_id] = tracked_id;
    DEBUG_LAST_HAVE_ITEM_ID[entry_id] = have_item_id;
    DEBUG_LAST_SCALE_BITS[entry_id] = scale_bits;

    crate::boss_log!(
        "[PB][WOL_MH][Transition] entry={} stage=0x{:x} selected={} cpu={} ready_go={} result_mode={} hidden_host={} fighter_status={} scale={:.4} have_item_id=0x{:x} tracked_id=0x{:x} tracked_active={} boss_status={} exists_public={} controllable={} dead={} stop={} result_spawned={}",
        entry_id,
        stage_id,
        selected_via_slot,
        cpu_entry,
        ready_go,
        result_mode,
        hidden_host,
        fighter_status,
        f32::from_bits(scale_bits),
        have_item_id,
        tracked_id,
        tracked_active,
        boss_status,
        core::ptr::addr_of!(EXISTS_PUBLIC).read(),
        core::ptr::addr_of!(CONTROLLABLE).read(),
        core::ptr::addr_of!(DEAD).read(),
        core::ptr::addr_of!(STOP).read(),
        core::ptr::addr_of!(RESULT_SPAWNED).read()
    );
}

#[inline(always)]
unsafe fn log_wol_acquire_trace(step: &'static str, acquire_null: Option<bool>) {
    if !crate::debug::enabled() {
        return;
    }
    let entry = core::ptr::addr_of!(ENTRY_ID).read().min(7);
    crate::boss_log!(
        "[PB][WOLAcquireTrace] step={} entry={} selected=true tracked_id=0x{:x} exists_public={} acquire_null={:?} generation={}",
        step,
        entry,
        BOSS_ID[entry],
        core::ptr::addr_of!(EXISTS_PUBLIC).read(),
        acquire_null,
        crate::boss_lifecycle_generation(entry)
    );
}

#[inline(always)]
unsafe fn acquire_cpu_world_masterhand(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_intensity: f32,
) -> Option<*mut BattleObjectModuleAccessor> {
    log_wol_acquire_trace("before_acquire", None);
    let boss_boma =
        boss_helpers::acquire_boss_item(module_accessor, &raw mut BOSS_ID, *ITEM_KIND_MASTERHAND);
    log_wol_acquire_trace("after_acquire", Some(boss_boma.is_none()));
    let boss_boma = boss_boma?;
    WorkModule::set_float(boss_boma, boss_intensity, *ITEM_INSTANCE_WORK_FLOAT_LEVEL);
    WorkModule::set_float(boss_boma, 1.0, *ITEM_INSTANCE_WORK_FLOAT_STRENGTH);
    WorkModule::on_flag(boss_boma, *ITEM_INSTANCE_WORK_FLAG_ANGRY);
    WorkModule::set_int(
        boss_boma,
        *ITEM_TRAIT_FLAG_BOSS,
        *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
    );
    WorkModule::set_float(boss_boma, 9999.0, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
    ModelModule::set_scale(module_accessor, HIDDEN_HOST_SCALE);
    if !CONFIG.options.wol_master_hand_normal.unwrap_or(false) {
        ModelModule::set_scale(boss_boma, 1.15);
    }
    crate::boss_log!(
        "[PB][WOL_MH][Acquire] mode=cpu entry={} requested_kind={} tracked_id=0x{:x} boss_kind={} boss_status={} host_scale={:.4}",
        core::ptr::addr_of!(ENTRY_ID).read(),
        *ITEM_KIND_MASTERHAND,
        BOSS_ID[ENTRY_ID.min(7)],
        smash::app::utility::get_kind(&mut *boss_boma),
        StatusModule::status_kind(boss_boma),
        ModelModule::scale(module_accessor)
    );
    Some(boss_boma)
}

/// Kind 422 (World of Light's playable hand) reads Player 1's pad by itself, so another
/// player's hand would be steered by P1 (a CPU's gets its input from `wol_pilot`). It also
/// cannot share a match with kind 352: both finalize Master Hand's model when the battle
/// unloads, and the game crashes on the way to results. So every WOL hand in a match uses
/// the same kind: 352 once there is a Master Hand, or a human hand other than P1's.
static mut PLAYER_ITEM_IS_MASTERHAND: bool = false;

unsafe fn match_needs_masterhand_item(fighter_manager: *mut smash::app::FighterManager) -> bool {
    (0..crate::MAX_FIGHTERS).any(|entry| match selection::entry_loaded_master_hand(entry) {
        None => false,
        Some(false) => true,
        Some(true) => entry != 0 && !boss_helpers::is_operation_cpu_entry(fighter_manager, entry),
    })
}

/// A CPU's hand on kind 352 runs the game's Master Hand AI; on kind 422 it has a pilot.
unsafe fn runs_native_ai(fighter_manager: *mut smash::app::FighterManager, entry: usize) -> bool {
    PLAYER_ITEM_IS_MASTERHAND && boss_helpers::is_operation_cpu_entry(fighter_manager, entry)
}

/// The hand for `entry`, and whether it runs the game's own Master Hand AI.
unsafe fn acquire_world_masterhand(
    module_accessor: *mut BattleObjectModuleAccessor,
    fighter_manager: *mut smash::app::FighterManager,
    entry: usize,
) -> Option<(*mut BattleObjectModuleAccessor, bool)> {
    PLAYER_ITEM_IS_MASTERHAND = match_needs_masterhand_item(fighter_manager);
    let native_ai = runs_native_ai(fighter_manager, entry);
    let boss_boma = if native_ai {
        acquire_cpu_world_masterhand(module_accessor, CONFIG.options.boss_difficulty.unwrap_or(10.0))
    } else {
        acquire_player_world_masterhand(module_accessor)
    };
    boss_boma.map(|boss_boma| (boss_boma, native_ai))
}

/// The World of Light hand `entry` plays, if any.
pub(crate) unsafe fn hand(entry: usize) -> Option<*mut BattleObjectModuleAccessor> {
    boss_helpers::tracked_item_by_kind(&raw const BOSS_ID, entry, player_item_kind()).map(|(_, hand)| hand)
}

unsafe fn player_item_kind() -> i32 {
    if PLAYER_ITEM_IS_MASTERHAND {
        *ITEM_KIND_MASTERHAND
    } else {
        *ITEM_KIND_PLAYABLE_MASTERHAND
    }
}

/// The plugin, not the item, turns this pilot's input into moves.
unsafe fn manual_wol_control() -> bool {
    PLAYER_ITEM_IS_MASTERHAND
}

unsafe fn wol_status(playable: i32) -> i32 {
    map_wol_status(playable, PLAYER_ITEM_IS_MASTERHAND)
}

/// The kind 352 status for a kind 422 status when the human hand runs on kind 352.
fn map_wol_status(playable: i32, on_masterhand: bool) -> i32 {
    if !on_masterhand {
        return playable;
    }
    [
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT, *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_MOVE, -1),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_TURN, *ITEM_MASTERHAND_STATUS_KIND_TURN),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBI_BEAM, *ITEM_MASTERHAND_STATUS_KIND_YUBI_BEAM),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START, *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING, *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU, *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END, *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIPACCHIN_START, *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_START),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIPACCHIN_END, *ITEM_MASTERHAND_STATUS_KIND_YUBIPACCHIN_END),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_IRON_BALL_START, *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_START),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_IRON_BALL_END, *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_END),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_CHAKRAM_START, *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_START),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_CHAKRAM_END, *ITEM_MASTERHAND_STATUS_KIND_CHAKRAM_END),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_DRILL_START, *ITEM_MASTERHAND_STATUS_KIND_DRILL_START),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_DRILL_END, *ITEM_MASTERHAND_STATUS_KIND_DRILL_END),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_HIPPATAKU, *ITEM_MASTERHAND_STATUS_KIND_HIPPATAKU),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_HIPPATAKU_HOLD, *ITEM_MASTERHAND_STATUS_KIND_HIPPATAKU_HOLD),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOLD, *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOLD),
        (*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_END, *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_END),
    ]
    .iter()
    .find(|(from, _)| *from == playable)
    .map_or(playable, |&(_, to)| to)
}

unsafe fn is_masterhand_ai_wait(status: i32) -> bool {
    [
        *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE,
        *ITEM_MASTERHAND_STATUS_KIND_WAIT_FEINT,
        *ITEM_MASTERHAND_STATUS_KIND_WAIT_TIME,
        *ITEM_MASTERHAND_STATUS_KIND_COMPOUND_ATTACK_WAIT,
        *ITEM_MASTERHAND_STATUS_KIND_PH_RANDOM_TIME_WAIT,
        *ITEM_MASTERHAND_STATUS_KIND_RND_WAIT,
        *ITEM_MASTERHAND_STATUS_KIND_WAIT_TO_POINT,
    ]
    .contains(&status)
}

#[inline(always)]
unsafe fn acquire_player_world_masterhand(
    module_accessor: *mut BattleObjectModuleAccessor,
) -> Option<*mut BattleObjectModuleAccessor> {
    let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
    log_wol_acquire_trace("before_acquire", None);
    let boss_boma = boss_helpers::acquire_boss_item(
        module_accessor,
        &raw mut BOSS_ID,
        player_item_kind(),
    );
    log_wol_acquire_trace("after_acquire", Some(boss_boma.is_none()));
    let boss_boma = boss_boma?;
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
    WorkModule::set_float(boss_boma, 9999.0, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
    log_wol_acquire_trace("before_hide_host", Some(false));
    ModelModule::set_scale(module_accessor, HIDDEN_HOST_SCALE);
    log_wol_acquire_trace("after_hide_host", Some(false));
    crate::boss_log!(
        "[PB][WOL_MH][Acquire] mode=player entry={} requested_kind={} tracked_id=0x{:x} boss_kind={} boss_status={} host_scale={:.4}",
        core::ptr::addr_of!(ENTRY_ID).read(),
        player_item_kind(),
        BOSS_ID[ENTRY_ID.min(7)],
        smash::app::utility::get_kind(&mut *boss_boma),
        StatusModule::status_kind(boss_boma),
        ModelModule::scale(module_accessor)
    );
    Some(boss_boma)
}

#[inline(always)]
unsafe fn start_world_masterhand_entry(
    boss_boma: *mut BattleObjectModuleAccessor,
    native_ai: bool,
) {
    if boss_boma.is_null() {
        return;
    }

    if native_ai {
        StatusModule::change_status_request_from_script(
            boss_boma,
            *ITEM_STATUS_KIND_FOR_BOSS_START,
            true,
        );
        return;
    }

    // Match the established post-wipe restoration path on the first player
    // spawn so cold and consecutive rounds begin from the same item state.
    StatusModule::change_status_request_from_script(
        boss_boma,
        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT),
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
    if PostureModule::lr(boss_boma) != 1.0 {
        PostureModule::set_lr(boss_boma, 1.0);
        PostureModule::update_rot_y_lr(boss_boma);
    }
}

#[inline(always)]
unsafe fn lock_player_world_masterhand_countdown(boss_boma: *mut BattleObjectModuleAccessor) {
    let wait_status = wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT);
    let wait_motion = smash::hash40("wait");
    let status = StatusModule::status_kind(boss_boma);
    let motion = MotionModule::motion_kind(boss_boma);

    if status != wait_status {
        StatusModule::change_status_request_from_script(boss_boma, wait_status, true);
    }
    if motion != wait_motion {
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
    if status != wait_status || motion != wait_motion {
        AttackModule::clear_all(boss_boma);
    }
}

#[inline(always)]
unsafe fn tracked_world_masterhand(entry: usize) -> Option<*mut BattleObjectModuleAccessor> {
    if entry >= crate::MAX_FIGHTERS {
        return None;
    }
    let id = BOSS_ID[entry];
    if id == 0 || !sv_battle_object::is_active(id) {
        return None;
    }
    let item = sv_battle_object::module_accessor(id);
    is_world_masterhand_boma(item).then_some(item)
}

#[inline(always)]
unsafe fn resolve_world_masterhand_boss(
    module_accessor: *mut BattleObjectModuleAccessor,
) -> *mut BattleObjectModuleAccessor {
    let entry = boss_helpers::entry_id(module_accessor);
    if module_accessor.is_null() || entry >= 8 {
        return std::ptr::null_mut();
    }
    if let Some(boss_boma) = tracked_world_masterhand(entry) {
        return boss_boma;
    }

    if let Some((_, id, boma)) = held_world_masterhand_item(module_accessor) {
        BOSS_ID[entry] = id;
        return boma;
    }
    BOSS_ID[entry] = 0;
    std::ptr::null_mut()
}

#[inline(always)]
unsafe fn restore_world_masterhand_after_item_wipe(
    module_accessor: *mut BattleObjectModuleAccessor,
    fighter_manager: *mut smash::app::FighterManager,
) -> Option<()> {
    if module_accessor.is_null() || !sv_information::is_ready_go() || DEAD {
        return Some(());
    }
    if !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager) {
        return Some(());
    }

    let entry = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
    ENTRY_ID = entry;
    if !resolve_world_masterhand_boss(module_accessor).is_null() {
        return Some(());
    }

    ItemModule::remove_all(module_accessor);
    EXISTS_PUBLIC = true;
    RESULT_SPAWNED = false;
    let (boss_boma, native_ai) = acquire_world_masterhand(module_accessor, fighter_manager, entry)?;
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
    let boss_pos = Vector3f {
        x: PostureModule::pos_x(module_accessor),
        y: PostureModule::pos_y(module_accessor),
        z: PostureModule::pos_z(module_accessor),
    };
    PostureModule::set_pos(boss_boma, &boss_pos);
    StatusModule::change_status_request_from_script(
        boss_boma,
        if native_ai {
            *ITEM_MASTERHAND_STATUS_KIND_WAIT_CHASE
        } else {
            wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT)
        },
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
    crate::boss_log!(
        "[PB][Recover] entry {}: restored WOL Master Hand after item wipe native_ai={} tracked_id=0x{:x} tracked_kind={} tracked_status={} host_scale={:.4}",
        entry,
        native_ai,
        BOSS_ID[entry],
        smash::app::utility::get_kind(&mut *boss_boma),
        StatusModule::status_kind(boss_boma),
        ModelModule::scale(module_accessor)
    );
    Some(())
}

#[inline(always)]
fn is_world_masterhand_item(category: i32, kind: i32) -> bool {
    category == *BATTLE_OBJECT_CATEGORY_ITEM
        && (kind == *ITEM_KIND_MASTERHAND || kind == *ITEM_KIND_PLAYABLE_MASTERHAND)
}

#[inline(always)]
unsafe fn is_world_masterhand_boma(module_accessor: *mut BattleObjectModuleAccessor) -> bool {
    !module_accessor.is_null()
        && is_world_masterhand_item(
            smash::app::utility::get_category(&mut *module_accessor),
            smash::app::utility::get_kind(&mut *module_accessor),
        )
}

#[inline(always)]
unsafe fn held_world_masterhand_item(
    module_accessor: *mut BattleObjectModuleAccessor,
) -> Option<(i32, u32, *mut BattleObjectModuleAccessor)> {
    boss_helpers::held_item_by_kind(
        module_accessor,
        &[*ITEM_KIND_MASTERHAND, *ITEM_KIND_PLAYABLE_MASTERHAND],
    )
}

#[inline(always)]
unsafe fn handle_playable_masterhand_stock_drain(
    module_accessor: *mut BattleObjectModuleAccessor,
    fighter_manager: *mut smash::app::FighterManager,
    boss_boma: *mut BattleObjectModuleAccessor,
) {
    if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_DEAD {
        return;
    }
    HitModule::set_whole(module_accessor, smash::app::HitStatus(*HIT_STATUS_OFF), 0);
    HitModule::set_whole(boss_boma, smash::app::HitStatus(*HIT_STATUS_OFF), 0);
    ItemModule::remove_all(module_accessor);
    if STOP {
        return;
    }
    if crate::config::boss_respawn() {
        StatusModule::change_status_request_from_script(
            module_accessor,
            boss_helpers::host_death(module_accessor),
            true,
        );
        STOP = true;
    } else {
        boss_helpers::request_hidden_host_stock_drain(
            module_accessor,
            fighter_manager,
            ENTRY_ID,
            &raw mut STOP,
        );
    }
}

#[allow(dead_code)]
#[inline(always)]
unsafe fn teardown_world_masterhand_post_match_transition(
    module_accessor: *mut BattleObjectModuleAccessor,
) -> bool {
    let entry = boss_helpers::entry_id(module_accessor);
    let tracked_id = BOSS_ID[entry];
    let tracked_boma = if tracked_id != 0 && sv_battle_object::is_active(tracked_id) {
        sv_battle_object::module_accessor(tracked_id)
    } else {
        std::ptr::null_mut()
    };
    let tracked_is_world_masterhand = is_world_masterhand_boma(tracked_boma);
    let held_world_masterhand = held_world_masterhand_item(module_accessor);
    let held_world_masterhand_id = held_world_masterhand.map(|(_, item_id, _)| item_id);
    let terminate_tracked_world_masterhand = tracked_is_world_masterhand
        && held_world_masterhand_id.map_or(true, |held_item_id| held_item_id != tracked_id);
    if !tracked_is_world_masterhand && held_world_masterhand.is_none() && !EXISTS_PUBLIC {
        return false;
    }

    if tracked_is_world_masterhand {
        HitModule::set_whole(tracked_boma, smash::app::HitStatus(*HIT_STATUS_OFF), 0);
        SlowModule::clear_whole(tracked_boma);
        StatusModule::change_status_request_from_script(
            tracked_boma,
            if terminate_tracked_world_masterhand {
                *ITEM_STATUS_KIND_DEAD
            } else {
                *ITEM_STATUS_KIND_STANDBY
            },
            true,
        );
    }

    if let Some((slot, held_item_id, held_boma)) = held_world_masterhand {
        if held_item_id != tracked_id {
            if is_world_masterhand_boma(held_boma) {
                HitModule::set_whole(held_boma, smash::app::HitStatus(*HIT_STATUS_OFF), 0);
                StatusModule::change_status_request_from_script(
                    held_boma,
                    *ITEM_STATUS_KIND_STANDBY,
                    true,
                );
            }
        }
        ItemModule::remove_item(module_accessor, slot);
    }

    boss_helpers::clear_hidden_host_effects(module_accessor);
    boss_helpers::stop_hidden_host_mario_result_sfx(module_accessor);
    ModelModule::set_scale(module_accessor, HIDDEN_HOST_SCALE);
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

    BOSS_ID[entry] = 0;
    EXISTS_PUBLIC = false;
    ENTRY_POSITION_PENDING[entry] = false;
    CONTROLLABLE = false;
    STOP = false;
    DEAD = false;
    RESULT_SPAWNED = false;
    reset_playable_masterhand_controls();

    crate::boss_log!(
        "[PB][WOL_MH][Cleanup] entry {}: cleared WOL runtime on non-ready_go transition tracked_wol={} held_wol={}",
        entry,
        tracked_is_world_masterhand,
        held_world_masterhand.is_some()
    );
    crate::boss_log!(
        "[PB][WOL_MH][CleanupState] entry {}: terminate_tracked_wol={} tracked_id=0x{:x} held_id=0x{:x}",
        entry,
        terminate_tracked_world_masterhand,
        tracked_id,
        held_world_masterhand_id.unwrap_or(0)
    );

    true
}

#[inline(always)]
fn smoothed_control_axis(current: f32, stick: f32) -> f32 {
    let target = stick * DEFAULT_CONTROL_SPEED_MUL;
    let step = if stick == 0.0 { 1.0 } else { target.abs() } * DEFAULT_CONTROL_SPEED_MUL_2;
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

#[inline(always)]
unsafe fn apply_smoothed_playable_masterhand_input(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
    move_scale: f32,
) {
    CONTROLLER_X = smoothed_control_axis(
        CONTROLLER_X,
        ControlModule::get_stick_x(module_accessor),
    );
    CONTROLLER_Y = smoothed_control_axis(
        CONTROLLER_Y,
        ControlModule::get_stick_y(module_accessor),
    );
    let pos = Vector3f {
        x: CONTROLLER_X * move_scale,
        y: CONTROLLER_Y * move_scale,
        z: 0.0,
    };
    PostureModule::add_pos(boss_boma, &pos);
}

#[inline(always)]
unsafe fn is_cpu_world_masterhand_item_throw_status(status: i32) -> bool {
    status == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_PRE_MOVE
        || status == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_START
        || status == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL
        || status == *ITEM_MASTERHAND_STATUS_KIND_IRON_BALL_END
        || status == *ITEM_MASTERHAND_STATUS_KIND_PAINT_BALL_START
        || status == *ITEM_MASTERHAND_STATUS_KIND_PAINT_BALL
        || status == *ITEM_MASTERHAND_STATUS_KIND_PAINT_BALL_END
}

#[inline(always)]
unsafe fn skip_cpu_world_masterhand_item_throws(
    fighter_manager: *mut smash::app::FighterManager,
    boss_boma: *mut BattleObjectModuleAccessor,
) {
    if boss_boma.is_null() || DEAD || !sv_information::is_ready_go() {
        return;
    }
    if !runs_native_ai(fighter_manager, ENTRY_ID) {
        return;
    }
    if !is_cpu_world_masterhand_item_throw_status(StatusModule::status_kind(boss_boma)) {
        return;
    }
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
}

#[inline(always)]
unsafe fn apply_wol_mh_dead_range(
    lua_state: u64,
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
) {
    if module_accessor.is_null() || boss_boma.is_null() {
        return;
    }
    let range = dead_range(lua_state);
    boss_helpers::sync_flying_boss_hidden_host(
        module_accessor,
        boss_boma,
        range.x,
        range.y,
        range.z,
        range.w,
        WOL_MH_BOUND_INSET_X,
    );
}

#[inline]
fn wol_masterhand_entry_anchor(
    range_x: f32,
    range_y: f32,
    range_z: f32,
    range_w: f32,
) -> Option<(f32, f32)> {
    let rectangle = range_x < range_y && range_z > range_w;
    let symmetric = range_z == 0.0 && range_w == 0.0 && range_x != 0.0 && range_y != 0.0;
    if ![range_x, range_y, range_z, range_w]
        .iter()
        .all(|v| v.is_finite())
        || !(rectangle || symmetric)
    {
        return None;
    }
    let (left, right, _, top) = boss_helpers::flying_boss_safe_box(
        range_x,
        range_y,
        range_z,
        range_w,
        WOL_MH_BOUND_INSET_X,
    );
    Some(((left + right) * 0.5, top * WOL_MH_ENTRY_HEIGHT_FACTOR))
}

fn take_pending_entry_anchor(
    pending: &mut bool,
    host_status: i32,
    boss_status: i32,
    status_changing: bool,
    range: smash::phx::Vector4f,
) -> Option<(f32, f32)> {
    if !*pending
        || host_status == *FIGHTER_STATUS_KIND_DEMO
        || host_status == *FIGHTER_STATUS_KIND_ENTRY
        || host_status == *FIGHTER_STATUS_KIND_STANDBY
        || boss_status != unsafe { wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT) }
        || status_changing
    {
        return None;
    }
    let anchor = wol_masterhand_entry_anchor(range.x, range.y, range.z, range.w)?;
    *pending = false;
    Some(anchor)
}

#[inline(always)]
unsafe fn place_world_masterhand_at_entry_anchor(
    module_accessor: *mut BattleObjectModuleAccessor,
    boss_boma: *mut BattleObjectModuleAccessor,
    range: smash::phx::Vector4f,
    (x, y): (f32, f32),
) {
    if module_accessor.is_null() || boss_boma.is_null() {
        return;
    }

    let entry_pos = Vector3f {
        x,
        y,
        z: PostureModule::pos_z(boss_boma),
    };
    PostureModule::set_pos(boss_boma, &entry_pos);
    PostureModule::set_pos(module_accessor, &entry_pos);
    crate::boss_log!(
        "[PB][WOL_MH][EntryPosition] entry={} source=stage_half_top_center range=({:.2},{:.2},{:.2},{:.2}) position=({:.2},{:.2},{:.2}) host_status={} boss_status={}",
        boss_helpers::entry_id(module_accessor),
        range.x,
        range.y,
        range.z,
        range.w,
        entry_pos.x,
        entry_pos.y,
        entry_pos.z,
        StatusModule::status_kind(module_accessor),
        StatusModule::status_kind(boss_boma)
    );
}

extern "C" fn once_per_fighter_frame(fighter: &mut L2CFighterCommon) {
    unsafe {
        let lua_state = fighter.lua_state_agent;
        let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
        let fighter_kind = smash::app::utility::get_kind(module_accessor);
        if fighter_kind == *FIGHTER_KIND_MARIO {
            ENTRY_ID = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
            let _runtime_guard = CommonRuntimeSyncGuard::new(
                boss_runtime::slot_ptr(
                    &raw mut boss_runtime::PLAYABLE_MASTERHAND_RUNTIME,
                    ENTRY_ID,
                ),
                load_playable_masterhand_runtime,
                store_playable_masterhand_runtime,
            );
            let fighter_manager = boss_helpers::fighter_manager();

            let selected_via_slot =
                selection::is_selected_css_boss(module_accessor, *ITEM_KIND_PLAYABLE_MASTERHAND);
            log_playable_masterhand_transition_snapshot(
                module_accessor,
                fighter_manager,
                selected_via_slot,
            );
            if selected_via_slot {
                boss_helpers::clear_hidden_host_effects(module_accessor);
                let stage_id = smash::app::stage::get_stage_id();
                if boss_helpers::is_boss_preview_stage(stage_id) {
                    ensure_preview_masterhand(module_accessor);
                    log_wol_preview_attachment_once(module_accessor, stage_id, ENTRY_ID);
                } else if !boss_helpers::is_boss_passthrough_stage(stage_id) {
                    if restore_world_masterhand_after_item_wipe(module_accessor, fighter_manager).is_none() {
                        return;
                    }
                    if sv_information::is_ready_go() == false {
                        let entry = boss_helpers::entry_id(module_accessor);
                        let needs_entry_init = boss_helpers::needs_hidden_host_entry_init(
                            module_accessor,
                            &raw const BOSS_ID,
                            entry,
                        );
                        if needs_entry_init {
                            DEAD = false;
                            CONTROLLABLE = true;
                        }
                        JUMP_START = false;
                        STOP = false;
                        FRESH_CONTROL = false;
                        let lua_state = fighter.lua_state_agent;
                        let module_accessor =
                            smash::app::sv_system::battle_object_module_accessor(lua_state);
                        ENTRY_ID = boss_helpers::entry_id(module_accessor);
                        let needs_entry_init = boss_helpers::needs_hidden_host_entry_init(
                            module_accessor,
                            &raw const BOSS_ID,
                            ENTRY_ID,
                        );
                        if needs_entry_init {
                            log_wol_acquire_trace("before_init", None);
                            EXISTS_PUBLIC = true;
                            RESULT_SPAWNED = false;
                            let Some((boss_boma, native_ai)) =
                                acquire_world_masterhand(module_accessor, fighter_manager, ENTRY_ID)
                            else {
                                return;
                            };
                            start_world_masterhand_entry(boss_boma, native_ai);
                            // Keep the intro anchor, then finalize after native entry releases the item.
                            ENTRY_POSITION_PENDING[ENTRY_ID] = !native_ai;
                            let range = dead_range(fighter.lua_state_agent);
                            if let Some(anchor) =
                                wol_masterhand_entry_anchor(range.x, range.y, range.z, range.w)
                            {
                                place_world_masterhand_at_entry_anchor(
                                    module_accessor,
                                    boss_boma,
                                    range,
                                    anchor,
                                );
                            }
                        }
                    }

                    if !smash::app::smashball::is_training_mode()
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                        && StatusModule::status_kind(module_accessor) != *FIGHTER_STATUS_KIND_DEAD
                        && !STOP
                        && !crate::config::boss_respawn()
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
                        && STOP
                        && !crate::config::boss_respawn()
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
                        && ModelModule::scale(module_accessor) == HIDDEN_HOST_SCALE
                        && StatusModule::status_kind(module_accessor)
                            == *FIGHTER_STATUS_KIND_REBIRTH
                        && !boss_helpers::hold_for_dying_boss(module_accessor, DEAD && !STOP)
                    {
                        if smash::app::smashball::is_training_mode()
                            || crate::config::boss_respawn()
                        {
                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_FALL,
                                true,
                            );
                            let lua_state = fighter.lua_state_agent;
                            let module_accessor =
                                smash::app::sv_system::battle_object_module_accessor(lua_state);
                            let entry_id = boss_helpers::entry_id(module_accessor);
                            reset_playable_masterhand_state(entry_id);
                            JUMP_START = false;
                            STOP = false;
                            FRESH_CONTROL = false;
                            let Some((boss_boma, native_ai)) =
                                acquire_world_masterhand(module_accessor, fighter_manager, ENTRY_ID)
                            else {
                                return;
                            };
                            start_world_masterhand_entry(boss_boma, native_ai);
                            let x = PostureModule::pos_x(module_accessor);
                            let y = PostureModule::pos_y(module_accessor);
                            let z = PostureModule::pos_z(module_accessor);
                            let module_pos = Vector3f { x: x, y: y, z: z };
                            PostureModule::set_pos(boss_boma, &module_pos);
                            if !native_ai {
                                CONTROLLABLE = true;
                            }
                        }
                    }

                    if sv_information::is_ready_go() == false {
                        if StatusModule::status_kind(module_accessor) == *FIGHTER_STATUS_KIND_ENTRY
                        {
                            FighterManager::set_cursor_whole(fighter_manager, false);
                            ArticleModule::set_visibility_whole(
                                module_accessor,
                                *FIGHTER_MARIO_GENERATE_ARTICLE_PUMP,
                                false,
                                smash::app::ArticleOperationTarget(0),
                            );
                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_WAIT,
                                true,
                            );
                        }
                    }

                    // Flags and new damage stuff

                    let boss_boma = resolve_world_masterhand_boss(module_accessor);
                    if boss_boma.is_null() {
                        return;
                    }

                    if DEAD || JUMP_START {
                        ENTRY_POSITION_PENDING[ENTRY_ID] = false;
                    } else if ENTRY_POSITION_PENDING[ENTRY_ID] {
                        let range = dead_range(fighter.lua_state_agent);
                        if let Some(anchor) = take_pending_entry_anchor(
                            &mut ENTRY_POSITION_PENDING[ENTRY_ID],
                            StatusModule::status_kind(module_accessor),
                            StatusModule::status_kind(boss_boma),
                            StatusModule::is_changing(boss_boma),
                            range,
                        ) {
                            place_world_masterhand_at_entry_anchor(
                                module_accessor,
                                boss_boma,
                                range,
                                anchor,
                            );
                        }
                    }

                    if sv_information::is_ready_go() == true {
                        let boss_hp =
                            WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP);
                        if boss_hp != 999.0 {
                            let sub_hp = 999.0 - boss_hp;
                            let entry_id = ENTRY_ID;
                            crate::boss_log!(
                                "[PB][DamageSet][WOL_MH] entry {}: boss_hp={} -> add_damage={}",
                                entry_id,
                                boss_hp,
                                sub_hp
                            );
                            // A dead boss's item keeps losing HP; in Stamina that KO'd the waiting host.
                            if !DEAD {
                                DamageModule::add_damage(module_accessor, sub_hp, 0);
                            }
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
                        }
                        if CONTROLLABLE && manual_wol_control() {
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
                            MotionModule::set_rate(boss_boma, 1.0);
                            smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                boss_boma, 1.0,
                            );
                        }
                        // println!("RATE: {}", MotionModule::rate(boss_boma));
                        JostleModule::set_status(module_accessor, false);
                        skip_cpu_world_masterhand_item_throws(fighter_manager, boss_boma);
                    }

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
                                smash::phx::Hash40::new("fall"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                    }

                    if DEAD == false {
                        if ModelModule::scale(module_accessor) == 0.0001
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
                                    if DEAD == false {
                                        CONTROLLABLE = false;
                                        EXISTS_PUBLIC = false;
                                        DEAD = true;
                                        let entry_id = ENTRY_ID;
                                        crate::boss_log!(
                                            "[PB][StatusDead][WOL_MH] entry {}: fighter dead in HP mode, killing boss",
                                            entry_id
                                        );
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_STATUS_KIND_DEAD,
                                            true,
                                        );
                                    }
                                }
                            }
                        }
                    }

                    if sv_information::is_ready_go() == true {
                        JostleModule::set_status(module_accessor, false);
                        let hp = crate::party::hp(ENTRY_ID, CONFIG.options.wol_master_hand_hp());
                        if DamageModule::damage(module_accessor, 0) >= hp
                            && FighterUtil::is_hp_mode(module_accessor) == false
                        {
                            if DEAD == false {
                                DEAD = true;
                                let entry_id = ENTRY_ID;
                                crate::boss_log!(
                                    "[PB][StatusDead][WOL_MH] entry {}: reached HP threshold {}, killing boss",
                                    entry_id,
                                    hp
                                );
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_STATUS_KIND_DEAD,
                                    true,
                                );
                            }
                        }
                    }

                    if ModelModule::scale(module_accessor) == 0.0001 {
                        apply_wol_mh_dead_range(
                            fighter.lua_state_agent,
                            module_accessor,
                            boss_boma,
                        );

                        // SETS POWER

                        if !CONFIG.options.wol_master_hand_normal.unwrap_or(false) {
                            if !runs_native_ai(fighter_manager, ENTRY_ID) {
                                if StatusModule::status_kind(boss_boma)
                                    != wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START)
                                    && StatusModule::status_kind(boss_boma)
                                        != wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING)
                                    && StatusModule::status_kind(boss_boma)
                                        != wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU)
                                    && StatusModule::status_kind(boss_boma)
                                        != wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END)
                                {
                                    AttackModule::set_power_mul(boss_boma, 0.5);
                                    AttackModule::set_power_mul_2nd(boss_boma, 1.0);
                                    AttackModule::set_power_mul_3rd(boss_boma, 1.0);
                                    AttackModule::set_power_mul_4th(boss_boma, 1.0);
                                    AttackModule::set_power_mul_5th(boss_boma, 1.0);
                                } else {
                                    AttackModule::set_power_mul(boss_boma, 0.02);
                                    AttackModule::set_power_mul_2nd(boss_boma, 0.2);
                                    AttackModule::set_power_mul_3rd(boss_boma, 0.2);
                                    AttackModule::set_power_mul_4th(boss_boma, 0.2);
                                    AttackModule::set_power_mul_5th(boss_boma, 0.2);
                                }
                            }
                        }

                        if DEAD == true {
                            if sv_information::is_ready_go() == true {
                                if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_STANDBY
                                {
                                    if StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_DEAD
                                    {
                                        if StatusModule::status_kind(boss_boma)
                                            != *FIGHTER_STATUS_KIND_DEAD
                                        {
                                            if StatusModule::status_kind(boss_boma)
                                                != *FIGHTER_STATUS_KIND_STANDBY
                                            {
                                                SlowModule::clear_whole(boss_boma);
                                                StatusModule::change_status_request_from_script(
                                                    boss_boma,
                                                    *ITEM_STATUS_KIND_STANDBY,
                                                    true,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if sv_information::is_ready_go() == true {
                            if DEAD == true {
                                handle_playable_masterhand_stock_drain(
                                    module_accessor,
                                    fighter_manager,
                                    boss_boma,
                                );
                            }
                        }

                        if DEAD == false && sv_information::is_ready_go() == true && !JUMP_START {
                            JUMP_START = true;
                            if runs_native_ai(fighter_manager, ENTRY_ID) {
                                // ITEM_KIND_MASTERHAND stays in FOR_BOSS_START after Go
                                // unless we cut the entry animation. Native CPU AI only
                                // starts from a wait status (WAIT_CHASE), which is why
                                // stunning it previously "woke it up".
                                // Yes I wrote these comments to myself because it drives
                                // me insane trying to remember all these things and
                                // putting it through an LLM is borderline useless.
                                CONTROLLABLE = false;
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
                            } else {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT),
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
                            }
                        }
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                            && !PLAYER_ITEM_IS_MASTERHAND
                        {
                            crate::wol_pilot::tick(ENTRY_ID, boss_boma, JUMP_START && !DEAD);
                        }
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                            && sv_information::is_ready_go() == true
                            && manual_wol_control()
                        {
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBI_BEAM)
                            {
                                apply_smoothed_playable_masterhand_input(
                                    module_accessor,
                                    boss_boma,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_TURN)
                            {
                                apply_smoothed_playable_masterhand_input(
                                    module_accessor,
                                    boss_boma,
                                    1.0,
                                );
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIPACCHIN_END)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_HIPPATAKU)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBI_BEAM)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_IRON_BALL_END)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_CHAKRAM_END)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_DRILL_END)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING)
                            {
                                apply_smoothed_playable_masterhand_input(
                                    module_accessor,
                                    boss_boma,
                                    1.0,
                                );
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_SPECIAL,
                                ) == false
                                {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU),
                                        true,
                                    );
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_TURN)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_TURN {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }
                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_END)
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma) - 5.0
                                {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }

                            // Kind 352 falls into its own AI waits after an attack: take control back.
                            if PLAYER_ITEM_IS_MASTERHAND
                                && !DEAD
                                && is_masterhand_ai_wait(StatusModule::status_kind(boss_boma))
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                            if FRESH_CONTROL && !DEAD {
                                FRESH_CONTROL = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    if PLAYER_ITEM_IS_MASTERHAND {
                                        *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
                                    } else {
                                        *ITEM_STATUS_KIND_WAIT
                                    },
                                    true,
                                );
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
                            }

                            if sv_information::is_ready_go() == true
                                && (StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_WAIT
                                    || StatusModule::status_kind(boss_boma)
                                        == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT)
                                    || MotionModule::motion_kind(boss_boma)
                                        == smash::hash40("wait"))
                            {
                                if !CONTROLLABLE {
                                    CONTROLLABLE = true;
                                    FRESH_CONTROL = true;
                                }
                            }

                            if StatusModule::status_kind(boss_boma)
                                == wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_MOVE)
                            {
                                let x = PostureModule::pos_x(boss_boma);
                                let y = PostureModule::pos_y(boss_boma);
                                let z = PostureModule::pos_z(boss_boma);
                                let boss_pos = Vector3f { x: x, y: y, z: z };
                                let boss_pos_2 = Vector3f {
                                    x: x,
                                    y: y + 20.0,
                                    z: z,
                                };
                                PostureModule::set_pos(module_accessor, &boss_pos_2);
                                PostureModule::set_pos(boss_boma, &boss_pos);
                            }

                            // Final Smash: a claimed Smash Ball turns B into Iron Ball, Chakram, Finger Laser.
                            if crate::final_smash::tick(
                                fighter,
                                ENTRY_ID,
                                module_accessor,
                                boss_boma,
                                CONTROLLABLE,
                                !boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) && !DEAD,
                                &[
                                    wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_IRON_BALL_START),
                                    wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_CHAKRAM_START),
                                    wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBI_BEAM),
                                ],
                            ) {
                                CONTROLLABLE = false;
                            }
                            if sv_information::is_ready_go() == true
                                && StatusModule::status_kind(boss_boma)
                                    != wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_TURN)
                                && CONTROLLABLE
                                && !DEAD
                            {
                                apply_smoothed_playable_masterhand_input(
                                    module_accessor,
                                    boss_boma,
                                    1.0,
                                );

                                if PostureModule::lr(boss_boma) == 1.0 {
                                    // right
                                    if ControlModule::get_stick_x(module_accessor) < -0.95 {
                                        CONTROLLABLE = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_TURN),
                                            true,
                                        );
                                    }
                                }
                                if PostureModule::lr(boss_boma) == -1.0 {
                                    // left
                                    if ControlModule::get_stick_x(module_accessor) > 0.95 {
                                        CONTROLLABLE = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_TURN),
                                            true,
                                        );
                                    }
                                }
                                // Boss Moves
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_SPECIAL,
                                ) {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    MotionModule::set_rate(boss_boma, 1.2);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 1.2,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START),
                                        true,
                                    );
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_GUARD,
                                ) {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIPACCHIN_START),
                                        true,
                                    );
                                }
                                if ControlModule::check_button_on(
                                    module_accessor,
                                    *CONTROL_PAD_BUTTON_ATTACK,
                                ) {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBIPACCHIN_START),
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW
                                    != 0
                                {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    MotionModule::set_rate(boss_boma, 2.5);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 2.5,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBI_BEAM),
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI
                                    != 0
                                {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    MotionModule::set_rate(boss_boma, 1.3);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 2.0,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_IRON_BALL_START),
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S
                                    != 0
                                {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    MotionModule::set_rate(boss_boma, 1.3);
                                    smash::app::lua_bind::ItemMotionAnimcmdModuleImpl::set_fix_rate(
                                        boss_boma, 1.3,
                                    );
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_CHAKRAM_START),
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                    != 0
                                {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOLD),
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                    != 0
                                {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_DRILL_START),
                                        true,
                                    );
                                }
                                if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                    & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                    != 0
                                {
                                    CONTROLLABLE = false;
                                    CONTROLLER_X = 0.0;
                                    CONTROLLER_Y = 0.0;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_HIPPATAKU_HOLD),
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    if !sv_information::is_ready_go() && !runs_native_ai(fighter_manager, ENTRY_ID) {
                        lock_player_world_masterhand_countdown(boss_boma);
                    }
                }
            }
        }
    }
}

pub unsafe fn frame(fighter: &mut L2CFighterCommon) {
    if crate::should_quarantine_boss_frame(fighter.module_accessor) {
        return;
    }
    once_per_fighter_frame(fighter);
}

#[cfg(test)]
mod tests {
    use super::{take_pending_entry_anchor, wol_masterhand_entry_anchor};
    use smash::{lib::lua_const::*, phx::Vector4f};

    #[test]
    fn wol_flight_tracks_partial_tilt_and_reversal_without_overshoot() {
        for sign in [1.0, -1.0] {
            let mut speed = 0.0;
            for (stick, target) in [
                (sign, 2.0 * sign),
                (0.25 * sign, 0.5 * sign),
                (-sign, -2.0 * sign),
                (0.0, 0.0),
            ] {
                for _ in 0..120 {
                    let next = super::smoothed_control_axis(speed, stick);
                    assert!((speed.min(target)..=speed.max(target)).contains(&next));
                    speed = next;
                }
                assert_eq!(speed, target);
            }
        }
    }

    #[test]
    fn wol_statuses_map_to_master_hand_only_on_its_item() {
        let beam = *ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBI_BEAM;
        assert_eq!(super::map_wol_status(beam, false), beam);
        assert_eq!(
            super::map_wol_status(beam, true),
            *ITEM_MASTERHAND_STATUS_KIND_YUBI_BEAM
        );
        assert_eq!(
            super::map_wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT, true),
            *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT
        );
        assert_eq!(
            super::map_wol_status(*ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_MOVE, true),
            -1
        );
    }

    #[test]
    fn wol_tracking_rejects_other_items_and_non_item_objects() {
        for kind in [*ITEM_KIND_MASTERHAND, *ITEM_KIND_PLAYABLE_MASTERHAND] {
            assert!(super::is_world_masterhand_item(
                *BATTLE_OBJECT_CATEGORY_ITEM,
                kind
            ));
            assert!(!super::is_world_masterhand_item(
                *BATTLE_OBJECT_CATEGORY_FIGHTER,
                kind
            ));
        }
        assert!(!super::is_world_masterhand_item(
            *BATTLE_OBJECT_CATEGORY_ITEM,
            *ITEM_KIND_CRAZYHAND
        ));
        assert!(!super::is_world_masterhand_item(
            *BATTLE_OBJECT_CATEGORY_ITEM,
            *ITEM_KIND_BEAMSWORD
        ));
    }

    #[test]
    fn entry_anchor_uses_half_the_upper_center_height_of_a_camera_rectangle() {
        let (x, y) = wol_masterhand_entry_anchor(-240.0, 240.0, 180.0, -140.0).unwrap();
        assert_eq!(x, 0.0);
        assert_eq!(y, 40.0);
    }

    #[test]
    fn entry_anchor_halves_the_legacy_symmetric_dead_range_height() {
        let (x, y) = wol_masterhand_entry_anchor(240.0, 180.0, 0.0, 0.0).unwrap();
        assert_eq!(x, 0.0);
        assert_eq!(y, 40.0);
    }

    #[test]
    fn entry_anchor_rejects_unloaded_and_non_finite_bounds() {
        assert_eq!(wol_masterhand_entry_anchor(0.0, 0.0, 0.0, 0.0), None);
        assert_eq!(wol_masterhand_entry_anchor(0.0, 0.0, 200.0, -130.0), None);
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for component in 0..4 {
                let mut range = [-240.0, 240.0, 200.0, -130.0];
                range[component] = invalid;
                assert_eq!(
                    wol_masterhand_entry_anchor(range[0], range[1], range[2], range[3]),
                    None
                );
            }
        }
    }

    #[test]
    fn cold_and_warm_entries_finalize_once_after_native_initialization() {
        let valid = Vector4f {
            x: -240.0,
            y: 240.0,
            z: 200.0,
            w: -130.0,
        };
        let unloaded = Vector4f {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        };
        let wait = *ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT;
        for first_range in [unloaded, valid] {
            let mut pending = true;
            for (host, boss, changing, range) in [
                (
                    *FIGHTER_STATUS_KIND_DEMO,
                    *ITEM_STATUS_KIND_HAVE,
                    false,
                    first_range,
                ),
                (*FIGHTER_STATUS_KIND_DEMO, wait, false, valid),
                (*FIGHTER_STATUS_KIND_ENTRY, wait, false, valid),
                (*FIGHTER_STATUS_KIND_STANDBY, wait, false, valid),
                (*FIGHTER_STATUS_KIND_WAIT, wait, true, valid),
                (*FIGHTER_STATUS_KIND_WAIT, wait, false, unloaded),
            ] {
                assert_eq!(
                    take_pending_entry_anchor(&mut pending, host, boss, changing, range),
                    None
                );
                assert!(pending);
            }
            assert_eq!(
                take_pending_entry_anchor(
                    &mut pending,
                    *FIGHTER_STATUS_KIND_FALL,
                    wait,
                    false,
                    valid
                ),
                Some((0.0, 50.0))
            );
            assert!(!pending);
            // Movement during the countdown and after GO must not re-arm placement.
            for _ in 0..120 {
                assert_eq!(
                    take_pending_entry_anchor(
                        &mut pending,
                        *FIGHTER_STATUS_KIND_FALL,
                        wait,
                        false,
                        valid
                    ),
                    None
                );
            }
        }
    }
}
