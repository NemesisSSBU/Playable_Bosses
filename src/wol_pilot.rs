//! The pad of World of Light's playable Master Hand. The item (kind 422) has no AI: it reads a
//! controller, always Player 1's. The hooks below answer those reads instead for a CPU's hand,
//! from its own pilot, and for another player's hand, from that player's controller, so every
//! hand flies, turns and attacks with its own scripts.
use parking_lot::Mutex;
use smash::app::{lua_bind::*, sv_information, sv_math, BattleObjectModuleAccessor as Boma};
use smash::lib::lua_const::*;

use crate::MAX_FIGHTERS;

extern "C" {
    #[link_name = "\u{1}_ZN3app4item16self_param_floatENS_8ItemKindEN3phx6Hash40E"]
    fn self_param_float(kind: i32, param: u64) -> f32;
}

#[derive(Clone, Copy, Default)]
struct Pad {
    /// The hand whose controller reads are answered.
    item: usize,
    /// A player's host whose controller the hand reads instead of the fields below.
    host: usize,
    x: f32,
    y: f32,
    press: i32,
    release: i32,
    /// Button held down (the finger gun aims while held).
    held: i32,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Step {
    /// Hover at a distance before the next move.
    #[default]
    Rest,
    /// Fly to where the chosen move reaches the target.
    Approach,
    /// The move is out.
    Attack,
}

#[derive(Clone, Copy, Default)]
struct Pilot {
    step: Step,
    frames: i32,
    rest: i32,
    mv: usize,
    side: f32,
    holding: bool,
}

/// Where to press a button, relative to the target: `x` back from it, `y` above it.
struct Move {
    special: bool,
    stick: (f32, f32),
    x: f32,
    y: f32,
}

const fn mv(special: bool, stick: (f32, f32), x: f32, y: f32) -> Move {
    Move { special, stick, x, y }
}

/// The eight moves a player has (attack, then special: neutral, up, side, down). The hand's
/// origin is at its lower edge, so most moves reach above it: the gun fires 45 up.
const MOVES: [Move; 8] = [
    mv(false, (0.0, 0.0), 35.0, -15.0), // finger flick
    mv(false, (0.0, 1.0), 0.0, 45.0),   // drill
    mv(false, (1.0, 0.0), 45.0, -15.0), // slap
    mv(false, (0.0, -1.0), 0.0, 50.0),  // palm crush
    mv(true, (0.0, 0.0), 90.0, -36.0),  // finger gun
    mv(true, (0.0, 1.0), 80.0, 25.0),   // iron ball
    mv(true, (1.0, 0.0), 90.0, -15.0),  // chakrams
    mv(true, (0.0, -1.0), 0.0, 60.0),   // finger laser
];
const GUN: usize = 4;
/// Where the hand hovers between moves.
const REST_X: f32 = 75.0;
const REST_Y: f32 = 35.0;
/// Close enough to the spot for the chosen move.
const NEAR: f32 = 12.0;
/// Attack from wherever the hand is after this many frames: the spot may be out of reach.
const LATE: i32 = 75;

static PADS: Mutex<[Pad; MAX_FIGHTERS]> =
    Mutex::new([Pad { item: 0, host: 0, x: 0.0, y: 0.0, press: -1, release: -1, held: -1 }; MAX_FIGHTERS]);
static mut PILOTS: [Pilot; MAX_FIGHTERS] =
    [Pilot { step: Step::Rest, frames: 0, rest: 30, mv: 0, side: 1.0, holding: false }; MAX_FIGHTERS];

/// What `object` reads: its pilot's pad, or the controller of `object` itself or of the player
/// whose hand it is.
fn pad(object: *mut Boma) -> (Option<Pad>, *mut Boma) {
    match PADS.lock().iter().find(|p| p.item != 0 && p.item == object as usize) {
        Some(p) if p.host != 0 => (None, p.host as *mut Boma),
        Some(p) => (Some(*p), object),
        None => (None, object),
    }
}

#[skyline::hook(replace = ControlModule::get_stick_x)]
unsafe fn stick_x(item: *mut Boma) -> f32 {
    let (pad, from) = pad(item);
    pad.map_or_else(|| original!()(from), |p| p.x)
}

#[skyline::hook(replace = ControlModule::get_stick_y)]
unsafe fn stick_y(item: *mut Boma) -> f32 {
    let (pad, from) = pad(item);
    pad.map_or_else(|| original!()(from), |p| p.y)
}

#[skyline::hook(replace = ControlModule::is_stick_side)]
unsafe fn stick_side(item: *mut Boma) -> bool {
    let (pad, from) = pad(item);
    pad.map_or_else(|| original!()(from), |p| p.x.abs() > p.y.abs())
}

#[skyline::hook(replace = ControlModule::check_button_trigger)]
unsafe fn button_trigger(item: *mut Boma, button: i32) -> bool {
    let (pad, from) = pad(item);
    pad.map_or_else(|| original!()(from, button), |p| p.press == button)
}

#[skyline::hook(replace = ControlModule::check_button_release)]
unsafe fn button_release(item: *mut Boma, button: i32) -> bool {
    let (pad, from) = pad(item);
    pad.map_or_else(|| original!()(from, button), |p| p.release == button)
}

#[skyline::hook(replace = ControlModule::check_button_on)]
unsafe fn button_on(item: *mut Boma, button: i32) -> bool {
    let (pad, from) = pad(item);
    pad.map_or_else(|| original!()(from, button), |p| p.press == button || p.held == button)
}

pub fn install() {
    skyline::install_hooks!(stick_x, stick_y, stick_side, button_trigger, button_release, button_on);
}

/// A player's hand other than Player 1's reads that player's controller.
pub fn follow(entry: usize, item: *mut Boma, host: *mut Boma) {
    if entry < MAX_FIGHTERS {
        PADS.lock()[entry] = Pad { item: item as usize, host: host as usize, ..Pad::default() };
    }
}

/// Lets go of the pad: the hand is gone, or a player has it.
pub fn clear(entry: usize) {
    if entry < MAX_FIGHTERS {
        PADS.lock()[entry].item = 0;
        unsafe { PILOTS[entry] = Pilot { rest: 30, ..Pilot::default() } };
    }
}

/// The stick that flies toward `d`, slower when close, at most `max`. Less than half does nothing.
fn steer(d: f32, max: f32) -> f32 {
    if d.abs() < 3.0 { 0.0 } else { (d.abs() / 20.0).max(0.5).min(max).copysign(d) }
}

/// The nearest opponent's fighter and where to aim: at a World of Light hand rather than its
/// hidden host, which only follows the hand while it flies.
unsafe fn nearest_opponent(entry: usize, x: f32, y: f32) -> Option<(*mut Boma, f32, f32)> {
    let team = TeamModule::team_no(crate::party::host(entry)?);
    (0..MAX_FIGHTERS)
        .filter(|&e| e != entry)
        .filter_map(|e| Some((e, crate::party::host(e)?)))
        .filter(|&(_, h)| {
            TeamModule::team_no(h) != team
                && ![*FIGHTER_STATUS_KIND_DEAD, *FIGHTER_STATUS_KIND_STANDBY, *FIGHTER_STATUS_KIND_REBIRTH]
                    .contains(&StatusModule::status_kind(h))
        })
        .map(|(e, h)| {
            let body = crate::playable_masterhand::hand(e).unwrap_or(h);
            (h, PostureModule::pos_x(body), PostureModule::pos_y(body))
        })
        .min_by(|a, b| (a.1 - x).hypot(a.2 - y).total_cmp(&(b.1 - x).hypot(b.2 - y)))
}

/// One frame of a CPU's hand: decides what its controller does. `level` is the boss strength
/// (0 to 10): a weaker hand rests longer between moves.
pub unsafe fn tick(entry: usize, item: *mut Boma, level: f32, live: bool) {
    if entry >= MAX_FIGHTERS || item.is_null() || !live || !sv_information::is_ready_go() {
        return clear(entry);
    }
    let p = &mut *(&raw mut PILOTS[entry]);
    let mut out = Pad { item: item as usize, host: 0, x: 0.0, y: 0.0, press: -1, release: -1, held: -1 };
    let (x, y, lr) = (PostureModule::pos_x(item), PostureModule::pos_y(item), PostureModule::lr(item));
    let status = StatusModule::status_kind(item);
    let turning = status == *ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_TURN || status == *ITEM_STATUS_KIND_TURN;
    let free = status == *ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_WAIT
        || status == *ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_MOVE
        || status == *ITEM_STATUS_KIND_WAIT;
    let Some((target, tx, mut ty)) = nearest_opponent(entry, x, y) else {
        *p = Pilot { rest: 30, mv: p.mv, ..Pilot::default() };
        PADS.lock()[entry] = out;
        return;
    };
    if crate::aim::floor_below(target, tx, ty).is_none() {
        ty = ty.max(0.0); // do not follow a falling fighter under the stage
    }
    let (dx, dy) = (tx - x, ty - y);
    // Two World of Light hands start on one spot: right on top counts as facing, or it turns forever.
    let facing = dx * lr > 0.0 || dx.abs() < 1.0;
    p.frames += 1;

    // Past this the hand turns around, so it backs off from its target more slowly.
    static mut TURN_STICK: f32 = 0.0;
    if TURN_STICK == 0.0 {
        TURN_STICK = self_param_float(*ITEM_KIND_PLAYABLE_MASTERHAND, smash::hash40("turn_run_stick_x")).abs();
    }
    let fly = |gx: f32, gy: f32| {
        let back = if facing { (TURN_STICK - 0.05).max(0.1) } else { 1.0 };
        let sx = steer(gx - x, 1.0);
        (if sx * lr < 0.0 { sx.clamp(-back, back) } else { sx }, steer(gy - y, 1.0))
    };
    match p.step {
        Step::Rest if turning => {}
        Step::Rest => {
            p.side = if dx > 0.0 { -1.0 } else { 1.0 };
            (out.x, out.y) = if facing { fly(tx + p.side * REST_X, ty + REST_Y) } else { (dx.signum(), 0.0) };
            if free && p.frames >= p.rest {
                // Never the same move twice in a row.
                let pick = sv_math::rand(smash::hash40("fighter"), MOVES.len() as i32 - 1) as usize;
                p.mv = (p.mv + 1 + pick) % MOVES.len();
                p.step = Step::Approach;
                p.frames = 0;
            }
        }
        Step::Approach if turning => {}
        Step::Approach => {
            let m = &MOVES[p.mv];
            let (gx, gy) = (tx + p.side * m.x, ty + m.y);
            let there = (gx - x).abs() < NEAR && (gy - y).abs() < NEAR;
            if free && (there || p.frames > LATE) && (facing || m.x == 0.0) {
                out.press = if m.special { *CONTROL_PAD_BUTTON_SPECIAL } else { *CONTROL_PAD_BUTTON_ATTACK };
                (out.x, out.y) = (m.stick.0 * lr, m.stick.1);
                p.holding = p.mv == GUN;
                p.step = Step::Attack;
                p.frames = 0;
            } else if !facing && m.x != 0.0 {
                out.x = dx.signum();
            } else {
                (out.x, out.y) = fly(gx, gy);
            }
        }
        Step::Attack => {
            if p.frames > 4 && free {
                p.step = Step::Rest;
                p.frames = 0;
                p.holding = false;
                let slower = ((10.0 - level.clamp(0.0, 10.0)) * 9.0) as i32;
                p.rest = 15 + sv_math::rand(smash::hash40("fighter"), 45) + slower;
            } else if p.mv == GUN {
                // Aim along the finger, then let go to fire.
                (out.x, out.y) = fly(tx + p.side * MOVES[GUN].x, ty + MOVES[GUN].y);
                if p.frames > 30 && (dy + MOVES[GUN].y).abs() < 6.0 || p.frames > 90 {
                    out.release = *CONTROL_PAD_BUTTON_SPECIAL;
                    p.holding = false;
                }
            } else if status == *ITEM_PLAYABLE_MASTERHAND_STATUS_KIND_YUBI_BEAM {
                (out.x, out.y) = (steer(dx, 1.0), 0.0);
            }
        }
    }
    out.held = if p.holding { *CONTROL_PAD_BUTTON_SPECIAL } else { -1 };
    PADS.lock()[entry] = out;
}

#[cfg(test)]
mod tests {
    use super::{steer, MOVES, NEAR};

    #[test]
    fn steers_toward_the_spot_and_stops_there() {
        assert_eq!(steer(100.0, 1.0), 1.0);
        assert_eq!(steer(-100.0, 0.4), -0.4);
        assert_eq!(steer(2.0, 1.0), 0.0);
        assert_eq!(steer(-4.0, 1.0), -0.5);
        assert!(NEAR > 3.0 && MOVES.iter().all(|m| m.x >= 0.0));
    }
}
