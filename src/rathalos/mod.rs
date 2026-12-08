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
use smash::phx::Vector3f;
use std::u32;

static mut CONTROLLABLE: bool = true;
static mut GROUNDED: [bool; 8] = [true; 8];
static mut ENTRY_ID: usize = 0;
static mut BOSS_ID: [u32; 8] = [0; 8];
static mut DEAD: bool = false;
static mut JUMP_START: bool = false;
static mut RESULT_SPAWNED: bool = false;
static mut STOP: bool = false;
static mut FRESH_CONTROL: bool = false;
static mut EXISTS_PUBLIC: bool = false;
static mut INITIAL_Y_POS: [f32; 8] = [0.0; 8];

extern "C" {
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10dead_rangeEP9lua_State"]
    pub fn dead_range(lua_state: u64) -> smash::phx::Vector4f;
}

pub unsafe fn check_status() -> bool {
    EXISTS_PUBLIC || boss_runtime::any_exists_public(&raw const boss_runtime::RATHALOS_RUNTIME)
}

#[inline(always)]
unsafe fn load_rathalos_runtime(slot: *mut BossCommonRuntime) {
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
unsafe fn store_rathalos_runtime(slot: *mut BossCommonRuntime) {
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
    crate::boss_hud::tracked_cap(&raw const BOSS_ID, entry, *ITEM_KIND_LIOLEUSBOSS, crate::party::hp(entry, options.rathalos_hp()))
}

pub unsafe fn reset_match_state(entry_id: usize) {
    let entry = boss_runtime::sanitize_entry_id(entry_id);
    CONTROLLABLE = true;
    GROUNDED[entry] = true;
    ENTRY_ID = entry;
    BOSS_ID[entry] = 0;
    DEAD = false;
    JUMP_START = false;
    RESULT_SPAWNED = false;
    STOP = false;
    FRESH_CONTROL = false;
    EXISTS_PUBLIC = false;
    INITIAL_Y_POS[entry] = 0.0;
}

#[inline(always)]
unsafe fn preview_item_slot_snapshot(
    module_accessor: *mut BattleObjectModuleAccessor,
) -> ([u32; 4], [i32; 4]) {
    let mut item_ids = [0; 4];
    let mut item_kinds = [-1; 4];
    if module_accessor.is_null() {
        return (item_ids, item_kinds);
    }

    for slot in 0..4 {
        if !ItemModule::is_have_item(module_accessor, slot) {
            continue;
        }
        let item_id = ItemModule::get_have_item_id(module_accessor, slot) as u32;
        item_ids[slot as usize] = item_id;
        if item_id == 0 || !sv_battle_object::is_active(item_id) {
            continue;
        }
        let item_boma = sv_battle_object::module_accessor(item_id);
        if !item_boma.is_null() {
            item_kinds[slot as usize] = smash::app::utility::get_kind(&mut *item_boma);
        }
    }

    (item_ids, item_kinds)
}

#[inline(always)]
unsafe fn restore_rathalos_after_item_wipe(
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
        boss_helpers::held_item_by_kind(module_accessor, &[*ITEM_KIND_LIOLEUSBOSS])
    {
        BOSS_ID[entry] = held_id;
        return Some(());
    }

    ItemModule::remove_all(module_accessor);
    EXISTS_PUBLIC = true;
    RESULT_SPAWNED = false;
    STOP = false;
    let boss_boma =
        boss_helpers::acquire_boss_item(module_accessor, &raw mut BOSS_ID, *ITEM_KIND_LIOLEUSBOSS)?;
    let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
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
    ModelModule::set_scale(module_accessor, 0.0001);
    let boss_pos = Vector3f {
        x: PostureModule::pos_x(module_accessor),
        y: PostureModule::pos_y(module_accessor),
        z: PostureModule::pos_z(module_accessor),
    };
    PostureModule::set_pos(boss_boma, &boss_pos);
    if GROUNDED[ENTRY_ID] {
        StatusModule::change_status_request_from_script(
            boss_boma,
            *ITEM_LIOLEUSBOSS_STATUS_KIND_WAIT,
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
    } else {
        StatusModule::change_status_request_from_script(
            boss_boma,
            *ITEM_LIOLEUSBOSS_STATUS_KIND_WAIT_AIR,
            true,
        );
        MotionModule::change_motion(
            boss_boma,
            smash::phx::Hash40::new("hovering"),
            0.0,
            1.0,
            false,
            0.0,
            false,
            false,
        );
    }
    crate::boss_log!(
        "[PB][Recover] entry {}: restored Rathalos after item wipe",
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
                boss_runtime::slot_ptr(&raw mut boss_runtime::RATHALOS_RUNTIME, ENTRY_ID),
                load_rathalos_runtime,
                store_rathalos_runtime,
            );
            let fighter_manager = boss_helpers::fighter_manager();

            let selected_via_slot =
                selection::is_selected_css_boss(module_accessor, *ITEM_KIND_LIOLEUSBOSS);
            if selected_via_slot {
                boss_helpers::clear_hidden_host_effects(module_accessor);
                let stage_id = smash::app::stage::get_stage_id();
                if boss_helpers::is_boss_preview_stage(stage_id) {
                    let lua_state = fighter.lua_state_agent;
                    let module_accessor =
                        smash::app::sv_system::battle_object_module_accessor(lua_state);
                    if ModelModule::scale(module_accessor) != 0.0001
                        || !ItemModule::is_have_item(module_accessor, 0)
                        || boss_helpers::needs_wol_preview_item(module_accessor, *ITEM_KIND_LIOLEUSBOSS)
                    {
                        let wol_preview_trace = crate::debug::enabled()
                            && stage_id == boss_helpers::STAGE_ID_BOSS_PREVIEW;
                        let preview_entry = ENTRY_ID;
                        let host_scale_before = ModelModule::scale(module_accessor);
                        let host_status_before = StatusModule::status_kind(module_accessor);
                        let host_motion_before = MotionModule::motion_kind(module_accessor);
                        let (slot_ids_before, slot_kinds_before) = if wol_preview_trace {
                            preview_item_slot_snapshot(module_accessor)
                        } else {
                            ([0; 4], [-1; 4])
                        };
                        ItemModule::remove_all(module_accessor);
                        let (slot_ids_cleared, slot_kinds_cleared) = if wol_preview_trace {
                            preview_item_slot_snapshot(module_accessor)
                        } else {
                            ([0; 4], [-1; 4])
                        };
                        ModelModule::set_scale(module_accessor, 0.0001);
                        if wol_preview_trace {
                            let host_object_id = (*module_accessor).battle_object_id;
                            let host_kind = smash::app::utility::get_kind(&mut *module_accessor);
                            let host_scale_at_have_item = ModelModule::scale(module_accessor);
                            crate::boss_log!(
                                "[PB][RathalosWolAcquire] phase=before_have_item stage=0x{:x} entry={} host_object_id=0x{:x} host_kind={} host_status={} host_scale_before={:.4} host_scale_at_have_item={:.4} host_motion=0x{:x} slot_ids_before={:?} slot_kinds_before={:?} slot_ids_after_clear={:?} slot_kinds_after_clear={:?} requested_kind={} item_have_called=true",
                                stage_id,
                                preview_entry,
                                host_object_id,
                                host_kind,
                                host_status_before,
                                host_scale_before,
                                host_scale_at_have_item,
                                host_motion_before,
                                slot_ids_before,
                                slot_kinds_before,
                                slot_ids_cleared,
                                slot_kinds_cleared,
                                *ITEM_KIND_LIOLEUSBOSS,
                            );
                        }
                        let Some(boss_boma) = boss_helpers::acquire_boss_item(
                            module_accessor,
                            &raw mut BOSS_ID,
                            *ITEM_KIND_LIOLEUSBOSS,
                        ) else {
                            return;
                        };
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::apply_classic_staffroll_item(
                                boss_boma, "rathalos",
                            );
                        } else {
                            ModelModule::set_scale(boss_boma, 0.04);
                            MotionModule::change_motion(
                                boss_boma,
                                smash::phx::Hash40::new("hovering_move"),
                                0.0,
                                1.0,
                                false,
                                0.0,
                                false,
                                false,
                            );
                        }
                        if wol_preview_trace {
                            let (slot_ids_after, slot_kinds_after) =
                                preview_item_slot_snapshot(module_accessor);
                            let acquired_id = BOSS_ID[preview_entry.min(7)];
                            let acquired_active =
                                acquired_id != 0 && sv_battle_object::is_active(acquired_id);
                            let acquired_kind = if acquired_active {
                                let acquired_boma = sv_battle_object::module_accessor(acquired_id);
                                if acquired_boma.is_null() {
                                    -1
                                } else {
                                    smash::app::utility::get_kind(&mut *acquired_boma)
                                }
                            } else {
                                -1
                            };
                            let host_object_id = (*module_accessor).battle_object_id;
                            let host_scale_after = ModelModule::scale(module_accessor);
                            crate::boss_log!(
                                "[PB][RathalosWolAcquire] phase=after_have_item stage=0x{:x} entry={} host_object_id=0x{:x} requested_kind={} slot_ids_immediately_after={:?} slot_kinds_immediately_after={:?} acquired_id=0x{:x} acquired_kind={} acquired_active={} host_scale_after={:.4} boss_status={} boss_motion=0x{:x}",
                                stage_id,
                                preview_entry,
                                host_object_id,
                                *ITEM_KIND_LIOLEUSBOSS,
                                slot_ids_after,
                                slot_kinds_after,
                                acquired_id,
                                acquired_kind,
                                acquired_active,
                                host_scale_after,
                                StatusModule::status_kind(boss_boma),
                                MotionModule::motion_kind(boss_boma),
                            );
                        }
                    }
                    if ModelModule::scale(module_accessor) == 0.0001 {
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::maintain_classic_staffroll_look(
                                module_accessor,
                                "rathalos",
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
                } else if !boss_helpers::is_boss_passthrough_stage(stage_id) {
                    if restore_rathalos_after_item_wipe(module_accessor).is_none() {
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
                        GROUNDED[ENTRY_ID] = true;
                        STOP = false;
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
                                *ITEM_KIND_LIOLEUSBOSS,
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
                            WorkModule::on_flag(boss_boma, *ITEM_INSTANCE_WORK_FLAG_ANGRY);
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_TRAIT_FLAG_BOSS,
                                *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                9999.0,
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
                            GROUNDED[ENTRY_ID] = true;
                            STOP = false;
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
                                *ITEM_KIND_LIOLEUSBOSS,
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
                            WorkModule::on_flag(boss_boma, *ITEM_INSTANCE_WORK_FLAG_ANGRY);
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_TRAIT_FLAG_BOSS,
                                *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                9999.0,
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

                    if sv_information::is_ready_go() == true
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

                    if sv_information::is_ready_go() == true
                        && !DEAD
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                            && DEAD == false
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID[boss_helpers::entry_id(module_accessor)],
                            );
                            crate::aim::tick(ENTRY_ID, fighter.lua_state_agent, module_accessor, boss_boma, true);
                            if CONTROLLABLE == true {
                                if GROUNDED[ENTRY_ID] == true {
                                    if MotionModule::motion_kind(boss_boma) != smash::hash40("wait")
                                        && StatusModule::status_kind(boss_boma)
                                            != *ITEM_LIOLEUSBOSS_STATUS_KIND_WAIT
                                    {
                                        MotionModule::set_rate(boss_boma, 1.0);
                                        if FRESH_CONTROL {
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_LIOLEUSBOSS_STATUS_KIND_WAIT,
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
                                } else {
                                    if ControlModule::get_stick_x(module_accessor) > -0.1
                                        && ControlModule::get_stick_x(module_accessor) < 0.1
                                        && MotionModule::motion_kind(boss_boma)
                                            != smash::hash40("hovering")
                                    {
                                        MotionModule::set_rate(boss_boma, 1.0);
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_LIOLEUSBOSS_STATUS_KIND_DEBUG_CONTROL,
                                            true,
                                        );
                                        MotionModule::change_motion(
                                            boss_boma,
                                            smash::phx::Hash40::new("hovering"),
                                            0.0,
                                            1.0,
                                            false,
                                            0.0,
                                            false,
                                            false,
                                        );
                                    } else if ControlModule::get_stick_x(module_accessor) < -0.1
                                        && MotionModule::motion_kind(boss_boma)
                                            != smash::hash40("hovering_move")
                                        && lua_bind::PostureModule::lr(boss_boma) == -1.0
                                    {
                                        MotionModule::set_rate(boss_boma, 1.0);
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_LIOLEUSBOSS_STATUS_KIND_DEBUG_CONTROL,
                                            true,
                                        );
                                        MotionModule::change_motion(
                                            boss_boma,
                                            smash::phx::Hash40::new("hovering_move"),
                                            0.0,
                                            1.0,
                                            false,
                                            0.0,
                                            false,
                                            false,
                                        );
                                    } else if ControlModule::get_stick_x(module_accessor) > 0.1
                                        && MotionModule::motion_kind(boss_boma)
                                            != smash::hash40("hovering_move")
                                        && lua_bind::PostureModule::lr(boss_boma) == 1.0
                                    {
                                        MotionModule::set_rate(boss_boma, 1.0);
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_LIOLEUSBOSS_STATUS_KIND_DEBUG_CONTROL,
                                            true,
                                        );
                                        MotionModule::change_motion(
                                            boss_boma,
                                            smash::phx::Hash40::new("hovering_move"),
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
                            if CONTROLLABLE == false {
                                if MotionModule::motion_kind(boss_boma) == smash::hash40("wait") {
                                    CONTROLLABLE = true;
                                }
                                if MotionModule::motion_kind(boss_boma) == smash::hash40("hovering")
                                {
                                    CONTROLLABLE = true;
                                }
                            }
                        }
                    }

                    if ModelModule::scale(module_accessor) == 0.0001
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        let boss_boma = sv_battle_object::module_accessor(
                            BOSS_ID[boss_helpers::entry_id(module_accessor)],
                        );
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_ENTRY {
                            MotionModule::set_rate(boss_boma, 2.75);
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
                        // SET POS AND STOPS OUT OF BOUNDS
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
                            if !CONTROLLABLE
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
                        if DEAD == false {
                            if FighterUtil::is_hp_mode(module_accessor) == false {
                                let hp = crate::party::hp(ENTRY_ID, CONFIG.options.rathalos_hp());
                                if DamageModule::damage(module_accessor, 0) >= hp {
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
                            if MotionModule::frame(boss_boma) > 200.0 {
                                HitModule::set_whole(
                                    module_accessor,
                                    smash::app::HitStatus(*HIT_STATUS_OFF),
                                    0,
                                );
                                let boss_boma = sv_battle_object::module_accessor(
                                    BOSS_ID[boss_helpers::entry_id(module_accessor)],
                                );
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_STATUS_KIND_STANDBY,
                                    true,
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

                    let fighter_manager = boss_helpers::fighter_manager();
                    // FIXES SPAWN

                    if DEAD == false {
                        if sv_information::is_ready_go() == true && !DEAD {
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_LOOP
                            {
                                let stunned = !CONFIG.options.full_stun_duration.unwrap_or(false);
                                if stunned {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_END,
                                        true,
                                    );
                                }
                                CONTROLLABLE = false;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_AIR_LOOP
                            {
                                let stunned = !CONFIG.options.full_stun_duration.unwrap_or(false);
                                if stunned {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_AIR_END,
                                        true,
                                    );
                                }
                                CONTROLLABLE = false;
                            }
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_TAIL_CUT_START
                            {
                                if MotionModule::frame(boss_boma)
                                    >= MotionModule::end_frame(boss_boma)
                                {
                                    let stunned =
                                        !CONFIG.options.full_stun_duration.unwrap_or(false);
                                    if stunned {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_TAIL_CUT_END,
                                            true,
                                        );
                                    }
                                    CONTROLLABLE = false;
                                }
                            }
                            if JUMP_START == false {
                                JUMP_START = true;
                                MotionModule::set_rate(boss_boma, 1.0);
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == false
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
                                }
                            }
                        }
                    }
                    if sv_information::is_ready_go() == true && !DEAD {
                        if CONTROLLABLE == true {
                            if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                == true
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_HOWLING,
                                    true,
                                );
                            }
                        }
                    }

                    if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                        && DEAD == false
                    {
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_END
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_AIR_END
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                    }

                    if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                        && DEAD == false
                    {
                        if MotionModule::motion_kind(boss_boma) == smash::hash40("wait") {
                            CONTROLLABLE = true;
                        }
                        if MotionModule::motion_kind(boss_boma) == smash::hash40("hovering") {
                            CONTROLLABLE = true;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_START
                        {
                            CONTROLLABLE = false;
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_NONE {
                            CONTROLLABLE = true;
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_WAIT {
                            CONTROLLABLE = true;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_WAIT_AIR
                        {
                            CONTROLLABLE = true;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_WAIT
                        {
                            CONTROLLABLE = true;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_MOVE_TACKLE_TURN
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_STANDBY {
                            CONTROLLABLE = true;
                            // StatusModule::change_status_request_from_script(boss_boma, *ITEM_STATUS_KIND_WAIT, true);
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_KIZETSU_END
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_HOLE_END
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_MOVE_TACKLE_END
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_GLIDE_END
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL_AIR
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_GLIDE_END2
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_TACKLE_END
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_TAIL_CUT_END
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL3_END
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL3_AIR_END
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_CHARGE_FIREBALL_END
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                // CONTROLLABLE = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_FLY_END
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_GLIDE
                        {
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
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_GLIDE_START
                        {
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
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_LIOLEUSBOSS_STATUS_KIND_FLY
                        {
                            GROUNDED[ENTRY_ID] = false;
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
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_HOWLING_AIR
                        {
                            //Boss Control Stick Movement
                            if ControlModule::get_stick_x(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 0.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_x(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: ControlModule::get_stick_x(module_accessor) * 0.2,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) <= 0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 0.2,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }

                            if ControlModule::get_stick_y(module_accessor) >= -0.001 {
                                let pos = Vector3f {
                                    x: 0.0,
                                    y: ControlModule::get_stick_y(module_accessor) * 0.2,
                                    z: 0.0,
                                };
                                PostureModule::add_pos(boss_boma, &pos);
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_NAIL_AIR
                        {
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
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_STEP_AIR
                        {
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
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_TURN_AIR
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_WAIT_AIR
                        {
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
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_AIR_START
                        {
                            CONTROLLABLE = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_DOWN_AIR_LOOP
                        {
                            CONTROLLABLE = false;
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_TURN {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_BACK_JUMP_FIREBALL
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_BACK_JUMP_FIREBALL2
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_TACKLE_JUMP
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                GROUNDED[ENTRY_ID] = false;
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_DEBUG_ATTACK_TACKLE_JUMP
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                GROUNDED[ENTRY_ID] = false;
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_TURN
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_HOWLING
                        {
                            GROUNDED[ENTRY_ID] = true;
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_HOWLING_AIR
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_NAIL_AIR
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_CHANGE_MODE_AIR
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_LIOLEUSBOSS_STATUS_KIND_CHANGE_MODE_GROUND
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE = true;
                                FRESH_CONTROL = true;
                            }
                        }

                        if CONTROLLABLE == false {
                            if GROUNDED[ENTRY_ID] == true {
                                if DEAD == false {
                                    if StatusModule::status_kind(boss_boma)
                                        == *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_TACKLE
                                    {
                                        if lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                                            // right
                                            if ControlModule::get_stick_x(module_accessor) < -0.1 {
                                                StatusModule::change_status_request_from_script(boss_boma, *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_TACKLE_TURN, true);
                                            }
                                        }
                                        if lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                                            // left
                                            if ControlModule::get_stick_x(module_accessor) > 0.0 {
                                                StatusModule::change_status_request_from_script(boss_boma, *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_TACKLE_TURN, true);
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Final Smash: a claimed Smash Ball turns B into a charged fireball
                        // (about 12 s on its own), then two triple fireballs.
                        let (charged, triple) = if GROUNDED[ENTRY_ID] {
                            (
                                *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_CHARGE_FIREBALL_START,
                                *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL3_START,
                            )
                        } else {
                            (
                                *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_CHARGE_FIREBALL_START_AIR,
                                *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL3_AIR_START,
                            )
                        };
                        if crate::final_smash::tick(
                            fighter,
                            ENTRY_ID,
                            module_accessor,
                            boss_boma,
                            CONTROLLABLE,
                            !DEAD,
                            &[charged, triple, triple],
                        ) {
                            CONTROLLABLE = false;
                        }
                        if CONTROLLABLE == true
                            && GROUNDED[ENTRY_ID] == true
                            && DEAD == false
                            && sv_information::is_ready_go() == true
                        {
                            //Boss Moves
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_JUMP,
                            ) {
                                CONTROLLABLE = false;
                                GROUNDED[ENTRY_ID] = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_CHANGE_MODE_AIR,
                                    true,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_SPECIAL,
                            ) {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_BACK_JUMP_FIREBALL,
                                    true,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_GUARD,
                            ) {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_TURN,
                                    true,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_TACKLE_START,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_HOWLING,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_ASSAULT_START,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_BACK_JUMP_FIREBALL2,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL3_START,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_TACKLE_START,
                                    true,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_APPEAL_HI,
                            ) {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_CHARGE_FIREBALL_START,
                                    true,
                                );
                            }
                        }

                        if CONTROLLABLE == true
                            && GROUNDED[ENTRY_ID] == false
                            && DEAD == false
                            && sv_information::is_ready_go() == true
                        {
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
                            //Boss Moves
                            let curr_pos = Vector3f {
                                x: PostureModule::pos_x(module_accessor),
                                y: PostureModule::pos_y(module_accessor),
                                z: PostureModule::pos_z(module_accessor),
                            };
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_JUMP,
                            ) && GroundModule::get_distance_to_floor(
                                module_accessor,
                                &curr_pos,
                                curr_pos.y,
                                true,
                            ) <= 20.0
                                && GroundModule::get_distance_to_floor(
                                    module_accessor,
                                    &curr_pos,
                                    curr_pos.y,
                                    true,
                                ) > 0.0
                            {
                                CONTROLLABLE = false;
                                GROUNDED[ENTRY_ID] = true;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_CHANGE_MODE_GROUND,
                                    true,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_SPECIAL,
                            ) {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_CHARGE_FIREBALL_START_AIR,
                                    true,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_GUARD,
                            ) {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_TURN_AIR,
                                    true,
                                );
                            }
                            if ControlModule::check_button_on(
                                module_accessor,
                                *CONTROL_PAD_BUTTON_ATTACK,
                            ) {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL_AIR,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_GLIDE_START,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_HOWLING_AIR,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_NAIL_AIR,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_HOWLING_AIR,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL3_AIR_START,
                                    true,
                                );
                            }
                            if ControlModule::get_command_flag_cat(fighter.module_accessor, 0)
                                & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                != 0
                            {
                                CONTROLLABLE = false;
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_LIOLEUSBOSS_STATUS_KIND_ATTACK_FIREBALL3_AIR_START,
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

pub unsafe fn frame(fighter: &mut L2CFighterCommon) {
    if crate::should_quarantine_boss_frame(fighter.module_accessor) {
        return;
    }
    once_per_fighter_frame(fighter);
}
