use crate::boss_helpers;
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
use smashline::skyline_smash::lib::lua_const::ITEM_DRACULA2_STATUS_KIND_BACK_JUMP;
use std::u32;

static mut CONTROLLABLE: [bool; 8] = [true; 8];
static mut TELEPORTED: [bool; 8] = [false; 8];
static mut TRANSFORMED_MODE: [bool; 8] = [false; 8];
static mut ENTRY_ID: usize = 0;
static mut BOSS_ID: [u32; 8] = [0; 8];
static mut DEAD: [bool; 8] = [false; 8];
static mut JUMP_START: [bool; 8] = [false; 8];
static mut RESULT_SPAWNED: [bool; 8] = [false; 8];
static mut STOP: [bool; 8] = [false; 8];
static mut EXISTS_PUBLIC: [bool; 8] = [false; 8];
static mut INITIAL_Y_POS: [f32; 8] = [0.0; 8];
static mut TRANSFORM_POS_X: [f32; 8] = [0.0; 8];
static mut TRANSFORM_POS_Y: [f32; 8] = [0.0; 8];
static mut TRANSFORM_POS_Z: [f32; 8] = [0.0; 8];
static mut TRANSFORM_LR: [f32; 8] = [1.0; 8];
static mut TRANSFORM_POS_VALID: [bool; 8] = [false; 8];

extern "C" {
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10dead_rangeEP9lua_State"]
    pub fn dead_range(lua_state: u64) -> smash::phx::Vector4f;
}

pub unsafe fn check_status() -> bool {
    (0..8).any(|entry| EXISTS_PUBLIC[entry])
}

pub(super) unsafe fn hud_cap(entry: usize, options: &crate::config::Options) -> Option<f32> {
    if TRANSFORMED_MODE[entry] {
        crate::boss_hud::tracked_cap(&raw const BOSS_ID, entry, *ITEM_KIND_DRACULA2, crate::party::hp(entry, options.dracula_phase_2_hp()))
    } else {
        crate::boss_hud::tracked_cap(&raw const BOSS_ID, entry, *ITEM_KIND_DRACULA, crate::party::hp(entry, options.dracula_phase_1_hp()))
    }
}

pub unsafe fn reset_match_state(entry_id: usize) {
    let entry = entry_id.min(7);
    CONTROLLABLE[entry] = true;
    TELEPORTED[entry] = false;
    TRANSFORMED_MODE[entry] = false;
    ENTRY_ID = entry;
    BOSS_ID[entry] = 0;
    DEAD[entry] = false;
    JUMP_START[entry] = false;
    RESULT_SPAWNED[entry] = false;
    STOP[entry] = false;
    EXISTS_PUBLIC[entry] = false;
    INITIAL_Y_POS[entry] = 0.0;
    TRANSFORM_POS_X[entry] = 0.0;
    TRANSFORM_POS_Y[entry] = 0.0;
    TRANSFORM_POS_Z[entry] = 0.0;
    TRANSFORM_LR[entry] = 1.0;
    TRANSFORM_POS_VALID[entry] = false;
}

#[inline(always)]
unsafe fn restore_dracula_after_item_wipe(
    module_accessor: *mut BattleObjectModuleAccessor,
) -> Option<()> {
    if module_accessor.is_null() || !sv_information::is_ready_go() || DEAD[ENTRY_ID] {
        return Some(());
    }
    let fighter_manager = boss_helpers::fighter_manager();
    if !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager) {
        return Some(());
    }

    let entry = boss_helpers::entry_id(module_accessor).min(7);
    ENTRY_ID = entry;
    let tracked_id = BOSS_ID[entry];
    if tracked_id != 0 && sv_battle_object::is_active(tracked_id) {
        return Some(());
    }

    let item_kind = if TRANSFORMED_MODE[ENTRY_ID] {
        *ITEM_KIND_DRACULA2
    } else {
        *ITEM_KIND_DRACULA
    };
    if let Some((_, held_id, _)) = boss_helpers::held_item_by_kind(module_accessor, &[item_kind]) {
        BOSS_ID[entry] = held_id;
        return Some(());
    }

    ItemModule::remove_all(module_accessor);
    EXISTS_PUBLIC[ENTRY_ID] = true;
    RESULT_SPAWNED[ENTRY_ID] = false;
    STOP[ENTRY_ID] = false;
    let boss_boma = boss_helpers::acquire_boss_item(module_accessor, &raw mut BOSS_ID, item_kind)?;
    let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
    WorkModule::set_int(
        boss_boma,
        *ITEM_TRAIT_FLAG_BOSS,
        *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
    );
    WorkModule::set_int(
        boss_boma,
        *ITEM_BOSS_MODE_ADVENTURE_HARD,
        *ITEM_INSTANCE_WORK_INT_BOSS_MODE,
    );
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
    WorkModule::set_float(
        boss_boma,
        get_boss_intensity,
        *ITEM_INSTANCE_WORK_FLOAT_LEVEL,
    );
    WorkModule::set_float(boss_boma, 1.0, *ITEM_INSTANCE_WORK_FLOAT_STRENGTH);
    ModelModule::set_scale(module_accessor, 0.0001);
    let boss_pos = if TRANSFORMED_MODE[ENTRY_ID] && TRANSFORM_POS_VALID[ENTRY_ID] {
        Vector3f {
            x: TRANSFORM_POS_X[ENTRY_ID],
            y: TRANSFORM_POS_Y[ENTRY_ID],
            z: TRANSFORM_POS_Z[ENTRY_ID],
        }
    } else {
        Vector3f {
            x: PostureModule::pos_x(module_accessor),
            y: PostureModule::pos_y(module_accessor),
            z: PostureModule::pos_z(module_accessor),
        }
    };
    PostureModule::set_pos(boss_boma, &boss_pos);
    PostureModule::set_lr(boss_boma, TRANSFORM_LR[ENTRY_ID]);
    if TRANSFORMED_MODE[ENTRY_ID] {
        StatusModule::change_status_request_from_script(
            boss_boma,
            *ITEM_DRACULA2_STATUS_KIND_WAIT,
            true,
        );
    } else {
        StatusModule::change_status_request_from_script(boss_boma, *ITEM_STATUS_KIND_WAIT, true);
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
    let transformed_mode = TRANSFORMED_MODE[ENTRY_ID];
    crate::boss_log!(
        "[PB][Recover] entry {}: restored Dracula after item wipe (transformed={})",
        entry,
        transformed_mode
    );
    Some(())
}

unsafe fn set_dracula_item_collision(
    boss_boma: *mut smash::app::BattleObjectModuleAccessor,
    hit_enabled: bool,
    jostle_enabled: bool,
) {
    let hit_status = if hit_enabled {
        *HIT_STATUS_NORMAL
    } else {
        *HIT_STATUS_OFF
    };
    HitModule::set_whole(boss_boma, smash::app::HitStatus(hit_status), 0);
    JostleModule::set_status(boss_boma, jostle_enabled);
}

unsafe fn sync_dracula_transform_entry(
    module_accessor: *mut smash::app::BattleObjectModuleAccessor,
    boss_boma: *mut smash::app::BattleObjectModuleAccessor,
) {
    if !TRANSFORM_POS_VALID[ENTRY_ID] {
        return;
    }

    let transform_pos = Vector3f {
        x: TRANSFORM_POS_X[ENTRY_ID],
        y: TRANSFORM_POS_Y[ENTRY_ID],
        z: TRANSFORM_POS_Z[ENTRY_ID],
    };
    PostureModule::set_pos(module_accessor, &transform_pos);
    PostureModule::set_pos(boss_boma, &transform_pos);
    PostureModule::set_lr(module_accessor, TRANSFORM_LR[ENTRY_ID]);
    PostureModule::set_lr(boss_boma, TRANSFORM_LR[ENTRY_ID]);
    PostureModule::update_rot_y_lr(module_accessor);
    PostureModule::update_rot_y_lr(boss_boma);

    if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_ENTRY {
        TRANSFORM_POS_VALID[ENTRY_ID] = false;
    }
}

unsafe fn update_dracula_item_collision(
    boss_boma: *mut smash::app::BattleObjectModuleAccessor,
    transformed_mode: bool,
) {
    let status = StatusModule::status_kind(boss_boma);
    if !transformed_mode {
        if status == *ITEM_DRACULA_STATUS_KIND_TELEPORT_START
            || status == *ITEM_DRACULA_STATUS_KIND_TELEPORT_END
        {
            set_dracula_item_collision(boss_boma, false, false);
        } else if status != *ITEM_STATUS_KIND_DEAD
            && status != *ITEM_STATUS_KIND_ENTRY
            && status != *ITEM_STATUS_KIND_TRANS_PHASE
            && status != *ITEM_DRACULA_STATUS_KIND_CHANGE_START
        {
            set_dracula_item_collision(boss_boma, true, true);
        }
        return;
    }

    if status == *ITEM_DRACULA2_STATUS_KIND_FRONT_JUMP
        || status == *ITEM_DRACULA2_STATUS_KIND_BACK_JUMP
    {
        set_dracula_item_collision(boss_boma, false, false);
    } else if status != *ITEM_STATUS_KIND_DEAD && status != *ITEM_STATUS_KIND_ENTRY {
        set_dracula_item_collision(boss_boma, true, true);
    }
}

extern "C" fn once_per_fighter_frame(fighter: &mut L2CFighterCommon) {
    unsafe {
        let lua_state = fighter.lua_state_agent;
        let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
        let fighter_kind = smash::app::utility::get_kind(module_accessor);
        if fighter_kind == *FIGHTER_KIND_MARIO {
            ENTRY_ID = boss_helpers::entry_id(module_accessor).min(7);
            let fighter_manager = boss_helpers::fighter_manager();

            let selected_via_slot =
                selection::is_selected_css_boss(module_accessor, *ITEM_KIND_DRACULA);
            if selected_via_slot {
                boss_helpers::clear_hidden_host_effects(module_accessor);
                let stage_id = smash::app::stage::get_stage_id();
                if boss_helpers::is_boss_preview_stage(stage_id) {
                    let lua_state = fighter.lua_state_agent;
                    let module_accessor =
                        smash::app::sv_system::battle_object_module_accessor(lua_state);
                    if ModelModule::scale(module_accessor) != 0.0001
                        || !ItemModule::is_have_item(module_accessor, 0)
                        || boss_helpers::needs_wol_preview_item(module_accessor, *ITEM_KIND_DRACULA2)
                    {
                        ItemModule::remove_all(module_accessor);
                        ModelModule::set_scale(module_accessor, 0.0001);
                        let Some(boss_boma) = boss_helpers::acquire_boss_item(
                            module_accessor,
                            &raw mut BOSS_ID,
                            *ITEM_KIND_DRACULA2,
                        ) else {
                            return;
                        };
                        if boss_helpers::is_classic_staffroll_stage(stage_id) {
                            crate::amiibo_preview::apply_classic_staffroll_item(
                                boss_boma, "dracula",
                            );
                        } else {
                            ModelModule::set_scale(boss_boma, 0.08);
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
                                "dracula",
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
                    if restore_dracula_after_item_wipe(module_accessor).is_none() {
                        return;
                    }
                    if sv_information::is_ready_go() == false {
                        let entry = boss_helpers::entry_id(module_accessor).min(7);
                        let needs_entry_init = boss_helpers::needs_hidden_host_entry_init(
                            module_accessor,
                            &raw const BOSS_ID,
                            entry,
                        );
                        if needs_entry_init {
                            DEAD[ENTRY_ID] = false;
                            CONTROLLABLE[ENTRY_ID] = true;
                        }
                        JUMP_START[ENTRY_ID] = false;
                        TRANSFORMED_MODE[ENTRY_ID] = false;
                        TRANSFORM_POS_VALID[ENTRY_ID] = false;
                        STOP[ENTRY_ID] = false;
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
                            EXISTS_PUBLIC[ENTRY_ID] = true;
                            RESULT_SPAWNED[ENTRY_ID] = false;
                            let Some(boss_boma) = boss_helpers::acquire_boss_item(
                                module_accessor,
                                &raw mut BOSS_ID,
                                *ITEM_KIND_DRACULA,
                            ) else {
                                return;
                            };

                            let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_TRAIT_FLAG_BOSS,
                                *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
                            );
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_BOSS_MODE_ADVENTURE_HARD,
                                *ITEM_INSTANCE_WORK_INT_BOSS_MODE,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                999.0,
                                *ITEM_INSTANCE_WORK_FLOAT_HP_MAX,
                            );
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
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
                        && !STOP[ENTRY_ID]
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
                        && STOP[ENTRY_ID]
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
                            DEAD[ENTRY_ID] = false;
                            CONTROLLABLE[ENTRY_ID] = true;
                            JUMP_START[ENTRY_ID] = false;
                            TRANSFORMED_MODE[ENTRY_ID] = false;
                            STOP[ENTRY_ID] = false;
                            let lua_state = fighter.lua_state_agent;
                            let module_accessor =
                                smash::app::sv_system::battle_object_module_accessor(lua_state);
                            ENTRY_ID = WorkModule::get_int(
                                module_accessor,
                                *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID,
                            ) as usize;
                            EXISTS_PUBLIC[ENTRY_ID] = true;
                            RESULT_SPAWNED[ENTRY_ID] = false;
                            let Some(boss_boma) = boss_helpers::acquire_boss_item(
                                module_accessor,
                                &raw mut BOSS_ID,
                                *ITEM_KIND_DRACULA,
                            ) else {
                                return;
                            };

                            let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_TRAIT_FLAG_BOSS,
                                *ITEM_INSTANCE_WORK_INT_TRAIT_FLAG,
                            );
                            WorkModule::set_int(
                                boss_boma,
                                *ITEM_BOSS_MODE_ADVENTURE_HARD,
                                *ITEM_INSTANCE_WORK_INT_BOSS_MODE,
                            );
                            WorkModule::set_float(
                                boss_boma,
                                999.0,
                                *ITEM_INSTANCE_WORK_FLOAT_HP_MAX,
                            );
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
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
                            ModelModule::set_scale(module_accessor, 0.0001);
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_DRACULA_STATUS_KIND_TELEPORT_START,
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
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }
                    }

                    // Flags and new damage stuff Dracula 1

                    if sv_information::is_ready_go() == true
                        && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                    {
                        if !TRANSFORMED_MODE[ENTRY_ID] {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID[boss_helpers::entry_id(module_accessor)],
                            );
                            if WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP)
                                != 999.0
                            {
                                if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_DEAD {
                                    let sub_hp = 999.0
                                        - WorkModule::get_float(
                                            boss_boma,
                                            *ITEM_INSTANCE_WORK_FLOAT_HP,
                                        );
                                    DamageModule::add_damage(module_accessor, sub_hp, 0);
                                    WorkModule::set_float(
                                        boss_boma,
                                        999.0,
                                        *ITEM_INSTANCE_WORK_FLOAT_HP,
                                    );
                                } else {
                                    WorkModule::set_float(
                                        boss_boma,
                                        999.0,
                                        *ITEM_INSTANCE_WORK_FLOAT_HP,
                                    );
                                }
                            }
                            if CONTROLLABLE[ENTRY_ID] {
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
                            if DamageModule::damage(module_accessor, 0) >= 120.0 {
                                if !DEAD[ENTRY_ID]
                                    && !TRANSFORMED_MODE[ENTRY_ID]
                                    && !WorkModule::is_flag(
                                        boss_boma,
                                        *ITEM_INSTANCE_WORK_FLAG_ANGRY,
                                    )
                                {
                                    WorkModule::on_flag(boss_boma, *ITEM_INSTANCE_WORK_FLAG_ANGRY);
                                }
                            }
                        }
                    }

                    if sv_information::is_ready_go() == false {
                        if StatusModule::status_kind(module_accessor) == *FIGHTER_STATUS_KIND_ENTRY
                            && !TRANSFORMED_MODE[ENTRY_ID]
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

                    // SET FIGHTER LOOP

                    if sv_information::is_ready_go() == true && !DEAD[ENTRY_ID] {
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

                    if DEAD[ENTRY_ID] == false {
                        if sv_information::is_ready_go() == true {
                            if ModelModule::scale(module_accessor) == 0.0001
                                && BOSS_ID[boss_helpers::entry_id(module_accessor)] != 0
                            {
                                let boss_boma = sv_battle_object::module_accessor(
                                    BOSS_ID[boss_helpers::entry_id(module_accessor)],
                                );
                                if StatusModule::status_kind(module_accessor)
                                    != *FIGHTER_STATUS_KIND_STANDBY
                                    && FighterUtil::is_hp_mode(module_accessor) == false
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_DRACULA_STATUS_KIND_CHANGE_START
                                {
                                    //StatusModule::change_status_request_from_script(module_accessor, *FIGHTER_STATUS_KIND_STANDBY, true);
                                }
                                if StatusModule::status_kind(boss_boma)
                                    == *ITEM_DRACULA_STATUS_KIND_CHANGE_START
                                    && StatusModule::status_kind(module_accessor)
                                        == *FIGHTER_STATUS_KIND_STANDBY
                                {
                                    StatusModule::change_status_request_from_script(
                                        module_accessor,
                                        *FIGHTER_STATUS_KIND_WAIT,
                                        true,
                                    );
                                }
                                if StatusModule::status_kind(module_accessor)
                                    != *FIGHTER_STATUS_KIND_STANDBY
                                    && FighterUtil::is_hp_mode(module_accessor) == true
                                    && !TRANSFORMED_MODE[ENTRY_ID]
                                    && StatusModule::status_kind(boss_boma)
                                        != *ITEM_DRACULA_STATUS_KIND_CHANGE_START
                                {
                                    //StatusModule::change_status_request_from_script(module_accessor, *FIGHTER_STATUS_KIND_STANDBY, true);
                                }
                                if FighterUtil::is_hp_mode(module_accessor) == true
                                    && TRANSFORMED_MODE[ENTRY_ID]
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
                                if FighterUtil::is_hp_mode(module_accessor) == true
                                    && TRANSFORMED_MODE[ENTRY_ID]
                                {
                                    if StatusModule::status_kind(module_accessor)
                                        == *FIGHTER_STATUS_KIND_DEAD
                                    {
                                        if DEAD[ENTRY_ID] == false {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            DEAD[ENTRY_ID] = true;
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
                    }

                    if DEAD[ENTRY_ID] == false {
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
                                    if DEAD[ENTRY_ID] == false {
                                        CONTROLLABLE[ENTRY_ID] = false;
                                        DEAD[ENTRY_ID] = true;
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
                            if !CONTROLLABLE[ENTRY_ID]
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

                    if sv_information::is_ready_go() == true {
                        let phase_hp = crate::party::hp(ENTRY_ID, CONFIG.options.dracula_phase_1_hp());
                        let hp = crate::party::hp(ENTRY_ID, CONFIG.options.dracula_phase_2_hp());
                        if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_DEAD
                            && StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_TRANS_PHASE
                            && StatusModule::status_kind(boss_boma)
                                != *ITEM_DRACULA_STATUS_KIND_CHANGE_START
                            && DamageModule::damage(module_accessor, 0) >= phase_hp
                            && !TRANSFORMED_MODE[ENTRY_ID]
                            || DamageModule::damage(module_accessor, 0) >= hp
                                && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if FighterUtil::is_hp_mode(module_accessor) == false {
                                if TRANSFORMED_MODE[ENTRY_ID] == false {
                                    if StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_DEAD
                                    {
                                        DamageModule::heal(module_accessor, -999.9, 0);
                                        CONTROLLABLE[ENTRY_ID] = false;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_STATUS_KIND_DEAD,
                                            true,
                                        );
                                    }
                                } else {
                                    if DEAD[ENTRY_ID] == false {
                                        CONTROLLABLE[ENTRY_ID] = false;
                                        DEAD[ENTRY_ID] = true;
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_STATUS_KIND_DEAD,
                                            true,
                                        );
                                    }
                                }
                            }
                        }
                        if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_DEAD
                            && StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_TRANS_PHASE
                            && StatusModule::status_kind(boss_boma)
                                != *ITEM_DRACULA_STATUS_KIND_CHANGE_START
                            && FighterUtil::is_hp_mode(module_accessor) == true
                            && DamageModule::damage(module_accessor, 0) >= phase_hp
                        {
                            if FighterUtil::is_hp_mode(module_accessor) == true {
                                if TRANSFORMED_MODE[ENTRY_ID] == false {
                                    if StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_DEAD
                                    {
                                        let hp = crate::party::hp(ENTRY_ID, CONFIG.options.dracula_phase_2_hp());
                                        DamageModule::heal(module_accessor, -1.0 * hp, 0);
                                        CONTROLLABLE[ENTRY_ID] = false;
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

                    if StatusModule::status_kind(boss_boma)
                        == *ITEM_DRACULA_STATUS_KIND_CHANGE_START
                    {
                        CONTROLLABLE[ENTRY_ID] = false;
                        if MotionModule::frame(boss_boma)
                            == MotionModule::end_frame(boss_boma) - 10.0
                            && !TRANSFORMED_MODE[ENTRY_ID]
                        {
                            let x = PostureModule::pos_x(boss_boma);
                            let y = PostureModule::pos_y(boss_boma);
                            let z = PostureModule::pos_z(boss_boma);
                            TRANSFORM_POS_X[ENTRY_ID] = x;
                            TRANSFORM_POS_Y[ENTRY_ID] = y;
                            TRANSFORM_POS_Z[ENTRY_ID] = z;
                            TRANSFORM_LR[ENTRY_ID] = PostureModule::lr(boss_boma);
                            TRANSFORM_POS_VALID[ENTRY_ID] = true;
                            let boss_pos = Vector3f { x: x, y: y, z: z };

                            PostureModule::set_pos(module_accessor, &boss_pos);
                            PostureModule::set_pos(boss_boma, &boss_pos);
                            PostureModule::set_lr(module_accessor, TRANSFORM_LR[ENTRY_ID]);
                            PostureModule::set_lr(boss_boma, TRANSFORM_LR[ENTRY_ID]);
                            PostureModule::update_rot_y_lr(module_accessor);
                            PostureModule::update_rot_y_lr(boss_boma);
                            ModelModule::set_scale(module_accessor, 1.0);
                            StatusModule::change_status_force(
                                boss_boma,
                                *ITEM_STATUS_KIND_STANDBY,
                                true,
                            );
                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_WAIT,
                                true,
                            );
                            // Phase one is already in standby; retry phase two if item creation fails.
                            TRANSFORMED_MODE[ENTRY_ID] = true;
                            let Some(boss_boma) = boss_helpers::acquire_boss_item(
                                module_accessor,
                                &raw mut BOSS_ID,
                                *ITEM_KIND_DRACULA2,
                            ) else {
                                BOSS_ID[ENTRY_ID] = 0;
                                return;
                            };

                            let get_boss_intensity = CONFIG.options.boss_difficulty.unwrap_or(10.0);
                            WorkModule::set_float(
                                boss_boma,
                                999.0,
                                *ITEM_INSTANCE_WORK_FLOAT_HP_MAX,
                            );
                            WorkModule::set_float(boss_boma, 999.0, *ITEM_INSTANCE_WORK_FLOAT_HP);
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
                            PostureModule::set_pos(boss_boma, &boss_pos);
                            PostureModule::set_lr(boss_boma, TRANSFORM_LR[ENTRY_ID]);
                            PostureModule::update_rot_y_lr(boss_boma);

                            StatusModule::change_status_request_from_script(
                                module_accessor,
                                *FIGHTER_STATUS_KIND_WAIT,
                                true,
                            );
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_STATUS_KIND_ENTRY,
                                true,
                            );

                            ModelModule::set_scale(module_accessor, 0.0001);
                        }
                    }

                    let boss_boma = sv_battle_object::module_accessor(
                        BOSS_ID[boss_helpers::entry_id(module_accessor)],
                    );
                    if sv_information::is_ready_go() == true {
                        update_dracula_item_collision(boss_boma, TRANSFORMED_MODE[ENTRY_ID]);
                        if TRANSFORMED_MODE[ENTRY_ID] {
                            sync_dracula_transform_entry(module_accessor, boss_boma);
                            if WorkModule::get_float(boss_boma, *ITEM_INSTANCE_WORK_FLOAT_HP)
                                != 999.0
                            {
                                if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_DEAD {
                                    let sub_hp = 999.0
                                        - WorkModule::get_float(
                                            boss_boma,
                                            *ITEM_INSTANCE_WORK_FLOAT_HP,
                                        );
                                    DamageModule::add_damage(module_accessor, sub_hp, 0);
                                    WorkModule::set_float(
                                        boss_boma,
                                        999.0,
                                        *ITEM_INSTANCE_WORK_FLOAT_HP,
                                    );
                                } else {
                                    WorkModule::set_float(
                                        boss_boma,
                                        999.0,
                                        *ITEM_INSTANCE_WORK_FLOAT_HP,
                                    );
                                }
                            }
                            if CONTROLLABLE[ENTRY_ID] {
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
                    }

                    //STUBS AI

                    if sv_information::is_ready_go() == true
                        && StatusModule::status_kind(boss_boma)
                            != *ITEM_DRACULA_STATUS_KIND_CHANGE_START
                        && StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_TRANS_PHASE
                        && StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_DEAD
                        && (StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_ENTRY)
                        && !DEAD[ENTRY_ID]
                    {
                        if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                            && DEAD[ENTRY_ID] == false
                        {
                            let boss_boma = sv_battle_object::module_accessor(
                                BOSS_ID[boss_helpers::entry_id(module_accessor)],
                            );
                            crate::aim::tick(ENTRY_ID, fighter.lua_state_agent, module_accessor, boss_boma, true);
                            if CONTROLLABLE[ENTRY_ID] && !TRANSFORMED_MODE[ENTRY_ID] {
                                if MotionModule::motion_kind(boss_boma) != smash::hash40("wait") {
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
                            if CONTROLLABLE[ENTRY_ID] && TRANSFORMED_MODE[ENTRY_ID] {
                                if StatusModule::status_kind(boss_boma)
                                    != *ITEM_DRACULA2_STATUS_KIND_TURN
                                    || StatusModule::status_kind(boss_boma)
                                        != *ITEM_DRACULA_STATUS_KIND_ATTACK_TURN_3WAY_END
                                    || StatusModule::status_kind(boss_boma)
                                        != *ITEM_DRACULA2_STATUS_KIND_FIRE_SHOT_END
                                    || StatusModule::status_kind(boss_boma)
                                        != *ITEM_DRACULA2_STATUS_KIND_HOMING_SHOT_END
                                    || StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_TURN
                                    || StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_WAIT
                                    || StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_ENTRY
                                    || StatusModule::status_kind(boss_boma)
                                        != *ITEM_STATUS_KIND_DEAD
                                {
                                    if MotionModule::motion_kind(boss_boma) != smash::hash40("wait")
                                    {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_STATUS_KIND_WAIT,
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
                                }
                            }
                            if CONTROLLABLE[ENTRY_ID] == false {
                                if MotionModule::motion_kind(boss_boma) == smash::hash40("wait") {
                                    CONTROLLABLE[ENTRY_ID] = true;
                                }
                            }
                        }
                    }

                    //DEATH CHECK

                    if sv_information::is_ready_go() == true {
                        if DEAD[ENTRY_ID] == true {
                            if STOP[ENTRY_ID] == false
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
                            if MotionModule::frame(boss_boma) > 250.0 {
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
                                if STOP[ENTRY_ID] == false
                                    && CONFIG.options.boss_respawn.unwrap_or(false)
                                {
                                    StatusModule::change_status_request_from_script(
                                        module_accessor,
                                        *FIGHTER_STATUS_KIND_DEAD,
                                        true,
                                    );
                                    STOP[ENTRY_ID] = true;
                                }
                                if STOP[ENTRY_ID] == false
                                    && !CONFIG.options.boss_respawn.unwrap_or(false)
                                {
                                    if boss_helpers::stock_count_entry(fighter_manager, ENTRY_ID)
                                        != 0
                                        && StatusModule::status_kind(module_accessor)
                                            != *FIGHTER_STATUS_KIND_DEAD
                                    {
                                        StatusModule::change_status_request_from_script(
                                            module_accessor,
                                            *FIGHTER_STATUS_KIND_DEAD,
                                            true,
                                        );
                                        boss_helpers::stop_hidden_host_knockout_sfx(
                                            module_accessor,
                                        );
                                    }
                                    if boss_helpers::stock_count_entry(fighter_manager, ENTRY_ID)
                                        == 0
                                        && StatusModule::status_kind(module_accessor)
                                            != *FIGHTER_STATUS_KIND_DEAD
                                    {
                                        StatusModule::change_status_request_from_script(
                                            module_accessor,
                                            *FIGHTER_STATUS_KIND_DEAD,
                                            true,
                                        );
                                        boss_helpers::stop_hidden_host_knockout_sfx(
                                            module_accessor,
                                        );
                                        STOP[ENTRY_ID] = true;
                                    }
                                }
                            }
                        }
                    }

                    if DEAD[ENTRY_ID] == true {
                        if sv_information::is_ready_go() == true {
                            if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_DEAD
                                && TRANSFORMED_MODE[ENTRY_ID]
                            {
                                if StatusModule::status_kind(boss_boma) != *ITEM_STATUS_KIND_STANDBY
                                {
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
                                        EXISTS_PUBLIC[ENTRY_ID] = false;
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

                    if DEAD[ENTRY_ID] == false {
                        if sv_information::is_ready_go() == true {
                            if JUMP_START[ENTRY_ID] == false {
                                JUMP_START[ENTRY_ID] = true;
                                if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID)
                                    == true
                                {
                                    if CONTROLLABLE[ENTRY_ID] == true {
                                        StatusModule::change_status_request_from_script(
                                            boss_boma,
                                            *ITEM_DRACULA_STATUS_KIND_TELEPORT_START,
                                            true,
                                        );
                                        CONTROLLABLE[ENTRY_ID] = false;
                                    }
                                } else {
                                    StatusModule::change_status_request_from_script(
                                        boss_boma,
                                        *ITEM_DRACULA_STATUS_KIND_TELEPORT_START,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    if DEAD[ENTRY_ID] == false {
                        if sv_information::is_ready_go() == true {
                            if JUMP_START[ENTRY_ID] == false {
                                JUMP_START[ENTRY_ID] = true;
                                CONTROLLABLE[ENTRY_ID] = false;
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

                    if StatusModule::status_kind(boss_boma)
                        == *ITEM_DRACULA2_STATUS_KIND_SQUASH_START
                        && TRANSFORMED_MODE[ENTRY_ID]
                    {
                        if MotionModule::frame(boss_boma)
                            >= MotionModule::end_frame(boss_boma) - 2.0
                        {
                            StatusModule::change_status_request_from_script(
                                boss_boma,
                                *ITEM_DRACULA2_STATUS_KIND_SQUASH_END,
                                true,
                            );
                        }
                    }

                    if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == true {
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_BACK_JUMP
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_DRACULA2_STATUS_KIND_WAIT,
                                    true,
                                );
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_FRONT_JUMP
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                StatusModule::change_status_request_from_script(
                                    boss_boma,
                                    *ITEM_DRACULA2_STATUS_KIND_WAIT,
                                    true,
                                );
                            }
                        }
                    }

                    if boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) == false
                        && DEAD[ENTRY_ID] == false
                    {
                        if CONTROLLABLE[ENTRY_ID] == true {
                            TELEPORTED[ENTRY_ID] = false;
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_WAIT {
                            CONTROLLABLE[ENTRY_ID] = true;
                        }

                        if MotionModule::motion_kind(boss_boma) == smash::hash40("wait") {
                            CONTROLLABLE[ENTRY_ID] = true;
                        }

                        if TELEPORTED[ENTRY_ID] == false && TRANSFORMED_MODE[ENTRY_ID] == false {
                            if StatusModule::status_kind(boss_boma)
                                == *ITEM_DRACULA_STATUS_KIND_TELEPORT_START
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_DRACULA_STATUS_KIND_WAIT {
                            CONTROLLABLE[ENTRY_ID] = true;
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_DRACULA2_STATUS_KIND_WAIT
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            CONTROLLABLE[ENTRY_ID] = true;
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_NONE {
                            CONTROLLABLE[ENTRY_ID] = true;
                        }

                        if TRANSFORMED_MODE[ENTRY_ID] == false {
                            if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_STANDBY {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_TELEPORT_END
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_FILL_END
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_PILLAR_END
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_TURN {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_STRAIGHT_END
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_SQUASH_END
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma) == *ITEM_DRACULA2_STATUS_KIND_TURN
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_TURN_SLASH
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }

                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_FIRE_SHOT_END
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 10.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_HOMING_SHOT_END
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_SQUASH_END_TURN
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 10.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_HOMING_SHOT_LOOP
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_STATUS_KIND_DEAD {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_FIRE_SHOT_LOOP
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_RUSH_START
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_RUSH_MAIN
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_RUSH_END
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_3WAY_START
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_3WAY_MAIN
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_3WAY_END
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_TURN_3WAY_START
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_TURN_3WAY_MAIN
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_FIRE_SHOT_START
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true;
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_FRONT_JUMP
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_BACK_JUMP
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA_STATUS_KIND_ATTACK_TURN_3WAY_END
                            && TRANSFORMED_MODE[ENTRY_ID] == false
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_STEP_STRIKE
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_SHOCK_WAVE
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_SLASH_THREE
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma) == *ITEM_DRACULA2_STATUS_KIND_SLASH
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_SHOCK_WAVE_TURN
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }
                        if StatusModule::status_kind(boss_boma)
                            == *ITEM_DRACULA2_STATUS_KIND_STEP_SLASH
                            && TRANSFORMED_MODE[ENTRY_ID]
                        {
                            if MotionModule::frame(boss_boma)
                                >= MotionModule::end_frame(boss_boma) - 2.0
                            {
                                CONTROLLABLE[ENTRY_ID] = true
                            }
                        }

                        // Final Smash: a claimed Smash Ball turns B into a fire storm (phase 1)
                        // or a Shock Wave, Homing Shot and Squash chain (phase 2).
                        let final_smash = if TRANSFORMED_MODE[ENTRY_ID] {
                            [
                                *ITEM_DRACULA2_STATUS_KIND_SHOCK_WAVE,
                                *ITEM_DRACULA2_STATUS_KIND_HOMING_SHOT_START,
                                *ITEM_DRACULA2_STATUS_KIND_SQUASH_START,
                            ]
                        } else {
                            [
                                *ITEM_DRACULA_STATUS_KIND_ATTACK_PILLAR_START,
                                *ITEM_DRACULA_STATUS_KIND_ATTACK_3WAY_START,
                                *ITEM_DRACULA_STATUS_KIND_ATTACK_PILLAR_START,
                            ]
                        };
                        if crate::final_smash::tick(
                            fighter,
                            ENTRY_ID,
                            module_accessor,
                            boss_boma,
                            CONTROLLABLE[ENTRY_ID],
                            !boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID) && !DEAD[ENTRY_ID],
                            &final_smash,
                        ) {
                            CONTROLLABLE[ENTRY_ID] = false;
                        }
                        if CONTROLLABLE[ENTRY_ID] == true {
                            if TRANSFORMED_MODE[ENTRY_ID] == false {
                                if DEAD[ENTRY_ID] == false {
                                    if sv_information::is_ready_go() == true {
                                        //Boss Control Movement
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_SPECIAL,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_3WAY_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_GUARD,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_TELEPORT_START,
                                                true,
                                            );
                                            TELEPORTED[ENTRY_ID] = true;
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_ATTACK,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_FILL_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_RUSH_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_PILLAR_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_STRAIGHT_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_TURN_3WAY_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_TURN_3WAY_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA_STATUS_KIND_ATTACK_TURN_3WAY_START,
                                                true,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        if CONTROLLABLE[ENTRY_ID] == true {
                            if TRANSFORMED_MODE[ENTRY_ID] == true {
                                if DEAD[ENTRY_ID] == false {
                                    if sv_information::is_ready_go() == true {
                                        //Boss Control Movement
                                        if StatusModule::status_kind(boss_boma)
                                            != *ITEM_DRACULA2_STATUS_KIND_TURN
                                        {
                                            if lua_bind::PostureModule::lr(boss_boma) == -1.0 {
                                                // left
                                                if ControlModule::get_stick_x(module_accessor) > 0.1
                                                {
                                                    CONTROLLABLE[ENTRY_ID] = false;
                                                    StatusModule::change_status_request_from_script(
                                                        boss_boma,
                                                        *ITEM_DRACULA2_STATUS_KIND_TURN,
                                                        true,
                                                    );
                                                }
                                            }
                                            if lua_bind::PostureModule::lr(boss_boma) == 1.0 {
                                                // right
                                                if ControlModule::get_stick_x(module_accessor)
                                                    < -0.1
                                                {
                                                    CONTROLLABLE[ENTRY_ID] = false;
                                                    StatusModule::change_status_request_from_script(
                                                        boss_boma,
                                                        *ITEM_DRACULA2_STATUS_KIND_TURN,
                                                        true,
                                                    );
                                                }
                                            }
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_JUMP,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_BACK_JUMP,
                                                true,
                                            );
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_SPECIAL,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_STEP_SLASH,
                                                true,
                                            );
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_GUARD,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_BACK_JUMP,
                                                true,
                                            );
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_ATTACK,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_SLASH,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_STEP_STRIKE,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_HI
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_HOMING_SHOT_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_S
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_SHOCK_WAVE_TURN,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_LW3
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_FIRE_SHOT_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_HI3
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_SQUASH_START,
                                                true,
                                            );
                                        }
                                        if ControlModule::get_command_flag_cat(
                                            fighter.module_accessor,
                                            0,
                                        ) & *FIGHTER_PAD_CMD_CAT1_FLAG_ATTACK_S3
                                            != 0
                                        {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_SLASH_THREE,
                                                true,
                                            );
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_APPEAL_HI,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_SHOCK_WAVE,
                                                true,
                                            );
                                        }
                                        if ControlModule::check_button_on(
                                            module_accessor,
                                            *CONTROL_PAD_BUTTON_APPEAL_S_R,
                                        ) {
                                            CONTROLLABLE[ENTRY_ID] = false;
                                            StatusModule::change_status_request_from_script(
                                                boss_boma,
                                                *ITEM_DRACULA2_STATUS_KIND_TURN_SLASH,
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
}

pub unsafe fn frame(fighter: &mut L2CFighterCommon) {
    if crate::should_quarantine_boss_frame(fighter.module_accessor) {
        return;
    }
    once_per_fighter_frame(fighter);
}

#[cfg(test)]
mod tests {
    #[test]
    fn resetting_one_dracula_preserves_the_other_transformation() {
        unsafe {
            super::TRANSFORMED_MODE[1] = true;
            super::TRANSFORM_POS_X[1] = 75.0;
            super::DEAD[1] = true;
            super::reset_match_state(0);
            assert!(super::TRANSFORMED_MODE[1]);
            assert_eq!(super::TRANSFORM_POS_X[1], 75.0);
            assert!(super::DEAD[1]);
            assert!(!super::TRANSFORMED_MODE[0]);
            assert!(!super::DEAD[0]);
            super::reset_match_state(1);
        }
    }
}
