use crate::boss_helpers;
use crate::boss_runtime::{self, BossCommonRuntime, CommonRuntimeSyncGuard};
use crate::config::CONFIG;
use crate::selection;
use smash::app::lua_bind;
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
static mut IS_ANGRY: [bool; 8] = [false; 8];
static mut ENTRY_ID: usize = 0;
static mut BOSS_ID: [u32; 8] = [0; 8];
static mut DEAD: bool = false;
static mut MOVING: [bool; 8] = [false; 8];
static mut JUMP_START: bool = false;
static mut RESULT_SPAWNED: bool = false;
static mut STOP: bool = false;
static mut FRESH_CONTROL: bool = false;
static mut EXISTS_PUBLIC: bool = false;
static mut INITIAL_Y_POS: [f32; 8] = [0.0; 8];
// Preview-only diagnostic state. A changed held-item ID or an attachment loss
// emits one snapshot so stage 0x139 can be compared with the stage-0x135
// Galleom attachment probe without per-frame logging.
static mut WOL_PREVIEW_ATTACHMENT_SIGNATURE: [u64; 8] = [0; 8];

extern "C" {
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10dead_rangeEP9lua_State"]
    pub fn dead_range(lua_state: u64) -> smash::phx::Vector4f;
}

pub unsafe fn check_status() -> bool {
    EXISTS_PUBLIC || boss_runtime::any_exists_public(&raw const boss_runtime::GALLEOM_RUNTIME)
}

#[inline(always)]
unsafe fn load_galleom_runtime(slot: *mut BossCommonRuntime) {
    if slot.is_null() {
        return;
    }
    CONTROLLABLE = (*slot).controllable;
    STOP = (*slot).stop;
    DEAD = (*slot).dead;
    JUMP_START = (*slot).jump_start;
    RESULT_SPAWNED = (*slot).result_spawned;
    FRESH_CONTROL = (*slot).fresh_control;
    EXISTS_PUBLIC = (*slot).exists_public;
}

#[inline(always)]
unsafe fn store_galleom_runtime(slot: *mut BossCommonRuntime) {
    if slot.is_null() {
        return;
    }
    (*slot).controllable = CONTROLLABLE;
    (*slot).stop = STOP;
    (*slot).dead = DEAD;
    (*slot).jump_start = JUMP_START;
    (*slot).result_spawned = RESULT_SPAWNED;
    (*slot).fresh_control = FRESH_CONTROL;
    (*slot).exists_public = EXISTS_PUBLIC;
    (*slot).controller_x = 0.0;
    (*slot).controller_y = 0.0;
}

pub(super) unsafe fn hud_cap(entry: usize, options: &crate::config::Options) -> Option<f32> {
    crate::boss_hud::tracked_cap(&raw const BOSS_ID, entry, *ITEM_KIND_GALLEOM, crate::party::hp(entry, options.galleom_hp()))
}

pub unsafe fn reset_match_state(entry_id: usize) {
    let entry = boss_runtime::sanitize_entry_id(entry_id);
    CONTROLLABLE = true;
    IS_ANGRY[entry] = false;
    ENTRY_ID = entry;
    BOSS_ID[entry] = 0;
    DEAD = false;
    MOVING[entry] = false;
    JUMP_START = false;
    RESULT_SPAWNED = false;
    STOP = false;
    FRESH_CONTROL = false;
    EXISTS_PUBLIC = false;
    INITIAL_Y_POS[entry] = 0.0;
    *(core::ptr::addr_of_mut!(WOL_PREVIEW_ATTACHMENT_SIGNATURE) as *mut u64).add(entry) = 0;
}

#[inline(always)]
unsafe fn log_wol_preview_attachment_once(
    module_accessor: *mut BattleObjectModuleAccessor,
    stage_id: i32,
    entry: usize,
) {
    if !crate::debug::enabled() || module_accessor.is_null() || entry >= 8 {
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
        "[PB][GalleomWolAttachment] stage=0x{:x} entry={} slot0_held={} presentation_object_id=0x{:x} object_active={} kind={} boss_position=({:.3},{:.3},{:.3}) boss_rotation=({:.1},{:.1},{:.1}) boss_lr={:.3} boss_status={} host_position=({:.3},{:.3},{:.3}) host_posture_rotation=({:.1},{:.1},{:.1}) host_root_recipe=(-270.0,180.0,-90.0) host_scale={:.4} forced_boss_position_write=false",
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
        PostureModule::rot_x(module_accessor, 0),
        PostureModule::rot_y(module_accessor, 0),
        PostureModule::rot_z(module_accessor, 0),
        ModelModule::scale(module_accessor),
    );
}

#[inline(always)]
unsafe fn restore_galleom_after_item_wipe(
    module_accessor: *mut BattleObjectModuleAccessor,
) -> Option<()> {
    if module_accessor.is_null() || !sv_information::is_ready_go() || DEAD {
        return Some(());
    }
    let fighter_manager = boss_helpers::fighter_manager();
    if !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager) {
        return Some(());
    }

    let entry = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
    ENTRY_ID = entry;
    let tracked_id = BOSS_ID[entry];
    if tracked_id != 0 && sv_battle_object::is_active(tracked_id) {
        return Some(());
    }
    if let Some((_, held_id, _)) =
        boss_helpers::held_item_by_kind(module_accessor, &[*ITEM_KIND_GALLEOM])
    {
        BOSS_ID[entry] = held_id;
        return Some(());
    }

    ItemModule::remove_all(module_accessor);
    EXISTS_PUBLIC = true;
    RESULT_SPAWNED = false;
    STOP = false;
    let boss_boma =
        boss_helpers::acquire_boss_item(module_accessor, &raw mut BOSS_ID, *ITEM_KIND_GALLEOM)?;
    let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
    WorkModule::set_float(
        boss_boma,
        get_boss_intensity,
        *ITEM_INSTANCE_WORK_FLOAT_LEVEL,
    );
    WorkModule::set_float(boss_boma, 1.0, *ITEM_INSTANCE_WORK_FLOAT_STRENGTH);
    WorkModule::set_int(
        boss_boma,
        *ITEM_TRAIT_FLAG_BOSS,
        *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
    );
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
    ModelModule::set_scale(module_accessor, 0.0001);
    let boss_pos = Vector3f {
        x: PostureModule::pos_x(module_accessor),
        y: PostureModule::pos_y(module_accessor),
        z: PostureModule::pos_z(module_accessor),
    };
    PostureModule::set_pos(boss_boma, &boss_pos);
    StatusModule::change_status_request_from_script(boss_boma, *ITEM_STATUS_KIND_WAIT, true);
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
        "[PB][Recover] entry {}: restored Galleom after item wipe",
        entry
    );
    Some(())
}

extern "C" fn once_per_fighter_frame(fighter: &mut L2CFighterCommon) {
    unsafe {
        let lua_state = fighter.lua_state_agent;
        let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
        let fighter_kind = smash::app::utility::get_kind(module_accessor);
        if fighter_kind == *FIGHTER_KIND_MARIO {
            ENTRY_ID = boss_runtime::sanitize_entry_id(boss_helpers::entry_id(module_accessor));
            let _runtime_guard = CommonRuntimeSyncGuard::new(
                boss_runtime::slot_ptr(&raw mut boss_runtime::GALLEOM_RUNTIME, ENTRY_ID),
                load_galleom_runtime,
                store_galleom_runtime,
            );
            let fighter_manager = boss_helpers::fighter_manager();

            let selected_via_slot =
                selection::is_selected_css_boss(module_accessor, *ITEM_KIND_GALLEOM);
            if selected_via_slot {
                boss_helpers::clear_hidden_host_effects(module_accessor);
                let stage_id = smash::app::stage::get_stage_id();
                if boss_helpers::is_boss_preview_stage(stage_id) {
                    let lua_state = fighter.lua_state_agent;
                    let module_accessor =
                        smash::app::sv_system::battle_object_module_accessor(lua_state);
                    if ModelModule::scale(module_accessor) != 0.0001
                        || !ItemModule::is_have_item(module_accessor, 0)
                        || boss_helpers::needs_wol_preview_item(module_accessor, *ITEM_KIND_GALLEOM)
                    {
                        ItemModule::remove_all(module_accessor);
                        ModelModule::set_scale(module_accessor, 0.0001);
                        let Some(boss_boma) = boss_helpers::acquire_boss_item(
                            module_accessor,
                            &raw mut BOSS_ID,
                            *ITEM_KIND_GALLEOM,
                        ) else {
                            return;
                        };
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::apply_classic_staffroll_item(
                                boss_boma, "galleom",
                            );
                        } else {
                            ModelModule::set_scale(boss_boma, 0.04);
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
                    }
                    if ModelModule::scale(module_accessor) == 0.0001 {
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::maintain_classic_staffroll_look(
                                module_accessor,
                                "galleom",
                            );
                        } else {
                            MotionModule::change_motion(
                                module_accessor,
                                smash::phx::Hash40::new("none"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                            ModelModule::set_joint_rotate(
                                module_accessor,
                                smash::phx::Hash40::new("root"),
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
                    log_wol_preview_attachment_once(module_accessor, stage_id, ENTRY_ID);
                } else if !boss_helpers::is_boss_passthrough_stage(stage_id) {
                    if restore_galleom_after_item_wipe(module_accessor).is_none() {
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
                        MOVING[ENTRY_ID] = false;
                        IS_ANGRY[ENTRY_ID] = false;
                        FRESH_CONTROL = false;
                        let lua_state = fighter.lua_state_agent;
                        let module_accessor =
                            smash::app::sv_system::battle_object_module_accessor(lua_state);
                        ENTRY_ID = WorkModule::get_int(
                            module_accessor,
                            *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID,
                        ) as usize;
                        let needs_entry_init = boss_helpers::needs_hidden_host_entry_init(
                            module_accessor,
                            &raw const BOSS_ID,
                            ENTRY_ID,
                        );
                        if needs_entry_init {
                            EXISTS_PUBLIC = true;
                            RESULT_SPAWNED = false;
                            let Some(boss_boma) = boss_helpers::acquire_boss_item(
                                module_accessor,
                                &raw mut BOSS_ID,
                                *ITEM_KIND_GALLEOM,
                            ) else {
                                return;
                            };

                            let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                            WorkModule::set_float(
                                boss_boma,
                                get_boss_intensity,
                                *ITEM_INSTANCE_WORK_FLOAT_LEVEL,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                1.0,
                                *ITEM_INSTANCE_WORK_FLOAT_STRENGTH,
                            );
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_TRAIT_FLAG_BOSS,
                                *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                999.0,
                                *ITEM_INSTANCE_WORK_FLOAT_HP_MAX,
                            );
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
                            INITIAL_Y_POS[ENTRY_ID] = PostureModule::pos_y(module_accessor);
                            ModelModule::set_scale(module_accessor, 0.0001);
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
                        && !STOP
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
                        && STOP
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
                            DEAD = false;
                            CONTROLLABLE = true;
                            JUMP_START = false;
                            STOP = false;
                            MOVING[ENTRY_ID] = false;
                            IS_ANGRY[ENTRY_ID] = false;
                            FRESH_CONTROL = false;
                            let lua_state = fighter.lua_state_agent;
                            let module_accessor =
                                smash::app::sv_system::battle_object_module_accessor(lua_state);
                            ENTRY_ID = WorkModule::get_int(
                                module_accessor,
                                *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID,
                            ) as usize;
                            EXISTS_PUBLIC = true;
                            RESULT_SPAWNED = false;
                            let Some(boss_boma) = boss_helpers::acquire_boss_item(
                                module_accessor,
                                &raw mut BOSS_ID,
                                *ITEM_KIND_GALLEOM,
                            ) else {
                                return;
                            };

                            let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                            WorkModule::set_float(
                                boss_boma,
                                get_boss_intensity,
                                *ITEM_INSTANCE_WORK_FLOAT_LEVEL,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                1.0,
                                *ITEM_INSTANCE_WORK_FLOAT_STRENGTH,
                            );
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_TRAIT_FLAG_BOSS,
                                *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                999.0,
                                *ITEM_INSTANCE_WORK_FLOAT_HP_MAX,
                            );
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
                            ModelModule::set_scale(module_accessor, 0.0001);
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_STATUS_KIND_FOR_BOSS_START,
                                true,
                            );

                            let x = PostureModule::pos_x(module_accessor);
                            let y = INITIAL_Y_POS[ENTRY_ID];
                            let z = PostureModule::pos_z(module_accessor);
                            let module_pos = Vector3f { x: x, y: y, z: z };
                            PostureModule::set_pos(boss_boma, &module_pos);
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == false
                            {
                                CONTROLLABLE = true;
                            }
                        }
                    }

                    // Flags and new damage stuff

                    if sv_information::is_ready_go()
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        if WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP) != 999.0 {
                            let sub_hp = 999.0
                                - WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP);
                            DamageModule::add_damage(module_accessor, sub_hp, 0);
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
                        }
                        if CONTROLLABLE {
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
                        JostleModule::set_status(module_accessor, false);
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

                    //STUBS AI

                    if sv_information::is_ready_go()
                        && !DEAD
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID[boss_helpers::entry_id(module_accessor)],
                            );
                            crate::aim::tick(ENTRY_ID, fighter.lua_state_agent, module_accessor, boss_boma, true);
                            if CONTROLLABLE == true {
                                if MotionModule::motion_kind(boss_boma) != smash::hash40("wait")
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_WAIT
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_GALLEOM_STATUS_KIND_ANGER
                                {
                                    if StatusModule::status_kind(module_accessor)
                                        != *ITEM_GALLEOM_STATUS_KIND_WALK_FRONT
                                        || StatusModule::status_kind(module_accessor)
                                            != *ITEM_GALLEOM_STATUS_KIND_WALK_BACK
                                    {
                                        if MOVING[ENTRY_ID] == false {
                                            if FRESH_CONTROL {
                                                StatusModule::change_status_request_from_script(
                                                    boss_boma,
                                                    *ITEM_STATUS_KIND_WAIT,
                                                    true,
                                                );
                                                FRESH_CONTROL = false;
                                            }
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
                                    }
                                }
                            }
                            if CONTROLLABLE == false {
                                if MotionModule::motion_kind(boss_boma) == smash::hash40("wait") {
                                    CONTROLLABLE = true;
                                }
                            }
                        }
                    }

                    // SET FIGHTER LOOP

                    if sv_information::is_ready_go() == true && !DEAD {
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
                        if sv_information::is_ready_go() == true {
                            // SET POS AND STOPS OUT OF BOUNDS
                            if ModelModule::scale(module_accessor) == 0.0001
                                && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                            {
                                let boss_boma = sv_battle_object::module_accessor(
                                    BOSS_ID[boss_helpers::entry_id(module_accessor)],
                                );
                                let x = PostureModule::pos_x(boss_boma);
                                let y = PostureModule::pos_y(boss_boma);
                                let z = PostureModule::pos_z(boss_boma);
                                let boss_pos = Vector3f {
                                    x: x,
                                    y: y + 20.0,
                                    z: z,
                                };
                                if !CONTROLLABLE
                                    || boss_helpers::is_operation_cpu_entry(
                                        fighter_manager,
                                        ENTRY_ID,
                                    ) == true
                                {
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
                                        if PostureModule::pos_x(boss_boma)
                                            >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                        {
                                            let boss_x_pos_1 = Vector3f {
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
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
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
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
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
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
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                        }
                                        if PostureModule::pos_y(boss_boma)
                                            <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0
                                        {
                                            let boss_y_pos_2 = Vector3f {
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
                                                    + 160.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        }
                                    } else if PostureModule::pos_x(boss_boma)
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
                                        if PostureModule::pos_y(boss_boma)
                                            >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                        {
                                            let boss_y_pos_1 = Vector3f {
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_y_pos_1);
                                        }
                                        if PostureModule::pos_y(boss_boma)
                                            <= (dead_range(fighter.lua_state_agent).y.abs() * -1.0)
                                                + 160.0
                                        {
                                            let boss_y_pos_2 = Vector3f {
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
                                                    + 160.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        }
                                        if PostureModule::pos_x(boss_boma)
                                            >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                        {
                                            let boss_x_pos_1 = Vector3f {
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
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
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
                                                    + 160.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                        }
                                        if PostureModule::pos_x(boss_boma)
                                            >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                        {
                                            let boss_x_pos_1 = Vector3f {
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_x_pos_1);
                                        }
                                        if PostureModule::pos_x(boss_boma)
                                            <= (dead_range(fighter.lua_state_agent).x.abs() * -1.0)
                                                + 100.0
                                        {
                                            let boss_x_pos_2 = Vector3f {
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                        }
                                    } else {
                                        PostureModule::set_pos(module_accessor, &boss_pos);
                                    }
                                } else {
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
                                        if PostureModule::pos_x(boss_boma)
                                            >= dead_range(fighter.lua_state_agent).x.abs() - 100.0
                                        {
                                            let boss_x_pos_1 = Vector3f {
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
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
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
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
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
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
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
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
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
                                                    + 160.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_y_pos_2);
                                            PostureModule::set_pos(boss_boma, &boss_y_pos_2);
                                        }
                                    } else if PostureModule::pos_x(boss_boma)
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
                                        if PostureModule::pos_y(boss_boma)
                                            >= dead_range(fighter.lua_state_agent).y.abs() - 100.0
                                        {
                                            let boss_y_pos_1 = Vector3f {
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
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
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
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
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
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
                                                y: (dead_range(fighter.lua_state_agent).y.abs()
                                                    * -1.0)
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
                                                x: dead_range(fighter.lua_state_agent).x.abs()
                                                    - 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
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
                                                x: (dead_range(fighter.lua_state_agent).x.abs()
                                                    * -1.0)
                                                    + 100.0,
                                                y: dead_range(fighter.lua_state_agent).y.abs()
                                                    - 100.0,
                                                z: z,
                                            };
                                            PostureModule::set_pos(module_accessor, &boss_x_pos_2);
                                            PostureModule::set_pos(boss_boma, &boss_x_pos_2);
                                        }
                                    } else {
                                        PostureModule::set_pos(module_accessor, &boss_pos);
                                    }
                                }
                            }
                        }
                    }

                    if DEAD == false {
                        // SET POS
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
                                        DEAD = true;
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

                    //DAMAGE MODULES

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

                    if sv_information::is_ready_go() == true {
                        if FighterUtil::is_hp_mode(module_accessor) == false {
                            let hp = crate::party::hp(ENTRY_ID, CONFIG.options.galleom_hp());
                            if DamageModule::damage(module_accessor, 0) >= hp {
                                if !DEAD {
                                    CONTROLLABLE = false;
                                    DEAD = true;
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_STATUS_KIND_DEAD,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    //DEATH CHECK

                    if sv_information::is_ready_go() == true {
                        if DEAD == true {
                            if STOP == false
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
                            if MotionModule::frame(boss_boma) > 150.0 {
                                HitModule::set_whole(
                                    module_accessor,
                                    smash::app::HitStatus(*HIT_STATUS_OFF),
                                    0,
                                );
                                let boss_boma = sv_battle_object::module_accessor(
                                    BOSS_ID[boss_helpers::entry_id(module_accessor)],
                                );
                                HitModule::set_whole(
                                    boss_boma,
                                    smash::app::HitStatus(*HIT_STATUS_OFF),
                                    0,
                                );
                                ItemModule::remove_all(module_accessor);
                                if STOP == false && CONFIG.options.boss_respawn.unwrap_or(false) {
                                    StatusModule::change_status_request_from_script(
                                        module_accessor,
                                        *FIGHTER_STATUS_KIND_DEAD,
                                        true,
                                    );
                                    STOP = true;
                                }
                                if STOP == false && !CONFIG.options.boss_respawn.unwrap_or(false) {
                                    boss_helpers::request_hidden_host_stock_drain(
                                        module_accessor,
                                        fighter_manager,
                                        ENTRY_ID,
                                        &raw mut STOP,
                                    );
                                }
                            }
                        }
                    }

                    if DEAD == true {
                        if sv_information::is_ready_go() == true {
                            if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_DEAD {
                                if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_STANDBY
                                {
                                    if MotionModule::frame(boss_boma) == 0.0 {
                                        smash_script::macros::CAM_ZOOM_IN_arg5(
                                            fighter, 0.0, 0.0, 7.0, 0.0, 0.0,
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
                                        EXISTS_PUBLIC = false;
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

                    let fighter_manager = boss_helpers::fighter_manager();
                    // FIXES SPAWN

                    if DEAD == false {
                        if sv_information::is_ready_go() {
                            if JUMP_START == false {
                                JUMP_START = true;
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == true
                                {
                                    if CONTROLLABLE == true {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_WALK_FRONT,
                                            true,
                                        );
                                        CONTROLLABLE = false;
                                        FRESH_CONTROL = false;
                                    }
                                }
                            }
                        }
                    }

                    let rage_hp = crate::party::rage(ENTRY_ID, CONFIG.options.galleom_rage_hp.unwrap_or(385.0), CONFIG.options.galleom_hp());
                    if DamageModule::damage(module_accessor, 0) >= rage_hp
                        && !DEAD
                        && sv_information::is_ready_go()
                    {
                        if IS_ANGRY[ENTRY_ID] == false {
                            CONTROLLABLE = false;
                            IS_ANGRY[ENTRY_ID] = true;
                            DamageModule::add_damage(module_accessor, 1.0, 0);
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_GALLEOM_STATUS_KIND_ANGER,
                                true,
                            );
                        }
                    }

                    if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false {
                        if MotionModule::motion_kind(boss_boma) == smash::hash40("wait") {
                            CONTROLLABLE = true;
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_GALLEOM_STATUS_KIND_ANGER {
                            CONTROLLABLE = false;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 1.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_WAIT {
                            CONTROLLABLE = true;
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_GALLEOM_STATUS_KIND_WAIT {
                            CONTROLLABLE = true;
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_NONE {
                            CONTROLLABLE = true;
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_STANDBY {
                            CONTROLLABLE = false;
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_HAMMER_KNUCKLE
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_SHOOT_END
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_RUSH_RETURN_TRANSFORM
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_GRAB_MISS
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_GRAB_CRUSH
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_GALLEOM_STATUS_KIND_MISSILE
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_GRAB_CRUSH_MISS
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_GALLEOM_STATUS_KIND_TURN
                            && !DEAD
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_GALLEOM_STATUS_KIND_WALK_FRONT,
                                    true,
                                );
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_UPPERCUT
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_DOUBLE_LARIAT_MAIN
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_RUSH_FALL_RETURN_TRANSFORM
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_LARGE_JUMP_LANDING
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_FALL_DOWN
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_DOUBLE_ARM_PRESS
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_STEP_CRUSH
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_WALK_BACK
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                MOVING[ENTRY_ID] = false;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_GALLEOM_STATUS_KIND_WALK_FRONT
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 5.0
                            {
                                CONTROLLABLE = true;
                                MOVING[ENTRY_ID] = false;
                                FRESH_CONTROL = true;
                            }
                        }

                        // Final Smash: a claimed Smash Ball turns B into Missiles, Double Arm Press, Double Lariat.
                        if crate::final_smash::tick(
                            fighter,
                            ENTRY_ID,
                            module_accessor,
                            boss_boma,
                            CONTROLLABLE,
                            !DEAD,
                            &[
                                *ITEM_GALLEOM_STATUS_KIND_MISSILE,
                                *ITEM_GALLEOM_STATUS_KIND_DOUBLE_ARM_PRESS,
                                *ITEM_GALLEOM_STATUS_KIND_DOUBLE_LARIAT_SQUAT,
                            ],
                        ) {
                            CONTROLLABLE = false;
                        }
                        if CONTROLLABLE == true {
                            if DEAD == false {
                                if sv_information::is_ready_go() == true {
                                    if StatusModule::status_kind(boss_boma)
                                        != *ITEM_GALLEOM_STATUS_KIND_WALK_BACK
                                        && StatusModule::status_kind(boss_boma)
                                            != *ITEM_GALLEOM_STATUS_KIND_WALK_FRONT
                                    {
                                        if MOVING[ENTRY_ID] == false {
                                            if lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                                                // right
                                                if ControlModule::get_stick_x(module_accessor)
                                                    < -0.5
                                                {
                                                    MOVING[ENTRY_ID] = true;
                                                    StatusModule::change_status_request_from_script(
                                                        boss_boma,
                                                        *ITEM_GALLEOM_STATUS_KIND_WALK_BACK,
                                                        true,
                                                    );
                                                }
                                                if ControlModule::get_stick_x(module_accessor) > 0.5
                                                {
                                                    MOVING[ENTRY_ID] = true;
                                                    StatusModule::change_status_request_from_script(
                                                        boss_boma,
                                                        *ITEM_GALLEOM_STATUS_KIND_WALK_FRONT,
                                                        true,
                                                    );
                                                }
                                            }
                                            if lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                                                // left
                                                if ControlModule::get_stick_x(module_accessor) > 0.5
                                                {
                                                    MOVING[ENTRY_ID] = true;
                                                    StatusModule::change_status_request_from_script(
                                                        boss_boma,
                                                        *ITEM_GALLEOM_STATUS_KIND_WALK_BACK,
                                                        true,
                                                    );
                                                }
                                                if ControlModule::get_stick_x(module_accessor)
                                                    < -0.5
                                                {
                                                    MOVING[ENTRY_ID] = true;
                                                    StatusModule::change_status_request_from_script(
                                                        boss_boma,
                                                        *ITEM_GALLEOM_STATUS_KIND_WALK_FRONT,
                                                        true,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    //Boss Moves
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_JUMP,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_RUSH_FALL_TRANSFORM,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_SPECIAL,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_SHOOT_START,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_GUARD,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_TURN,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_ATTACK,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_UPPERCUT,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW
                                        != 0
                                    {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_GRAB,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI
                                        != 0
                                    {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_RUSH_TRANSFORM,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S
                                        != 0
                                    {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_TURN_GRAB,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                        != 0
                                    {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_DOUBLE_LARIAT_SQUAT,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                        != 0
                                    {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_HAMMER_KNUCKLE,
                                            true,
                                        );
                                    }
                                    if ControlModule::get_command_flag_cat(
                                        fighter.module_accessor,
                                        0,
                                    ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                        != 0
                                    {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_LARGE_JUMP_SQUAT,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_LW,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_FALL_DOWN,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_HI,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_DOUBLE_ARM_PRESS,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_S_L,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_STEP_CRUSH,
                                            true,
                                        );
                                    }
                                    if ControlModule::check_button_on(
                                        module_accessor,
                                        *CONTROL_PAD_BUTTON_APPEAL_S_R,
                                    ) {
                                        CONTROLLABLE = false;
                                        MOVING[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_GALLEOM_STATUS_KIND_MISSILE,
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
}

pub unsafe fn frame(fighter: &mut L2CFighterCommon) {
    if crate::should_quarantine_boss_frame(fighter.module_accessor) {
        return;
    }
    once_per_fighter_frame(fighter);
}
