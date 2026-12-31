//! Boss Final Smashes. A boss that breaks a Smash Ball credits its hidden host
//! with the game's Final Smash flag. We take that flag away (the host must not
//! run Mario Finale), make the boss glow, and on B run the boss's signature
//! move with a cinematic camera. Each boss passes the statuses of its move.
use crate::{boss_helpers, config::CONFIG, MAX_FIGHTERS};
use smash::app::{lua_bind::*, sv_information, BattleObjectModuleAccessor as Boma};
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40, Vector4f};
use smash_script::lua_args;

const POWER: f32 = 1.5;
const RETRY: u16 = 6; // re-request a step that has not started every N frames
const GIVE_UP: u16 = 30; // then skip it
const ZOOM_FRAMES: u16 = 50;
const MAX_FRAMES: u16 = 1800; // 30 s safety net
// In the fighter info's data (13.0.4 and 13.0.5): the fighter has an FS Meter, and its fill (0 to 100).
const HAS_METER: usize = 0x95;
const METER: usize = 0x1a4;

#[derive(Clone, Copy)]
struct Fs {
    ready: bool,
    active: bool,
    steps: [i32; 4],
    len: u8,
    step: u8,
    started: bool,
    wait: u16,
    frames: u16,
}

impl Fs {
    const NEW: Self = Self {
        ready: false,
        active: false,
        steps: [0; 4],
        len: 0,
        step: 0,
        started: false,
        wait: 0,
        frames: 0,
    };
}

// Only touched from fighter frames, which run on one thread.
static mut FS: [Fs; MAX_FIGHTERS] = [Fs::NEW; MAX_FIGHTERS];

pub fn reset(entry: usize) {
    if entry < MAX_FIGHTERS {
        unsafe { FS[entry] = Fs::NEW };
    }
}

/// Empties the FS Meter rule's meter: while it is full the game hands out its Final Smash again,
/// with the cue and the tint, on every frame the flag is gone. `remove` takes the meter away for
/// the battle, from a boss that can't use it.
unsafe fn empty_meter(entry: usize, remove: bool) {
    if !matches!(*crate::selection::TITLE_VERSION, (13, 0, 4..=5)) {
        return;
    }
    let info = boss_helpers::fighter_information_entry(boss_helpers::fighter_manager(), entry);
    let data = if info.is_null() { 0 } else { ((info as usize + 8) as *const usize).read() };
    if data != 0 {
        ((data + METER) as *mut f32).write(0.0);
        if remove {
            ((data + HAS_METER) as *mut u8).write(0);
        }
    }
}

/// For a boss with no Final Smash to give: the host must not run its own, nor fill a meter.
pub unsafe fn none(host: *mut Boma, entry: usize) {
    WorkModule::off_flag(host, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL);
    WorkModule::off_flag(host, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_AVAILABLE);
    empty_meter(entry, true);
}

/// Run once per frame just before the boss reads its move inputs. `can_act`
/// is the boss's own "ready for a new move" flag, `live` is false for a CPU
/// boss or a defeated one. Returns true while the Final Smash owns the boss:
/// the caller then skips its move inputs.
pub unsafe fn tick(
    fighter: &mut L2CFighterCommon,
    entry: usize,
    host: *mut Boma,
    boss: *mut Boma,
    can_act: bool,
    live: bool,
    steps: &[i32],
) -> bool {
    tick_with(fighter, entry, host, boss, can_act, live, steps, || false)
}

/// `tick` for a boss that may run its own Final Smash: `custom` starts it
/// (Master Hand and Crazy Hand's Finder) and says whether it did. Then only
/// the cinematic plays here and `steps` are the fallback.
pub unsafe fn tick_with(
    fighter: &mut L2CFighterCommon,
    entry: usize,
    host: *mut Boma,
    boss: *mut Boma,
    can_act: bool,
    live: bool,
    steps: &[i32],
    custom: impl FnOnce() -> bool,
) -> bool {
    if entry >= MAX_FIGHTERS || host.is_null() || boss.is_null() {
        return false;
    }
    // The host must never run its own Final Smash (Mario Finale, or Giga Bowser's after the
    // boss's one): B starts it while the game still marks it available.
    let native = WorkModule::is_flag(host, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL);
    if native {
        WorkModule::off_flag(host, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL);
        WorkModule::off_flag(host, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_AVAILABLE);
    }
    // The game's rainbow aura comes a few frames after the ball and outlives a KO; the boss's
    // own glow shows the charge.
    fighter.clear_lua_stack();
    lua_args!(fighter, true);
    smash::app::sv_animcmd::FT_REMOVE_FINAL_AURA(fighter.lua_state_agent);
    fighter.clear_lua_stack();
    let fs = &mut *(&raw mut FS[entry]);
    if !CONFIG.options.boss_final_smash.unwrap_or(true)
        || boss_helpers::is_operation_cpu_entry(boss_helpers::fighter_manager(), entry)
    {
        empty_meter(entry, true);
        return false;
    }
    if native || !live || fs.ready || fs.active {
        empty_meter(entry, false);
    }
    if !live {
        if fs.active {
            finish(fighter, entry, boss, "boss down");
        } else if fs.ready {
            ColorBlendModule::cancel_main_color(boss, 0);
            fs.ready = false;
        }
        return false;
    }
    if !fs.ready && !fs.active {
        if native && sv_information::is_ready_go() {
            fs.ready = true;
            fs.frames = 0;
            crate::boss_log!("[PB][Final] entry={entry} broke a Smash Ball");
        }
        return false;
    }
    fs.frames = fs.frames.saturating_add(1);
    if !fs.active {
        glow(boss, fs.frames);
        if can_act && ControlModule::check_button_trigger(host, *CONTROL_PAD_BUTTON_SPECIAL) {
            let own = custom();
            if own || !steps.is_empty() {
                begin(fighter, fs, boss, if own { &[] } else { steps });
                crate::boss_log!("[PB][Final] entry={entry} start custom={own} steps={:?}", &fs.steps[..fs.len as usize]);
                return !own;
            }
        }
        return false;
    }
    if fs.len == 0 {
        // The boss runs its own move: only end the cinematic.
        if fs.frames >= ZOOM_FRAMES {
            finish(fighter, entry, boss, "done");
        }
        return false;
    }
    run(fighter, entry, fs, boss, can_act);
    true
}

unsafe fn begin(fighter: &mut L2CFighterCommon, fs: &mut Fs, boss: *mut Boma, steps: &[i32]) {
    let len = steps.len().min(fs.steps.len());
    fs.steps[..len].copy_from_slice(&steps[..len]);
    fs.len = len as u8;
    fs.step = 0;
    fs.started = false;
    fs.wait = 0;
    fs.frames = 0;
    fs.active = true;
    ColorBlendModule::cancel_main_color(boss, 0);
    if len > 0 {
        StatusModule::change_status_request_from_script(boss, fs.steps[0], true);
    }
    smash_script::macros::CAM_ZOOM_IN_arg5(fighter, 6.0, 0.0, 1.6, 0.0, 0.0);
    smash_script::macros::EFFECT(
        fighter,
        Hash40::new("sys_bg_criticalhit"),
        Hash40::new("top"),
        0, 7, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, false,
    );
    CameraModule::req_quake(fighter.module_accessor, *CAMERA_QUAKE_KIND_L);
}

unsafe fn run(fighter: &mut L2CFighterCommon, entry: usize, fs: &mut Fs, boss: *mut Boma, can_act: bool) {
    if fs.frames == ZOOM_FRAMES {
        smash_script::macros::EFFECT_OFF_KIND(fighter, Hash40::new("sys_bg_criticalhit"), true, false);
        smash_script::macros::CAM_ZOOM_OUT(fighter);
    }
    HitModule::set_whole(boss, smash::app::HitStatus(*HIT_STATUS_INVINCIBLE), 0);
    AttackModule::set_power_mul(boss, POWER);
    if fs.frames >= MAX_FRAMES {
        finish(fighter, entry, boss, "timeout");
        return;
    }
    let want = fs.steps[fs.step as usize];
    if !fs.started {
        // The boss has left its idle pose or is in the move: the step began.
        if StatusModule::status_kind(boss) == want || !can_act {
            fs.started = true;
            return;
        }
        fs.wait += 1;
        if fs.wait < GIVE_UP {
            if fs.wait % RETRY == 0 {
                StatusModule::change_status_request_from_script(boss, want, true);
            }
            return;
        }
        crate::boss_log!("[PB][Final] entry={entry} step {} never started", fs.step);
    } else if !can_act {
        return;
    }
    // The step is over (or was skipped): next one, or the end.
    fs.step += 1;
    if fs.step >= fs.len {
        finish(fighter, entry, boss, "done");
        return;
    }
    fs.started = false;
    fs.wait = 0;
    StatusModule::change_status_request_from_script(boss, fs.steps[fs.step as usize], true);
}

unsafe fn finish(fighter: &mut L2CFighterCommon, entry: usize, boss: *mut Boma, why: &str) {
    let fs = &mut *(&raw mut FS[entry]);
    if fs.frames < ZOOM_FRAMES {
        smash_script::macros::EFFECT_OFF_KIND(fighter, Hash40::new("sys_bg_criticalhit"), true, false);
        smash_script::macros::CAM_ZOOM_OUT(fighter);
    }
    if fs.len > 0 {
        HitModule::set_whole(boss, smash::app::HitStatus(*HIT_STATUS_NORMAL), 0);
        AttackModule::set_power_mul(boss, 1.0);
    }
    *fs = Fs::NEW;
    crate::boss_log!("[PB][Final] entry={entry} end ({why})");
}

/// A slow golden pulse while the boss holds the charge. The gold goes in the
/// first colour: any colour in the second one flattens the model to one tone.
unsafe fn glow(boss: *mut Boma, frames: u16) {
    let t = (frames as f32 * 0.1).sin() * 0.5 + 0.5;
    let gold = Vector4f { x: 1.0, y: 0.85, z: 0.3, w: 0.15 + 0.2 * t };
    let none = Vector4f { x: 0.0, y: 0.0, z: 0.0, w: 0.0 };
    ColorBlendModule::set_main_color(boss, &gold, &none, 0.6, 0.6, 0, true);
}
