use crate::boss_helpers;
use crate::config::CONFIG;
use smash::app::lua_bind::*;
use smash::app::sv_information;
use smash::app::FighterUtil;
use smash::lib::lua_const::*;
use smash::app::sv_animcmd;
use smash::lua2cpp::{L2CAgentBase, L2CFighterCommon};
use smash::phx::{Hash40, Vector3f};
use smashline::{Agent, Main, Priority};

/// Giga Bowser is built by the native amiibo viewer at full fighter size,
/// which overfills the preview frame. Half scale is the preview-only size.
const AMIIBO_PREVIEW_SCALE: f32 = 0.5;

/// `GIGA_BOWSER_NORMAL = true` means play as a regular hacked-in `koopag`
/// fighter: knockback, stocks, and no HP-threshold KO. Default false keeps
/// the Classic/boss-battle rules. Amiibo mapping must not override this.
#[inline(always)]
pub fn giga_bowser_uses_boss_battle_rules(giga_bowser_normal: bool) -> bool {
    !giga_bowser_normal
}

#[inline(always)]
fn uses_boss_battle_rules() -> bool {
    giga_bowser_uses_boss_battle_rules(CONFIG.options.giga_bowser_normal.unwrap_or(false))
}

#[inline]
fn should_request_boss_hp_death(
    training_mode: bool,
    hp_mode: bool,
    damage: f32,
    hp: f32,
    lifecycle_blocked: bool,
    stop: bool,
) -> bool {
    !training_mode && !hp_mode && damage >= hp && !lifecycle_blocked && !stop
}

#[inline]
const fn should_reset_respawn_lifecycle(respawn_enabled: bool, status_is_rebirth: bool) -> bool {
    respawn_enabled && status_is_rebirth
}

#[inline]
const fn should_latch_respawn_death(
    respawn_enabled: bool,
    dead: bool,
    stop: bool,
    status_is_dead: bool,
) -> bool {
    respawn_enabled && dead && !stop && status_is_dead
}

static mut DEAD: [bool; 8] = [false; 8];
static mut STOP: [bool; 8] = [false; 8];
static mut ENTRY_ID: usize = 0;
static mut DECREASING: [bool; 8] = [false; 8];
static mut INITIAL_STOCK_COUNT: [u64; 8] = [0; 8];

unsafe fn clear_lifecycle(entry: usize) {
    DEAD[entry] = false;
    STOP[entry] = false;
    DECREASING[entry] = false;
    INITIAL_STOCK_COUNT[entry] = 0;
}

/// Clear only the dedicated Giga Bowser lifecycle state. Unlike the
/// item-backed bosses, Giga Bowser is not reset by the shared runtime table.
/// This is bookkeeping-only; native fighter teardown remains engine-owned.
pub unsafe fn reset_match_state(entry_id: usize) {
    let entry = entry_id.min(7);
    let dead = DEAD[entry];
    let stop = STOP[entry];
    let decreasing = DECREASING[entry];
    let initial_stock_count = INITIAL_STOCK_COUNT[entry];
    if crate::debug::enabled() && (dead || stop || decreasing || initial_stock_count != 0) {
        crate::boss_log!(
            "[PB][GigaBowser][Reset] entry={} dead={} stop={} decreasing={} initial_stock_count={}",
            entry_id.min(7),
            dead,
            stop,
            decreasing,
            initial_stock_count
        );
    }
    ENTRY_ID = entry_id.min(7);
    clear_lifecycle(entry);
}

/// `GIGA_BOWSER_FAST`: how much faster his moves play. His own pace is a boss's: his jab hits on
/// frame 25 and his smash attacks on frames 33 to 58. A hair over 2, so the round rates his moves
/// set themselves are never mistaken for one set here.
const FAST_RATE: f32 = 2.0001;
/// `GIGA_BOWSER_FAST`: the climb his air up special starts with. The game's own 2.3 slows by 0.055
/// a frame, which climbs about 47 (his jump is about 50); this climbs about 80.
const FAST_UP_SPECIAL_LIFT: f32 = 3.0;

/// His attacks, specials and landings (a plain one holds him about 21 frames); he has no grab. Not
/// his up special, which needs its time to climb, or the jump and fall of his side special, whose
/// distance comes from their length.
fn is_fast_move(status: i32) -> bool {
    [
        *FIGHTER_STATUS_KIND_LANDING,
        *FIGHTER_STATUS_KIND_LANDING_LIGHT,
        *FIGHTER_STATUS_KIND_ATTACK,
        *FIGHTER_STATUS_KIND_ATTACK_DASH,
        *FIGHTER_STATUS_KIND_ATTACK_S3,
        *FIGHTER_STATUS_KIND_ATTACK_HI3,
        *FIGHTER_STATUS_KIND_ATTACK_LW3,
        *FIGHTER_STATUS_KIND_ATTACK_S4_START,
        *FIGHTER_STATUS_KIND_ATTACK_S4,
        *FIGHTER_STATUS_KIND_ATTACK_HI4_START,
        *FIGHTER_STATUS_KIND_ATTACK_HI4,
        *FIGHTER_STATUS_KIND_ATTACK_LW4_START,
        *FIGHTER_STATUS_KIND_ATTACK_LW4,
        *FIGHTER_STATUS_KIND_ATTACK_AIR,
        *FIGHTER_STATUS_KIND_LANDING_ATTACK_AIR,
        *FIGHTER_STATUS_KIND_LANDING_FALL_SPECIAL,
        *FIGHTER_STATUS_KIND_CLIFF_ATTACK,
        *FIGHTER_STATUS_KIND_DOWN_STAND_ATTACK,
        *FIGHTER_STATUS_KIND_SPECIAL_N,
        *FIGHTER_STATUS_KIND_SPECIAL_S,
        *FIGHTER_STATUS_KIND_SPECIAL_LW,
        *FIGHTER_KOOPA_STATUS_KIND_SPECIAL_LW_G,
        *FIGHTER_KOOPA_STATUS_KIND_SPECIAL_LW_A,
        *FIGHTER_KOOPA_STATUS_KIND_SPECIAL_LW_L,
        *FIGHTER_KOOPA_STATUS_KIND_SPECIAL_S_SQUAT,
        *FIGHTER_KOOPA_STATUS_KIND_SPECIAL_S_LANDING,
    ]
    .contains(&status)
}

/// The motion rate to set this frame, if any, and what to keep: (the rate set here, the move's own).
fn fast_rate(fast_move: bool, rate: f32, (ours, own): (f32, f32)) -> (Option<f32>, (f32, f32)) {
    if fast_move {
        // A new move, or the move changed its own speed.
        if rate != ours {
            return (Some(rate * FAST_RATE), (rate * FAST_RATE, rate));
        }
        (None, (ours, own))
    } else if ours != 0.0 && rate == ours {
        // He left the move without a new motion: back to its own speed.
        (Some(own), (0.0, 0.0))
    } else {
        (None, (0.0, 0.0))
    }
}

/// `GIGA_BOWSER_FAST`, once a frame: his moves at FAST_RATE times their speed, and his air up
/// special climbing from FAST_UP_SPECIAL_LIFT, slowing as the game's own does.
unsafe fn fast_moves(boma: *mut smash::app::BattleObjectModuleAccessor, entry: usize) {
    static mut RATE: [(f32, f32); 8] = [(0.0, 0.0); 8];
    static mut LIFT: [Option<f32>; 8] = [None; 8];
    let status = StatusModule::status_kind(boma);
    let (set, keep) = fast_rate(is_fast_move(status), MotionModule::rate(boma), RATE[entry]);
    RATE[entry] = keep;
    if let Some(rate) = set {
        MotionModule::set_rate(boma, rate);
    }
    if status != *FIGHTER_KOOPA_STATUS_KIND_SPECIAL_HI_A {
        LIFT[entry] = None;
        return;
    }
    let gravity = KineticModule::get_energy(boma, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
    let speed = KineticEnergy::get_speed_y(gravity as *mut smash::app::KineticEnergy);
    let slowing = WorkModule::get_param_float(
        boma,
        smash::hash40("param_special_hi"),
        smash::hash40("special_hi_ar_ay"),
    );
    let lift = LIFT[entry].map_or(FAST_UP_SPECIAL_LIFT, |lift| lift - slowing);
    LIFT[entry] = Some(lift);
    // The game's speed wins while it is higher (out of a jump), and once the climb is over.
    if lift > 0.0 && lift > speed {
        FighterKineticEnergyGravity::set_speed(gravity as *mut smash::app::FighterKineticEnergyGravity, lift);
    }
}

/// The game gives him no Final Smash of his own: a claimed Smash Ball turns B
/// on the ground into Bowser Bomb, Whirling Fortress, forward smash.
unsafe fn final_smash(
    fighter: &mut L2CFighterCommon,
    boma: *mut smash::app::BattleObjectModuleAccessor,
    fighter_manager: *mut smash::app::FighterManager,
) {
    let status = StatusModule::status_kind(boma);
    let down = [
        *FIGHTER_STATUS_KIND_DEAD,
        *FIGHTER_STATUS_KIND_REBIRTH,
        *FIGHTER_STATUS_KIND_STANDBY,
    ]
    .contains(&status);
    let can_act = StatusModule::situation_kind(boma) == *SITUATION_KIND_GROUND
        && WorkModule::is_enable_transition_term(
            boma,
            *FIGHTER_STATUS_TRANSITION_TERM_ID_CONT_SPECIAL_LW,
        );
    crate::final_smash::tick(
        fighter,
        ENTRY_ID,
        boma,
        boma,
        can_act,
        !down && !boss_helpers::is_operation_cpu_entry(fighter_manager, ENTRY_ID),
        &[
            *FIGHTER_STATUS_KIND_SPECIAL_LW,
            *FIGHTER_STATUS_KIND_SPECIAL_HI,
            *FIGHTER_STATUS_KIND_ATTACK_S4_START,
        ],
    );
}

extern "C" fn once_per_fighter_frame(fighter: &mut L2CFighterCommon) {
    unsafe {
        let lua_state = fighter.lua_state_agent;
        let module_accessor = smash::app::sv_system::battle_object_module_accessor(lua_state);
        crate::first_host_frame(module_accessor);
        let mut hud = crate::boss_hud::Frame::new(module_accessor);
        let fighter_kind = smash::app::utility::get_kind(module_accessor);

        // Giga Bowser is the native-fighter Result camera control. Keep this
        // observation read-only and run it before the shared quarantine exits
        // the fighter callback in Result mode.
        if fighter_kind == *FIGHTER_KIND_KOOPAG {
            crate::result_camera::observe_native_fighter_result_reference(module_accessor);
            crate::result_camera::pose_giga_bowser(module_accessor);
        }

        // Amiibo Figure Player and Classic staff roll share the same preview
        // scale. Giga Bowser is a native fighter, so there is no presentation
        // item — half scale is the viewer/credits size. Battle stages keep
        // his real scale.
        let stage_id = smash::app::stage::get_stage_id();
        if fighter_kind == *FIGHTER_KIND_KOOPAG
            && (stage_id == boss_helpers::STAGE_ID_AMIIBO_PREVIEW
                || boss_helpers::is_classic_staffroll_stage(stage_id))
        {
            if ModelModule::scale(module_accessor) != AMIIBO_PREVIEW_SCALE {
                ModelModule::set_scale(module_accessor, AMIIBO_PREVIEW_SCALE);
            }
            return;
        }

        // Giga Bowser uses its own fighter agent instead of the Mario-host
        // dispatcher. Apply the same post-match/result quarantine before any
        // damage, stock, or rebirth logic can touch a native result object.
        if crate::should_quarantine_boss_frame(module_accessor) {
            hud.keep();
            crate::finish_boss_transition_cleanup(module_accessor);
            return;
        }

        crate::ai_diagnostics::log_native_fighter(module_accessor);
        ENTRY_ID = (WorkModule::get_int(module_accessor, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID)
            as usize)
            .min(7);
        if fighter_kind == *FIGHTER_KIND_KOOPAG {
            if !boss_helpers::is_boss_nonbattle_stage(smash::app::stage::get_stage_id()) {
                let fighter_manager = boss_helpers::fighter_manager();
                if fighter_manager.is_null() {
                    return;
                }
                final_smash(fighter, module_accessor, fighter_manager);
                if CONFIG.options.giga_bowser_fast.unwrap_or(false) {
                    fast_moves(module_accessor, ENTRY_ID);
                }
                // His ground Whirling Fortress stops at the end of the floor. A pass-through
                // platform is short for him (he even starts a match on one), so there it carries
                // on past the end, into the air spin.
                if StatusModule::status_kind(module_accessor) == *FIGHTER_KOOPA_STATUS_KIND_SPECIAL_HI_G
                    && GroundModule::is_passable_ground(module_accessor)
                {
                    GroundModule::correct(
                        module_accessor,
                        smash::app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND),
                    );
                }
                // The cinematic entry plays Classic's boss entrance, which only Classic's boss
                // battle ends; otherwise he stays in it, unable to act, for the whole match.
                if sv_information::is_ready_go()
                    && StatusModule::status_kind(module_accessor) == *FIGHTER_STATUS_KIND_BOSS_ENTRY
                {
                    StatusModule::change_status_request_from_script(
                        module_accessor,
                        *FIGHTER_STATUS_KIND_WAIT,
                        false,
                    );
                    crate::boss_log!(
                        "[PB][GigaBowser] entry={} leaves his boss entrance at GO",
                        ENTRY_ID
                    );
                }
                if !uses_boss_battle_rules() {
                    return;
                }
                FighterManager::set_cursor_whole(fighter_manager, false);
                let training_mode = smash::app::smashball::is_training_mode();
                let respawn_enabled = crate::config::bosses_come_back();
                let status = StatusModule::status_kind(module_accessor);
                if sv_information::is_ready_go() == false {
                    clear_lifecycle(ENTRY_ID);
                    if FighterUtil::is_hp_mode(module_accessor) {
                        INITIAL_STOCK_COUNT[ENTRY_ID] = FighterInformation::stock_count(
                            FighterManager::get_fighter_information(
                                fighter_manager,
                                smash::app::FighterEntryID(ENTRY_ID as i32),
                            ),
                        );
                    }
                }
                if should_reset_respawn_lifecycle(
                    respawn_enabled,
                    status == *FIGHTER_STATUS_KIND_REBIRTH,
                ) {
                    clear_lifecycle(ENTRY_ID);
                    if FighterUtil::is_hp_mode(module_accessor) {
                        INITIAL_STOCK_COUNT[ENTRY_ID] =
                            boss_helpers::stock_count_entry(fighter_manager, ENTRY_ID);
                    }
                }
                if sv_information::is_ready_go() {
                    DamageModule::set_reaction_mul(module_accessor, 0.0);
                    DamageModule::set_reaction_mul_2nd(module_accessor, 0.0);
                    DamageModule::set_reaction_mul_4th(module_accessor, 0.0);
                }

                let hp = crate::party::hp(ENTRY_ID, CONFIG.options.giga_bowser_hp());
                // The game wipes the damage of a fighter that lost a stock.
                let out = status == *FIGHTER_STATUS_KIND_DEAD || status == *FIGHTER_STATUS_KIND_STANDBY;
                let damage = if out { hp } else { DamageModule::damage(module_accessor, 0) };
                hud.observe(module_accessor, Some(hp), damage);
                crate::boss_bar::observe_fighter(module_accessor, ENTRY_ID, hp, damage);
                let lifecycle_blocked = status == *FIGHTER_STATUS_KIND_DEAD
                    || status == *FIGHTER_STATUS_KIND_REBIRTH
                    || status == *FIGHTER_STATUS_KIND_STANDBY;
                if should_request_boss_hp_death(
                    training_mode,
                    FighterUtil::is_hp_mode(module_accessor),
                    DamageModule::damage(module_accessor, 0),
                    hp,
                    lifecycle_blocked,
                    STOP[ENTRY_ID],
                ) {
                    StatusModule::change_status_request_from_script(
                        module_accessor,
                        *FIGHTER_STATUS_KIND_DEAD,
                        true,
                    );
                }
                if !training_mode
                    && DamageModule::damage(module_accessor, 0) >= hp
                    && FighterUtil::is_hp_mode(module_accessor) == false
                    && StatusModule::status_kind(module_accessor) != *FIGHTER_STATUS_KIND_STANDBY
                    && STOP[ENTRY_ID]
                    && !respawn_enabled
                {
                    let x = 0.0;
                    let y = 0.0;
                    let z = 0.0;
                    let module_pos = Vector3f { x: x, y: y, z: z };
                    PostureModule::set_pos(module_accessor, &module_pos);
                    StatusModule::change_status_request_from_script(
                        module_accessor,
                        *FIGHTER_STATUS_KIND_STANDBY,
                        true,
                    );
                }
                // DECREASING[ENTRY_ID] FOR STAMINA MODE
                if StatusModule::status_kind(module_accessor) == 470
                    || StatusModule::status_kind(module_accessor) == 181
                {
                    if FighterUtil::is_hp_mode(module_accessor) && !training_mode {
                        if StatusModule::status_kind(module_accessor) != *FIGHTER_STATUS_KIND_DEAD {
                            if DECREASING[ENTRY_ID]
                                && FighterInformation::stock_count(
                                    FighterManager::get_fighter_information(
                                        fighter_manager,
                                        smash::app::FighterEntryID(ENTRY_ID as i32),
                                    ),
                                ) == 0
                            {
                                StatusModule::change_status_request_from_script(
                                    module_accessor,
                                    *FIGHTER_STATUS_KIND_DEAD,
                                    true,
                                );
                                INITIAL_STOCK_COUNT[ENTRY_ID] = 0;
                                DECREASING[ENTRY_ID] = false;
                            }
                            if DECREASING[ENTRY_ID]
                                && FighterInformation::stock_count(
                                    FighterManager::get_fighter_information(
                                        fighter_manager,
                                        smash::app::FighterEntryID(ENTRY_ID as i32),
                                    ),
                                ) != 0
                            {
                                StatusModule::change_status_request_from_script(
                                    module_accessor,
                                    *FIGHTER_STATUS_KIND_DEAD,
                                    true,
                                );
                            }
                            if FighterInformation::stock_count(
                                FighterManager::get_fighter_information(
                                    fighter_manager,
                                    smash::app::FighterEntryID(ENTRY_ID as i32),
                                ),
                            ) < INITIAL_STOCK_COUNT[ENTRY_ID]
                            {
                                DECREASING[ENTRY_ID] = true;
                            }
                        }
                    }
                }
                if StatusModule::status_kind(module_accessor) == *FIGHTER_STATUS_KIND_DEAD
                    && !training_mode
                {
                    DEAD[ENTRY_ID] = true;
                }
                if !training_mode || respawn_enabled {
                    if DEAD[ENTRY_ID] == true {
                        if should_latch_respawn_death(
                            respawn_enabled,
                            DEAD[ENTRY_ID],
                            STOP[ENTRY_ID],
                            StatusModule::status_kind(module_accessor) == *FIGHTER_STATUS_KIND_DEAD,
                        ) {
                            STOP[ENTRY_ID] = true;
                        }
                        if STOP[ENTRY_ID] == false && !respawn_enabled {
                            if FighterInformation::stock_count(
                                FighterManager::get_fighter_information(
                                    fighter_manager,
                                    smash::app::FighterEntryID(ENTRY_ID as i32),
                                ),
                            ) != 0
                                && StatusModule::status_kind(module_accessor)
                                    != *FIGHTER_STATUS_KIND_DEAD
                            {
                                StatusModule::change_status_request_from_script(
                                    module_accessor,
                                    *FIGHTER_STATUS_KIND_DEAD,
                                    true,
                                );
                            }
                            if FighterInformation::stock_count(
                                FighterManager::get_fighter_information(
                                    fighter_manager,
                                    smash::app::FighterEntryID(ENTRY_ID as i32),
                                ),
                            ) == 0
                                && StatusModule::status_kind(module_accessor)
                                    != *FIGHTER_STATUS_KIND_DEAD
                            {
                                StatusModule::change_status_request_from_script(
                                    module_accessor,
                                    *FIGHTER_STATUS_KIND_DEAD,
                                    true,
                                );
                                STOP[ENTRY_ID] = true;
                            }
                        }
                        if STOP[ENTRY_ID] == true {
                            if StatusModule::status_kind(module_accessor)
                                == *FIGHTER_STATUS_KIND_REBIRTH
                                && !respawn_enabled
                            {
                                StatusModule::change_status_request_from_script(
                                    module_accessor,
                                    *FIGHTER_STATUS_KIND_STANDBY,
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

/// Giga Bowser's colors 1 to 8 wear PB's copies c120 to c127 (Bosses/config.json): they carry
/// Bowser's voice bank for his taunts (his own c00 to c07 hang the match load with it) and keep
/// him apart from Bowser's Final Smash. A color a skin mod changes wears its own c00 to c07
/// instead, as ARCropolis can't put a skin's files into a copied slot (models crash). Colors past
/// 8 are a skin mod's own c08 and up.
pub const OWN_SLOTS: u8 = 120;

/// The game's fighter set-up: x0 is the record a fighter is made from, its fighter kind (i8) at
/// +8 and its costume at +0x19. The same code in 13.0.4 and 13.0.5.
const FIGHTER_SETUP: usize = 0x66dcf0;
const FIGHTER_SETUP_CODE: [u32; 8] = [
    0xd10143ff, 0xa90257f6, 0xa9034ff4, 0xa9047bfd, 0x910103fd, 0xaa0003f4, 0x39c02000, 0xaa0103f3,
];

/// The game's portrait path (x0 tagged ui_chara hash, w1 color, w2 image kind). The battle HUD
/// asks it by costume, so slots c120 to c127 come back to colors 0 to 7 and their portraits.
fn portrait_path() -> Option<usize> {
    match *crate::selection::TITLE_VERSION {
        (13, 0, 5) => Some(0x3238a70),
        // UI code sits 0x5b0 lower in 13.0.4.
        (13, 0, 4) => Some(0x32384c0),
        _ => None,
    }
}
const PORTRAIT_PATH_CODE: [u32; 8] = [
    0xd106c3ff, 0xa91667fc, 0xa9175ff8, 0xa91857f6, 0xa9194ff4, 0xa91a7bfd, 0x910683fd, 0xaa0003f4,
];

const UI_CHARA_KOOPAG: u64 = smash::hash40("ui_chara_koopag");

/// Colors 0 to 7 (bit N) a skin mod changes, set at boot.
static SKINNED: std::sync::OnceLock<u8> = std::sync::OnceLock::new();

/// Colors 0 to 7 with a folder `cN` under `fighter/koopag` in any enabled mod folder.
fn skinned_colors(mods: &std::path::Path) -> u8 {
    fn walk(dir: &std::path::Path, bits: &mut u8) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = entry.file_name();
            match name.to_str().and_then(|n| n.strip_prefix("c0")).and_then(|n| n.parse::<u8>().ok()) {
                Some(n) if n < 8 && name.len() == 3 => *bits |= 1 << n,
                _ => walk(&entry.path(), bits),
            }
        }
    }
    let mut bits = 0;
    for entry in std::fs::read_dir(mods).into_iter().flatten().flatten() {
        // ARCropolis skips folders whose name starts with a dot.
        if !entry.file_name().to_string_lossy().starts_with('.') {
            walk(&entry.path().join("fighter/koopag"), &mut bits);
        }
    }
    bits
}

fn own_slot(kind: i32, costume: u8, skinned: u8) -> Option<u8> {
    (kind == *FIGHTER_KIND_KOOPAG && costume < 8 && skinned & 1 << costume == 0).then(|| costume + OWN_SLOTS)
}

/// The image kinds the game has no portrait of his for. PB ships its own as
/// `chara_N_koopag_120`: under the usual `_00` they conflicted with every skin mod's.
const OWN_PORTRAITS: [u32; 3] = [2, 4, 7];

extern "C" {
    /// ARCropolis: false when neither the game nor an enabled mod has the file.
    fn arcrop_get_decompressed_size(hash: u64, out_size: &mut usize) -> bool;
}

/// The color of the portrait to show: this one's, else his first, else PB's.
fn portrait_color(ui_chara: u64, color: u32, kind: u32, exists: impl Fn(u32) -> bool) -> Option<u32> {
    if ui_chara & 0xFF_FFFF_FFFF != UI_CHARA_KOOPAG {
        return None;
    }
    let own = OWN_SLOTS as u32;
    let usual = if (own..own + 8).contains(&color) { color - own } else { color };
    let shown = [usual, 0].into_iter().find(|&c| exists(c));
    let path = shown.unwrap_or(if OWN_PORTRAITS.contains(&kind) { own } else { usual });
    (path != color).then_some(path)
}

#[skyline::hook(offset = FIGHTER_SETUP, inline)]
unsafe fn wear_own_slot(ctx: &skyline::hooks::InlineCtx) {
    let record = ctx.registers[0].x() as *mut u8;
    let skinned = SKINNED.get().copied().unwrap_or(0);
    if let Some(slot) = own_slot(*record.add(8) as i8 as i32, *record.add(0x19), skinned) {
        *record.add(0x19) = slot;
    }
}

#[skyline::hook(offset = portrait_path().expect("checked by install"), inline)]
unsafe fn own_slot_portrait(ctx: &mut skyline::hooks::InlineCtx) {
    let kind = ctx.registers[2].w();
    let exists = |color: u32| {
        let path = format!("ui/replace/chara/chara_{kind}/chara_{kind}_koopag_{color:02}.bntx");
        arcrop_get_decompressed_size(smash::hash40(&path), &mut 0)
    };
    if let Some(color) = portrait_color(ctx.registers[0].x(), ctx.registers[1].w(), kind, exists) {
        ctx.registers[1].set_w(color);
    }
}

/// Where the game asks if a file in a fighter's effect folder is the `.eff` to use (13.0.5). It
/// takes the first, and ARCropolis lists a skin's `ef_koopag_cNN.eff` before his own: the match
/// load then reads a file that never loads. One Slot Effects, which gives each color its own,
/// replaces this code, so ours stays off with it.
const EFFECT_FILE_CHECK: usize = 0x356064c;
const EFFECT_FILE_CHECK_CODE: [u32; 7] = [
    0xf9400d08, 0xd29b12a9, 0xf2a4c569, 0xf2c00069, 0x92409d08, 0xca090108, 0xb40145c8,
];
static COLOR_EFFECTS: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();

fn is_color_effect(file_name: u64) -> bool {
    let names = || (0..256).map(|c| smash::hash40(&format!("ef_koopag_c{c:02}.eff"))).collect();
    COLOR_EFFECTS.get_or_init(names).contains(&(file_name & 0xFF_FFFF_FFFF))
}

#[skyline::hook(offset = EFFECT_FILE_CHECK, inline)]
unsafe fn skip_color_effects(ctx: &mut skyline::hooks::InlineCtx) {
    // x8: the file's path, folder, name and extension. An empty extension is not `eff`.
    static NOT_EFF: [u64; 4] = [0; 4];
    if is_color_effect(*(ctx.registers[8].x() as *const u64).add(2)) {
        ctx.registers[8].set_x(NOT_EFF.as_ptr() as u64);
    }
}

/// A Ditto's fighter is made from a copy of its thrower's record, and Bowser has only c00 to c07
/// (on another slot the game reads a file that never loads). While a Ditto brings in his intro's
/// Bowser (boss_intro), Giga Bowser's record keeps a color Bowser has: Some(true) if it changed,
/// None if this entry's record is not his. `lend = false` puts his own back.
pub(crate) unsafe fn lend_bowser_color(entry: usize, lend: bool) -> Option<bool> {
    if *crate::selection::TITLE_VERSION != (13, 0, 5) {
        return None;
    }
    let record = crate::selection::setup_record(entry)?;
    if *record.add(8) as i8 as i32 != *FIGHTER_KIND_KOOPAG {
        return None;
    }
    let own = &mut (*&raw mut OWN_COLOR)[entry];
    let lent = match lend {
        true => bowser_color(*record.add(0x19)).inspect(|_| *own = *record.add(0x19)),
        false => (*record.add(0x19) < 8).then_some(*own),
    };
    if let Some(c) = lent {
        *record.add(0x19) = c;
    }
    Some(lent.is_some())
}

/// Giga Bowser's own slot, kept while his intro's Bowser borrows a color.
static mut OWN_COLOR: [u8; 8] = [0; 8];

/// PB's copies lend Bowser the same color; a skin mod's c08 and up lend Bowser's first.
fn bowser_color(color: u8) -> Option<u8> {
    match color {
        OWN_SLOTS..=127 => Some(color - OWN_SLOTS),
        8.. => Some(0),
        _ => None,
    }
}

/// Giga Bowser has no voice clips of his own; his slots carry Bowser's voice bank (config.json),
/// played lower.
const VOICE_PITCH: f32 = 0.8;

/// Smashline links its own copy of skyline_smash; both agents are the same game object.
unsafe fn agent(agent: &mut smashline::L2CAgentBase) -> &mut L2CAgentBase {
    &mut *(agent as *mut smashline::L2CAgentBase as *mut L2CAgentBase)
}

/// `own` is one of his own sounds, for a color without the voice bank (a skin on c00 to c07, or c08 and up).
unsafe fn voice(agent: &mut L2CAgentBase, sound: &str, own: &str) {
    if smash_script::macros::is_excute(agent) {
        smash_script::macros::PLAY_SE_REMAIN(agent, Hash40::new(sound));
        if SoundModule::is_playing(agent.module_accessor, Hash40::new(sound)) {
            SoundModule::set_se_pitch_ratio(agent.module_accessor, Hash40::new(sound), VOICE_PITCH);
        } else {
            smash_script::macros::PLAY_SE_REMAIN(agent, Hash40::new(own));
        }
    }
}

unsafe extern "C" fn sound_appeal_hi(script: &mut smashline::L2CAgentBase) {
    let agent = agent(script);
    // The breath and rumble of his roar.
    sv_animcmd::frame(agent.lua_state_agent, 45.0);
    voice(agent, "vc_koopa_attack07", "se_koopag_special_n01");
}

unsafe extern "C" fn sound_appeal_s(script: &mut smashline::L2CAgentBase) {
    let agent = agent(script);
    // Three of the five puffs from his head.
    for at in [33.0, 72.0, 109.0] {
        sv_animcmd::frame(agent.lua_state_agent, at);
        voice(agent, "vc_koopa_appeal02", "se_koopag_special_n03");
    }
}

unsafe extern "C" fn sound_appeal_lw(script: &mut smashline::L2CAgentBase) {
    let agent = agent(script);
    // The fist-raised lunge at the foe, frames 64 to 90.
    sv_animcmd::frame(agent.lua_state_agent, 63.0);
    voice(agent, "vc_koopa_attack06", "se_koopag_nailswing01");
}

pub fn install() {
    Agent::new("koopag")
        .on_start(crate::note_host_start)
        .on_end(crate::boss_hud::fighter_end)
        .on_line(Main, once_per_fighter_frame)
        .acmd("sound_appealhir", sound_appeal_hi, Priority::Low)
        .acmd("sound_appealhil", sound_appeal_hi, Priority::Low)
        .acmd("sound_appealsr", sound_appeal_s, Priority::Low)
        .acmd("sound_appealsl", sound_appeal_s, Priority::Low)
        .acmd("sound_appeallwr", sound_appeal_lw, Priority::Low)
        .acmd("sound_appeallwl", sound_appeal_lw, Priority::Low)
        .install();

    let skinned = *SKINNED.get_or_init(|| skinned_colors(std::path::Path::new("sd:/ultimate/mods")));
    println!("[PB][GigaBowser] colors on his own c00..c07 (skin mods): {skinned:#010b}");
    let matches = |offset: usize, code: &[u32]| unsafe {
        let at = (skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize + offset) as *const u32;
        code.iter().enumerate().all(|(i, &word)| at.add(i).read() == word)
    };
    if matches(EFFECT_FILE_CHECK, &EFFECT_FILE_CHECK_CODE) {
        skyline::install_hook!(skip_color_effects);
    } else {
        println!("[PB][GigaBowser] effect file check differs (One Slot Effects?); per-color effects left to it");
    }
    if !matches(FIGHTER_SETUP, &FIGHTER_SETUP_CODE) {
        println!("[PB][GigaBowser] fighter set-up code differs; own costume slots off");
        return;
    }
    skyline::install_hook!(wear_own_slot);
    match portrait_path() {
        Some(at) if matches(at, &PORTRAIT_PATH_CODE) => { skyline::install_hook!(own_slot_portrait); }
        _ => println!("[PB][GigaBowser] portrait path code differs; HUD portraits by costume"),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        fast_rate, giga_bowser_uses_boss_battle_rules, should_latch_respawn_death, FAST_RATE,
        should_request_boss_hp_death, should_reset_respawn_lifecycle,
    };

    #[test]
    fn duplicate_giga_bowsers_keep_independent_death_and_stock_state() {
        unsafe {
            super::DEAD[1] = true;
            super::STOP[1] = true;
            super::INITIAL_STOCK_COUNT[1] = 3;
            super::clear_lifecycle(0);
            assert!(super::DEAD[1]);
            assert!(super::STOP[1]);
            assert_eq!(super::INITIAL_STOCK_COUNT[1], 3);
            assert!(!super::DEAD[0]);
            assert!(!super::STOP[0]);
            super::clear_lifecycle(1);
        }
    }

    #[test]
    fn fast_moves_double_each_rate_the_move_sets_and_undo_it_when_he_leaves() {
        // A move at its own speed, then slowed by its script to 0.5, then back to 1.0.
        let (set, kept) = fast_rate(true, 1.0, (0.0, 0.0));
        assert_eq!(set, Some(FAST_RATE));
        assert_eq!(fast_rate(true, FAST_RATE, kept), (None, kept));
        let (set, kept) = fast_rate(true, 0.5, kept);
        assert_eq!(set, Some(0.5 * FAST_RATE));
        let (set, kept) = fast_rate(true, 1.0, kept);
        assert_eq!(set, Some(FAST_RATE));
        // Out of the move: a new motion keeps its own rate; the same motion goes back to its own.
        assert_eq!(fast_rate(false, 1.0, kept), (None, (0.0, 0.0)));
        assert_eq!(fast_rate(false, FAST_RATE, kept), (Some(1.0), (0.0, 0.0)));
    }

    #[test]
    fn giga_bowser_normal_disables_boss_battle_rules() {
        assert!(
            giga_bowser_uses_boss_battle_rules(false),
            "default false is Classic/boss-battle mode"
        );
        assert!(
            !giga_bowser_uses_boss_battle_rules(true),
            "true is vanilla hacked-in koopag: knockback, stocks, ignore BOSS_RESPAWN"
        );
    }

    #[test]
    fn boss_respawn_does_not_disable_hp_threshold_death() {
        assert!(should_request_boss_hp_death(
            false, false, 600.0, 600.0, false, false
        ));
        assert!(!should_request_boss_hp_death(
            true, false, 600.0, 600.0, false, false
        ));
        assert!(!should_request_boss_hp_death(
            false, true, 600.0, 600.0, false, false
        ));
        assert!(!should_request_boss_hp_death(
            false, false, 600.0, 600.0, true, false
        ));
    }

    #[test]
    fn boss_respawn_lifecycle_resets_once_rebirth_begins() {
        assert!(should_latch_respawn_death(true, true, false, true));
        assert!(!should_latch_respawn_death(true, true, true, true));
        assert!(should_reset_respawn_lifecycle(true, true));
        assert!(!should_reset_respawn_lifecycle(false, true));
        assert!(!should_reset_respawn_lifecycle(true, false));
    }

    #[test]
    fn only_per_color_effect_files_are_skipped() {
        for name in ["ef_koopag_c00.eff", "ef_koopag_c17.eff", "ef_koopag_c127.eff"] {
            assert!(super::is_color_effect(0xAB << 40 | smash::hash40(name)), "{name}");
        }
        for name in ["ef_koopag.eff", "ef_koopa_c17.eff", "ef_koopag_c17.effno"] {
            assert!(!super::is_color_effect(smash::hash40(name)), "{name}");
        }
    }

    #[test]
    fn giga_bowser_colors_wear_pb_copies_unless_a_skin_mod_changes_them() {
        use super::{bowser_color, own_slot, portrait_color, skinned_colors, OWN_SLOTS, UI_CHARA_KOOPAG};
        use smash::lib::lua_const::*;
        let koopag = *FIGHTER_KIND_KOOPAG;
        for color in 0..8u8 {
            let slot = own_slot(koopag, color, 0).unwrap();
            assert_eq!(slot, OWN_SLOTS + color);
            // Tagged hash, as the game passes it.
            assert_eq!(portrait_color(0xc1005d << 40 | UI_CHARA_KOOPAG, slot as u32, 1, |_| true), Some(color as u32));
            assert_eq!(portrait_color(UI_CHARA_KOOPAG, color as u32, 1, |_| true), None);
            // Lent to his intro's Bowser: the same color.
            assert_eq!(bowser_color(slot), Some(color));
            assert_eq!(bowser_color(color), None);
        }
        // A skinned color, a skin mod's own colors past 8, results (already moved), another fighter.
        assert_eq!(own_slot(koopag, 6, 1 << 6), None);
        assert_eq!(own_slot(koopag, 5, 1 << 6), Some(OWN_SLOTS + 5));
        assert_eq!(own_slot(koopag, 8, 0), None);
        assert_eq!(own_slot(koopag, OWN_SLOTS, 0), None);
        assert_eq!(own_slot(*FIGHTER_KIND_KOOPA, 0, 0), None);
        assert_eq!(portrait_color(UI_CHARA_KOOPAG, 8, 1, |_| true), None);
        assert_eq!(portrait_color(smash::hash40("ui_chara_koopa"), 120, 1, |_| true), None);
        // A color without a portrait shows his first, or PB's where nothing has that one either.
        assert_eq!(portrait_color(UI_CHARA_KOOPAG, 121, 4, |c| c == 0), Some(0));
        assert_eq!(portrait_color(UI_CHARA_KOOPAG, 0, 4, |c| c == 0), None);
        assert_eq!(portrait_color(UI_CHARA_KOOPAG, 0, 4, |_| false), Some(120));
        assert_eq!(portrait_color(UI_CHARA_KOOPAG, 5, 4, |_| false), Some(120));
        assert_eq!(portrait_color(UI_CHARA_KOOPAG, 5, 9, |_| false), None);
        // Bowser lacks a skin mod's c08 and up: he borrows his first.
        assert_eq!(bowser_color(8), Some(0));
        assert_eq!(bowser_color(21), Some(0));

        let mods = std::env::temp_dir().join(format!("pb_skinned_{}", std::process::id()));
        for dir in [
            "Dry/fighter/koopag/model/body/c06",
            "Dry/fighter/koopag/model/body/c08",
            "Moveset/fighter/koopag/motion/body/c00",
            ".Off/fighter/koopag/model/body/c01",
            "Bowser/fighter/koopa/model/body/c02",
            "Odd/fighter/koopag/model/body/c003",
        ] {
            std::fs::create_dir_all(mods.join(dir)).unwrap();
        }
        assert_eq!(skinned_colors(&mods), 1 << 6 | 1);
        std::fs::remove_dir_all(&mods).unwrap();
        assert_eq!(skinned_colors(&mods), 0);
    }
}
