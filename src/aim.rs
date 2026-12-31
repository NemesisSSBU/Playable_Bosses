//! Stick control for the boss moves the game aims on its own. A human boss's
//! move plays natively until the stick is first pushed; from then on the stick
//! decides: projectiles fly where it points, jumps land where it slides them,
//! charges run the way it faces, floating attacks go where it carries the boss,
//! and Dharkon's tentacles strike where it aims. Writing the game's target
//! position does not work: the game rewrites it every frame from the target.
//! Master Hand's Finger Gun is aimed with the right stick instead.
use crate::centipede::turn_toward;
use smash::{
    app::{lua_bind::*, sv_battle_object as bo, BattleObjectModuleAccessor as Boma},
    lib::lua_const::*,
    phx::{Hash40, Vector2f, Vector3f, Vector4f},
};
use std::sync::Mutex;

extern "C" {
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10dead_rangeEP9lua_State"]
    fn dead_range(lua_state: u64) -> Vector4f;
}

const HELD: f32 = 0.25; // squared stick length, as for the centipede

#[derive(Clone, Copy, PartialEq)]
enum Ctl {
    Slide, // the stick moves the boss sideways, only over ground
    Fly,   // the stick moves the boss anywhere in the box
    Face,  // the stick turns the boss before a charge
    Mirror, // a homing charge runs to the side Face picked
    Aim,   // the stick moves the point Dharkon's tentacles strike
    Carry, // the stick shifts a flight path the game redraws every frame
}

#[derive(Clone, Copy)]
struct Own {
    on: bool,
    started: bool, // the move's first frame has been seen
    base_y: f32,   // height the move started at
    lo: f32,       // floor under the boss at the start, left and right edge
    hi: f32,
    x: f32,
    y: f32,
    aim: Option<(f32, f32)>,
    face: f32, // side the stick picked during Face, 0 if none
}

#[derive(Clone, Copy)]
struct Shot {
    entry: usize,
    id: u32,
    st: i32,
    x: f32,
    y: f32,
    ang: f32,
    speed: f32,
    spin: Option<f32>, // sprite angle minus heading, for shots drawn along their path
}

struct State {
    boss: [Own; 8],
    shots: Vec<Shot>,
}

const IDLE: Own = Own { on: false, started: false, base_y: 0., lo: 0., hi: 0., x: 0., y: 0., aim: None, face: 0. };
static STATE: Mutex<State> = Mutex::new(State { boss: [IDLE; 8], shots: Vec::new() });

/// (control, units per frame, only once risen above the starting height:
/// a jump once airborne, a drill once it climbs off screen for its fall)
unsafe fn boss_rule(kind: i32, st: i32) -> Option<(Ctl, f32, bool)> {
    let t = [
        (*ITEM_KIND_GANONBOSS, *ITEM_GANONBOSS_STATUS_KIND_ATTACK_BIG_JUMP, Ctl::Slide, 3.0, true),
        (*ITEM_KIND_GANONBOSS, *ITEM_GANONBOSS_STATUS_KIND_ATTACK_BIG_JUMP_END, Ctl::Slide, 3.0, true),
        (*ITEM_KIND_GANONBOSS, *ITEM_GANONBOSS_STATUS_KIND_ATTACK_JUMP_SLASH_EXEC, Ctl::Slide, 3.0, true),
        (*ITEM_KIND_GANONBOSS, *ITEM_GANONBOSS_STATUS_KIND_ATTACK_LASER_BEAM_HOLD, Ctl::Face, 0.0, false),
        (*ITEM_KIND_GANONBOSS, *ITEM_GANONBOSS_STATUS_KIND_ATTACK_LASER_BEAM_LOOP, Ctl::Slide, 1.5, false),
        (*ITEM_KIND_GALLEOM, *ITEM_GALLEOM_STATUS_KIND_LARGE_JUMP_MAIN, Ctl::Slide, 3.0, true),
        (*ITEM_KIND_GALLEOM, *ITEM_GALLEOM_STATUS_KIND_RUSH_TRANSFORM, Ctl::Face, 0.0, false),
        (*ITEM_KIND_GALLEOM, *ITEM_GALLEOM_STATUS_KIND_RUSH_CHARGE, Ctl::Face, 0.0, false),
        (*ITEM_KIND_DRACULA, *ITEM_DRACULA_STATUS_KIND_ATTACK_RUSH_START, Ctl::Face, 0.0, false),
        (*ITEM_KIND_DRACULA, *ITEM_DRACULA_STATUS_KIND_ATTACK_RUSH_MAIN, Ctl::Mirror, 0.0, false),
        (*ITEM_KIND_MASTERHAND, *ITEM_MASTERHAND_STATUS_KIND_DRILL_START, Ctl::Slide, 1.25, true),
        (*ITEM_KIND_MASTERHAND, *ITEM_MASTERHAND_STATUS_KIND_DRILL_ATTACK, Ctl::Slide, 1.25, true),
        (*ITEM_KIND_CRAZYHAND, *ITEM_CRAZYHAND_STATUS_KIND_DRILL_START, Ctl::Slide, 2.5, true),
        (*ITEM_KIND_CRAZYHAND, *ITEM_CRAZYHAND_STATUS_KIND_DRILL_ATTACK, Ctl::Slide, 2.5, true),
        (*ITEM_KIND_MASTERHAND, *ITEM_MASTERHAND_STATUS_KIND_PAA_TSUBUSHI_HOMING, Ctl::Slide, 2.5, false),
        // Through the charge and shots only the fireballs follow the stick; the hand is free again for the punch.
        (*ITEM_KIND_MASTERHAND, *ITEM_MASTERHAND_STATUS_KIND_ENERGY_SHOT_RUSH, Ctl::Fly, 1.0, false),
        (*ITEM_KIND_MASTERHAND, *ITEM_MASTERHAND_STATUS_KIND_HIKOUKI, Ctl::Carry, 1.1, false),
        (*ITEM_KIND_CRAZYHAND, *ITEM_CRAZYHAND_STATUS_KIND_HIKOUKI, Ctl::Carry, 2.0, false),
        (*ITEM_KIND_KIILA, *ITEM_KIILA_STATUS_KIND_CRUSH_DOWN_LOOP, Ctl::Fly, 2.5, false),
        (*ITEM_KIND_KIILA, *ITEM_KIILA_STATUS_KIND_STATIC_MISSILE_START, Ctl::Fly, 2.0, false),
        (*ITEM_KIND_KIILA, *ITEM_KIILA_STATUS_KIND_STATIC_MISSILE_LOOP, Ctl::Fly, 2.0, false),
        (*ITEM_KIND_MARX, *ITEM_MARX_STATUS_KIND_ATTACK_FACET_EYE_LASER_START, Ctl::Fly, 1.5, false),
        (*ITEM_KIND_MARX, *ITEM_MARX_STATUS_KIND_ATTACK_FACET_EYE_LASER, Ctl::Fly, 1.5, false),
        (*ITEM_KIND_DARZ, *ITEM_DARZ_STATUS_KIND_PIERCE_START, Ctl::Aim, 3.0, false),
        (*ITEM_KIND_DARZ, *ITEM_DARZ_STATUS_KIND_PIERCE_LOOP, Ctl::Aim, 3.0, false),
    ];
    t.iter().find(|r| r.0 == kind && r.1 == st).map(|r| (r.2, r.3, r.4))
}

/// Projectiles the stick steers: (lowest cruise speed, turn degrees/frame, sprite follows heading)
unsafe fn shot_rule(kind: i32) -> Option<(f32, f32, bool)> {
    if kind == *ITEM_KIND_GANONBOSSSHOT2 {
        Some((1.6, 5.0, false))
    } else if kind == *ITEM_KIND_GALLEOMMISSILE {
        Some((2.5, 6.0, false))
    } else if kind == *ITEM_KIND_LIOLEUSBOSSSHOT {
        Some((4.0, 5.0, true))
    } else if kind == *ITEM_KIND_MARXCHASEEYE {
        Some((2.0, 6.0, false))
    } else if kind == *ITEM_KIND_MASTERHANDENERGYSHOT {
        Some((2.0, 2.5, false))
    } else {
        None
    }
}

/// Still flying the way it was when the player took it over; a hit or an
/// explosion changes the status and hands the shot back to the game.
unsafe fn in_flight(kind: i32, st: i32, taken: i32) -> bool {
    if kind == *ITEM_KIND_GANONBOSSSHOT2 {
        st == *ITEM_GANONBOSSSHOT2_STATUS_KIND_STRAIGHT_MOVE
            || st == *ITEM_GANONBOSSSHOT2_STATUS_KIND_TARGET_HOMING_MOVE
    } else if kind == *ITEM_KIND_GALLEOMMISSILE {
        st == taken && st != *ITEM_GALLEOMMISSILE_STATUS_KIND_TAKE_FROM_POCKET
    } else {
        st == taken
    }
}

/// Where `ray` from `from` first meets the stage.
pub(crate) unsafe fn ray_hit(host: *mut Boma, from: Vector2f, ray: Vector2f) -> Option<Vector2f> {
    // The game's Vector2f fills 16 bytes: it reads and writes all of them, past a plain `Vector2f`.
    let zero = Vector2f { x: 0., y: 0. };
    let (from, ray, mut hit) = ([from, zero], [ray, zero], [zero; 2]);
    GroundModule::ray_check_hit_pos(host, from.as_ptr(), ray.as_ptr(), hit.as_mut_ptr(), true).then_some(hit[0])
}

/// Height of the ground or platform under x, so a steered jump never lands off stage.
pub(crate) unsafe fn floor_below(host: *mut Boma, x: f32, y: f32) -> Option<f32> {
    ray_hit(host, Vector2f { x, y: y.max(0.) + 60. }, Vector2f { x: 0., y: -400. }).map(|hit| hit.y)
}

/// Left and right edge of the floor reachable sideways from x (within 300).
unsafe fn floor_span(host: *mut Boma, x: f32, y: f32) -> (f32, f32) {
    span(x, |x| floor_below(host, x, y).is_some())
}

/// Sideways range a sliding boss may use: the floor nearest `x` within 300,
/// widened to include `x` itself, since a big boss can start past a ledge.
fn span(x: f32, has: impl Fn(f32) -> bool) -> (f32, f32) {
    let Some(near) = (0..=60).flat_map(|i| [x - 5.0 * i as f32, x + 5.0 * i as f32]).find(|&p| has(p)) else {
        return (x, x);
    };
    let (mut lo, mut hi) = (near, near);
    while lo > x - 300.0 && has(lo - 5.0) {
        lo -= 5.0;
    }
    while hi < x + 300.0 && has(hi + 5.0) {
        hi += 5.0;
    }
    (lo.min(x), hi.max(x))
}

/// Left, right, bottom, top a flying boss may use: the clamp Galeem, Dharkon
/// and Marx already fly in, so a steered move goes no further than flight.
fn stage_box(dr: Vector4f) -> (f32, f32, f32, f32) {
    crate::boss_helpers::dead_range_clamp_box(dr.x, dr.y, dr.z, dr.w)
}

/// `v` limited to the box, or to `cur` where that is already outside it, so a
/// boss a move carried off the box is never snapped back in. Never panics.
fn keep_in(v: f32, cur: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo.min(cur)).min(hi.max(cur))
}

fn in_box(b: (f32, f32, f32, f32), x: f32, y: f32, cur: (f32, f32)) -> (f32, f32) {
    (keep_in(x, cur.0, b.0, b.1), keep_in(y, cur.1, b.2, b.3))
}

pub unsafe fn tick(entry: usize, lua: u64, host: *mut Boma, boss: *mut Boma, human: bool) {
    let n = entry & 7;
    if host.is_null() {
        return;
    }
    let mut s = STATE.lock().unwrap();
    if !human || boss.is_null() {
        CARRY.lock().unwrap()[n] = NO_CARRY;
        GUN.lock().unwrap()[n] = NO_GUN;
        s.boss[n] = IDLE;
        s.shots.retain(|t| t.entry != n);
        return;
    }
    let kind = smash::app::utility::get_kind(&mut *boss);
    let st = StatusModule::status_kind(boss);
    let gun = finger_gun(n, kind, st, host, boss);
    let (sx, sy) = gun.unwrap_or((ControlModule::get_stick_x(host), ControlModule::get_stick_y(host)));
    let held = sx * sx + sy * sy > HELD;
    // A player's gun does not home in on its target.
    let rule = if gun.is_some() { Some((Ctl::Fly, 1.0, false)) } else { boss_rule(kind, st) };
    if !matches!(rule, Some((Ctl::Carry, _, _))) {
        CARRY.lock().unwrap()[n] = NO_CARRY;
    }
    let own = &mut s.boss[n];
    let pos = *PostureModule::pos(boss);
    match rule {
        Some((Ctl::Face, _, _)) => {
            if sx.abs() > 0.5 {
                own.face = sx.signum();
            }
            if sx.abs() > 0.5 && sx.signum() != PostureModule::lr(boss) {
                PostureModule::set_lr(boss, sx.signum());
                PostureModule::update_rot_y_lr(boss);
                crate::boss_log!("[PB][Aim] entry={n} kind={kind} st={st} faces {}", sx.signum());
            }
        }
        Some((ctl @ (Ctl::Slide | Ctl::Fly), speed, air)) => {
            // Measure the floor once, on the move's first frame: a ground ray
            // during Galleom's take-off crashes the game.
            if !own.started {
                let (lo, hi) = if ctl == Ctl::Slide { floor_span(host, pos.x, pos.y) } else { (pos.x, pos.x) };
                *own = Own { started: true, base_y: pos.y, lo, hi, ..IDLE };
            }
            // Slide waits for a sideways push so holding up does not freeze the
            // jump, and a jump is left alone until it has left the ground.
            let push = if ctl == Ctl::Slide { sx.abs() > 0.5 } else { held || gun.is_some() };
            let free = !air || pos.y > own.base_y + 4.0;
            if !own.on && push && free {
                (own.on, own.x, own.y) = (true, pos.x, pos.y);
                crate::boss_log!("[PB][Aim] entry={n} kind={kind} st={st} player steers from ({:.1},{:.1})", pos.x, pos.y);
            }
            if own.on {
                if ctl == Ctl::Slide {
                    if free {
                        own.x = (own.x + sx * speed).max(own.lo).min(own.hi);
                    }
                    own.y = pos.y; // the game keeps the jump's height
                } else if held || gun.is_some() {
                    let b = stage_box(dead_range(lua));
                    (own.x, own.y) = in_box(b, own.x + sx * speed, own.y + sy * speed, (own.x, own.y));
                }
                PostureModule::set_pos(boss, &Vector3f { x: own.x, y: own.y, z: pos.z });
            }
        }
        // The game redraws the paper plane from its own path every frame, so
        // the stick's offset is added where it does that, in `carry_pos`.
        Some((Ctl::Carry, speed, _)) => {
            let b = stage_box(dead_range(lua));
            let mut all = CARRY.lock().unwrap();
            let c = &mut all[n];
            if c.boss != boss as usize || c.st != st {
                *c = Carry { boss: boss as usize, st, b, ..NO_CARRY };
            }
            c.writes = 0;
            if held {
                let w = b.1 - b.0;
                c.x = (c.x + sx * speed).max(-w).min(w);
                c.y = (c.y + sy * speed).max(b.2 - b.3).min(b.3 - b.2);
            }
        }
        // Dracula's rush re-aims at its target when it starts and homes in on
        // it. If the player picked the other side, play its movement mirrored.
        Some((Ctl::Mirror, _, _)) => {
            if !own.started {
                let flip = own.face != 0.0 && own.face != PostureModule::lr(boss);
                let (lo, hi) = if flip { floor_span(host, pos.x, pos.y) } else { (pos.x, pos.x) };
                *own = Own { started: true, on: flip, lo, hi, x: pos.x, ..IDLE };
                if flip {
                    crate::boss_log!("[PB][Aim] entry={n} kind={kind} st={st} charges the other way from {:.1}", pos.x);
                }
            } else if own.on {
                own.x = (2.0 * own.x - pos.x).max(own.lo).min(own.hi);
                PostureModule::set_pos(boss, &Vector3f { x: own.x, y: pos.y, z: pos.z });
            }
        }
        Some((Ctl::Aim, _, _)) | None => {
            let aim = own.aim;
            *own = Own { aim, ..IDLE };
        }
    }
    let aiming = matches!(rule, Some((Ctl::Aim, _, _)));
    children(&mut s, n, lua, host, boss, sx, sy, held, aiming);
}

#[derive(Clone, Copy)]
struct Carry {
    boss: usize,
    st: i32,
    writes: u8, // the game's position writes since `tick`
    x: f32,     // offset the stick has added
    y: f32,
    last: (f32, f32), // last position written with the offset
    b: (f32, f32, f32, f32),
}
const NO_CARRY: Carry = Carry { boss: 0, st: 0, writes: 0, x: 0.0, y: 0.0, last: (f32::NAN, f32::NAN), b: (0.0, 0.0, 0.0, 0.0) };
static CARRY: Mutex<[Carry; 8]> = Mutex::new([NO_CARRY; 8]);

/// After `tick` the game writes the paper plane's position twice through
/// `set_pos_2d`: first where it is (nudged), then its own path, and the second
/// is what gets drawn, so the offset goes on there. An axis set to what this
/// hook wrote last is the game keeping it, not moving it.
#[skyline::hook(replace = PostureModule::set_pos_2d)]
unsafe fn carry_pos(boss: *mut Boma, p: *const Vector2f) {
    let mut q = *p;
    if let Ok(mut all) = CARRY.lock() {
        if let Some(c) = all.iter_mut().find(|c| c.boss != 0 && c.boss == boss as usize) {
            c.writes = c.writes.saturating_add(1);
            if c.writes >= 2 && (c.x != 0.0 || c.y != 0.0) && StatusModule::status_kind(boss) == c.st {
                let x = if q.x == c.last.0 { q.x } else { q.x + c.x };
                let y = if q.y == c.last.1 { q.y } else { q.y + c.y };
                (q.x, q.y) = in_box(c.b, x, y, (q.x, q.y));
                c.last = (q.x, q.y);
            }
        }
    }
    original!()(boss, &q)
}

#[derive(Clone, Copy)]
struct Gun {
    boss: usize,
    id: u32,
    st: i32,
    on: bool,  // a player's shot, until the finger is level again
    now: f32,   // degrees from level, down is positive
    stick: f32, // the right stick, smoothed; up is positive
    back: f32,  // degrees a frame while it turns back to level
    turn: f32,  // how much of a turn to the other side is left, from 1 down to 0
    held: u8, // frames until a push of the stick that aimed no longer counts as an attack
}
const NO_GUN: Gun = Gun { boss: 0, id: 0, st: -1, on: false, now: 0.0, stick: 0.0, back: 0.0, turn: 0.0, held: 0 };
static GUN: Mutex<[Gun; 8]> = Mutex::new([NO_GUN; 8]);
const GUN_TURN: f32 = 2.5; // degrees a frame with the stick pushed all the way
const GUN_PUSH: f32 = 0.15; // how fast the finger follows a stick being pushed,
const GUN_EASE: f32 = 0.25; // and one being let go
const GUN_DEAD: f32 = 0.15;
const GUN_RETURN: f32 = 8.0;
const GUN_SWING: f32 = 12.0; // frames to turn round
const GUN_LET_GO: u8 = 10; // the game buffers a push this long

/// One axis of a stick from the pad, without the middle, where it is never quite still.
fn live(v: f32) -> f32 {
    ((v.abs() - GUN_DEAD).max(0.0) / (1.0 - GUN_DEAD)).min(1.0).copysign(v)
}

/// The stick as the finger feels it. It follows the real one the way a thumb moves, so a key,
/// which is all the way down in a single frame, still speeds up and slows down smoothly.
fn gun_stick(stick: f32, up: f32) -> f32 {
    let up = live(up);
    let pushing = stick * up >= 0.0 && up.abs() > stick.abs();
    let next = stick + (up - stick) * if pushing { GUN_PUSH } else { GUN_EASE };
    if up == 0.0 && next.abs() < 0.02 { 0.0 } else { next }
}

/// Where the finger points a frame later: slow and exact with the stick near the middle, and
/// settling rather than stopping dead at straight up and straight down.
fn gun_angle(now: f32, stick: f32) -> f32 {
    let room = 90.0 + now * stick.signum();
    now - (stick * stick * GUN_TURN).min(room * 0.2).copysign(stick)
}

/// Whether a player is aiming the Finger Gun.
pub(crate) fn gun_aimed(entry: usize) -> bool {
    GUN.lock().unwrap()[entry & 7].on
}

/// Whether the right stick is held, or only just let go, from aiming the Finger Gun.
pub(crate) fn gun_stick_held(entry: usize) -> bool {
    GUN.lock().unwrap()[entry & 7].held > 0
}

/// Turn the Finger Gun with the right stick, level until it is pushed. Returns how far the hand
/// drifts this frame: the left stick flies it as always, from the wind-up until he is free again.
unsafe fn finger_gun(n: usize, kind: i32, st: i32, host: *mut Boma, boss: *mut Boma) -> Option<(f32, f32)> {
    let aiming = st == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START || st == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_HOMING;
    let firing = st == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU;
    let mut g = GUN.lock().unwrap()[n];
    let over = !aiming && !firing; // the finger turns back
    if kind != *ITEM_KIND_MASTERHAND || (over && !g.on && g.held == 0 && g.turn == 0.0) {
        GUN.lock().unwrap()[n] = NO_GUN;
        return None;
    }
    let [left, (rx, ry)] = sticks(n);
    let pushed = rx * rx + ry * ry > HELD;
    if g.boss != boss as usize || (st != g.st && st == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_START) {
        g = Gun { boss: boss as usize, id: (*boss).battle_object_id, ..NO_GUN };
    }
    g.st = st;
    g.held = if pushed && (!over || g.held > 0) { GUN_LET_GO } else { g.held.saturating_sub(1) };
    if over && g.held > 0 {
        ControlModule::clear_command(host, true);
    }
    // Pushed clearly to the other side, the hand turns round.
    let lr = PostureModule::lr(boss);
    if !over && rx * lr < -0.7 && rx.abs() > ry.abs() {
        PostureModule::set_lr(boss, -lr);
        PostureModule::update_rot_y_lr(boss);
        g.turn = 1.0 - g.turn;
    }
    if g.turn > 0.0 {
        g.turn = (g.turn - 1.0 / GUN_SWING).max(0.0);
        // He is drawn on his new side at once: turn him back by what is left.
        let y = PostureModule::lr(boss) * 90.0 * ((g.turn * std::f32::consts::PI).cos() - 1.0);
        PostureModule::set_rot(boss, &Vector3f { x: PostureModule::rot_x(boss, 0), y, z: PostureModule::rot_z(boss, 0) }, 0);
    }
    g.on |= !over; // from the first frame, or the game locks on to the target
    let ending = st == *ITEM_MASTERHAND_STATUS_KIND_YUBIDEPPOU_END;
    // Between two shots of a volley the hand passes through the end status for a frame.
    let back = over && !(ending && MotionModule::frame(boss) <= 2.0);
    if g.on && back {
        g.back = (g.back + 2.0).min(g.now.abs() * 0.2).clamp(1.0, GUN_RETURN);
        g.now = turn_toward(g.now, 0.0, g.back);
        g.on = ending || (g.now != 0.0 && st == *ITEM_MASTERHAND_STATUS_KIND_DEBUG_WAIT);
    } else if g.on {
        g.stick = gun_stick(g.stick, ry);
        g.now = gun_angle(g.now, g.stick);
    }
    GUN.lock().unwrap()[n] = g;
    if g.on && (!over || g.now != 0.0) {
        // The game only tilts the finger while homing and firing; `gun_tilt` puts the angle in.
        ModelModule::set_joint_rotate(
            boss,
            Hash40::new("rot"),
            &Vector3f { x: g.now, y: 0.0, z: 0.0 },
            smash::app::MotionNodeRotateCompose { _address: *MOTION_NODE_ROTATE_COMPOSE_NONE as u8 },
            smash::app::MotionNodeRotateOrder { _address: *MOTION_NODE_ROTATE_ORDER_XYZ as u8 },
        );
    }
    // His flight takes over again 10 frames before the end.
    let drifts = !over || (ending && g.on && MotionModule::frame(boss) < MotionModule::end_frame(boss) - 10.0);
    drifts.then(|| crate::mastercrazy::drift_master(n, (live(left.0), live(left.1))))
}

/// Each player's inputs as the game read them this frame: buttons, left stick, right stick.
static mut INPUTS: [[i8; 8]; 8] = [[0; 8]; 8];

/// Both sticks, -1 to 1. A replay has them only in the inputs the game recorded.
unsafe fn sticks(n: usize) -> [(f32, f32); 2] {
    if *crate::selection::TITLE_VERSION != (13, 0, 5) {
        return crate::selection::pad_sticks(n);
    }
    let [.., lx, ly, rx, ry] = INPUTS[n].map(|v| v as f32 / 127.0);
    [(lx, ly), (rx, ry)]
}

/// Turns a player's pad into the 8 bytes the game plays and records each frame. The right stick
/// has two of them that stay 0: it becomes an attack, and overwrites the left stick. While the
/// Finger Gun is out, record both sticks as they are.
#[skyline::hook(offset = 0x1750dd0)]
unsafe fn map_inputs(map: *mut u8, player: i32, out: *mut [i8; 8], pad: *const *const f32, first: bool) {
    original!()(map, player, out, pad, first);
    if pad.is_null() || !(0..8).contains(&player) || GUN.lock().unwrap()[player as usize].boss == 0 {
        return;
    }
    let pad = *pad.add(2);
    for (byte, stick) in [(4, 4), (5, 5), (6, 8), (7, 9)] {
        (*out)[byte] = (*pad.add(stick) * 127.0) as i8;
    }
}

/// A fighter takes its player's inputs, live or from a replay.
#[skyline::hook(offset = 0x3f7280, inline)]
unsafe fn take_inputs(ctx: &mut skyline::hooks::InlineCtx) {
    let player = *((ctx.registers[19].x() + 8) as *const i32);
    if let Some(inputs) = (*(&raw mut INPUTS)).get_mut(player as usize) {
        *inputs = ctx.registers[21].x().to_le_bytes().map(|v| v as i8);
    }
}

/// The game tilts Master Hand's finger toward its target: keep the player's angle and place instead.
#[skyline::hook(replace = ModelModule::set_joint_rotate)]
unsafe fn gun_tilt(
    boss: *mut Boma,
    joint: Hash40,
    rot: *const Vector3f,
    compose: smash::app::MotionNodeRotateCompose,
    order: smash::app::MotionNodeRotateOrder,
) {
    let mut rot = rot;
    let mut own = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    if joint.hash == smash::hash40("rot") {
        if let Ok(all) = GUN.lock() {
            if let Some(g) = all.iter().find(|g| g.boss != 0 && g.boss == boss as usize) {
                if g.on {
                    own.x = g.now;
                    rot = &own;
                    // It has just moved the hand toward the target too: take that back.
                    let main = *KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN;
                    let back = Vector3f { x: -KineticModule::get_sum_speed_x(boss, main), y: -KineticModule::get_sum_speed_y(boss, main), z: 0.0 };
                    PostureModule::add_pos(boss, &back);
                }
            }
        }
    }
    original!()(boss, joint, rot, compose, order)
}

unsafe fn item_owner(id: u32) -> u32 {
    let manager = crate::boss_helpers::item_manager();
    if manager.is_null() {
        return 0;
    }
    (0..ItemManager::get_num_of_active_item_all(manager).min(256))
        .map(|i| ItemManager::get_active_item(manager, i) as *mut smash::app::Item)
        .find(|&item| !item.is_null() && Item::get_battle_object_id(item) as u32 == id)
        .map_or(0, |item| Item::owner_id(item) as u32)
}

/// Each bullet is given its angle as it appears.
#[skyline::hook(replace = crate::mastercrazy::action)]
unsafe fn gun_shot(shot: *mut Boma, action: i32, value: f32) {
    let mut value = value;
    if !shot.is_null()
        && (action == *ITEM_MASTERHANDBULLET_ACTION_SET_ANGLE || action == *ITEM_MASTERHANDBULLET_ACTION_SET_ANGLE_DELAY)
        && smash::app::utility::get_kind(&mut *shot) == *ITEM_KIND_MASTERHANDBULLET
    {
        let owner = item_owner((*shot).battle_object_id);
        if let Some(g) = GUN.lock().unwrap().iter().find(|g| g.on && g.id == owner) {
            // A bullet's angle always turns counterclockwise; the finger's is down on both sides.
            value = -g.now * PostureModule::lr(shot);
        }
        crate::boss_log!("[PB][Aim] bullet of {owner:x} angle={value:.1}");
    }
    original!()(shot, action, value)
}

pub fn install() {
    skyline::install_hooks!(carry_pos, gun_tilt, gun_shot);
    if *crate::selection::TITLE_VERSION == (13, 0, 5) {
        skyline::install_hooks!(map_inputs, take_inputs);
    }
}

/// Steer the boss's projectiles and point Dharkon's tentacles.
unsafe fn children(s: &mut State, n: usize, lua: u64, host: *mut Boma, boss: *mut Boma, sx: f32, sy: f32, held: bool, aiming: bool) {
    let manager = crate::boss_helpers::item_manager();
    if manager.is_null() {
        return;
    }
    let boss_id = (*boss).battle_object_id;
    let host_id = (*host).battle_object_id;
    let stick_ang = sy.atan2(sx).to_degrees();
    let mut alive: [u32; 32] = [0; 32];
    let mut alive_n = 0;
    let mut tentacles: [*mut Boma; 8] = [core::ptr::null_mut(); 8];
    let mut tentacle_n = 0;
    for i in 0..ItemManager::get_num_of_active_item_all(manager).min(256) {
        let item = ItemManager::get_active_item(manager, i) as *mut smash::app::Item;
        if item.is_null() {
            continue;
        }
        let id = Item::get_battle_object_id(item) as u32;
        let owner = Item::owner_id(item) as u32;
        if id == 0 || (owner != boss_id && owner != host_id) || !bo::is_active(id) {
            continue;
        }
        let b = bo::module_accessor(id);
        if b.is_null() {
            continue;
        }
        let kind = smash::app::utility::get_kind(&mut *b);
        let st = StatusModule::status_kind(b);
        if kind == *ITEM_KIND_DARZPIERCE {
            // Tentacles hunt their target until they lock and thrust.
            if st != *ITEM_DARZPIERCE_STATUS_KIND_PIERCE
                && st != *ITEM_DARZPIERCE_STATUS_KIND_PIERCE_END
                && tentacle_n < tentacles.len()
            {
                tentacles[tentacle_n] = b;
                tentacle_n += 1;
            }
            continue;
        }
        let Some((cruise, turn, spins)) = shot_rule(kind) else { continue };
        let slot = s.shots.iter().position(|t| t.id == id);
        if let Some(k) = slot {
            if !in_flight(kind, st, s.shots[k].st) {
                s.shots.swap_remove(k);
                continue;
            }
        }
        let k = match slot {
            Some(k) => k,
            None => {
                let vx = KineticModule::get_sum_speed_x(b, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
                let vy = KineticModule::get_sum_speed_y(b, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
                let v = (vx * vx + vy * vy).sqrt();
                // Leave it to the game until the stick is pushed while it is
                // really flying (not still in a hand, and not mid-explosion).
                let flying = v > 0.5 || kind == *ITEM_KIND_MARXCHASEEYE;
                if !held || !flying || !in_flight(kind, st, st) || s.shots.len() >= 32 {
                    continue;
                }
                let p = *PostureModule::pos(b);
                let ang = if v > 0.5 { vy.atan2(vx).to_degrees() } else { stick_ang };
                let spin = spins.then(|| PostureModule::rot_z(b, 0) - ang);
                s.shots.push(Shot { entry: n, id, st, x: p.x, y: p.y, ang, speed: v.max(cruise), spin });
                crate::boss_log!("[PB][Aim] entry={n} steers shot kind={kind} id={id:x} st={st} speed={:.2}", v.max(cruise));
                s.shots.len() - 1
            }
        };
        if alive_n < alive.len() {
            alive[alive_n] = id;
            alive_n += 1;
        }
        let t = &mut s.shots[k];
        if held {
            t.ang = turn_toward(t.ang, stick_ang, turn);
        }
        let (sin, cos) = t.ang.to_radians().sin_cos();
        t.x += t.speed * cos;
        t.y += t.speed * sin;
        let z = PostureModule::pos_z(b);
        PostureModule::set_pos(b, &Vector3f { x: t.x, y: t.y, z });
        if let Some(off) = t.spin {
            let rot = Vector3f { x: PostureModule::rot_x(b, 0), y: PostureModule::rot_y(b, 0), z: t.ang + off };
            PostureModule::set_rot(b, &rot, 0);
        }
    }
    // Shots that vanished (hit the blast zone, despawned) are forgotten.
    s.shots.retain(|t| t.entry != n || alive[..alive_n].contains(&t.id));

    let own = &mut s.boss[n];
    if !aiming && tentacle_n == 0 {
        own.aim = None;
        return;
    }
    if held {
        let (ax, ay) = own.aim.unwrap_or_else(|| {
            // Start from the game's own target, so the first push nudges the strike.
            (
                WorkModule::get_float(boss, *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_X),
                WorkModule::get_float(boss, *ITEM_INSTANCE_WORK_FLOAT_TARGET_POS_Y),
            )
        });
        own.aim = Some(in_box(stage_box(dead_range(lua)), ax + sx * 3.0, ay + sy * 3.0, (ax, ay)));
    }
    let Some((ax, ay)) = own.aim else { return };
    for &b in &tentacles[..tentacle_n] {
        let p = *PostureModule::pos(b);
        let rot = Vector3f {
            x: PostureModule::rot_x(b, 0),
            y: PostureModule::rot_y(b, 0),
            z: (ay - p.y).atan2(ax - p.x).to_degrees(),
        };
        PostureModule::set_rot(b, &rot, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::{in_box, stage_box};
    use smash::phx::Vector4f;

    #[test]
    fn slide_span_reaches_the_floor_from_past_a_ledge() {
        let floor = |x: f32| (-100.0..=100.0).contains(&x);
        assert_eq!(super::span(0.0, floor), (-100.0, 100.0));
        // Past the right ledge: the floor is still reachable, and so is the start.
        assert_eq!(super::span(112.0, floor), (-98.0, 112.0));
        assert_eq!(super::span(0.0, |_| false), (0.0, 0.0));
    }

    #[test]
    fn gun_follows_the_stick_smoothly() {
        // The angle and the biggest change of speed from one frame to the next: pushed for a while, then let go.
        let aim = |up: f32, frames: i32| {
            let (mut now, mut stick, mut speed, mut jolt) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for f in 0..frames + 40 {
                stick = super::gun_stick(stick, if f < frames { up } else { 0.0 });
                let next = super::gun_angle(now, stick);
                jolt = jolt.max((next - now - speed).abs());
                (speed, now) = (next - now, next);
            }
            assert_eq!(stick, 0.0);
            (now, jolt)
        };
        assert_eq!(aim(0.1, 60).0, 0.0); // a stick at rest is never quite still
        let (tap, hold, half) = (aim(1.0, 4).0, aim(1.0, 20).0, aim(0.575, 20).0);
        assert!((-3.0..-1.0).contains(&tap), "{tap}"); // a tapped key only nudges it
        assert!((-45.0..-25.0).contains(&hold), "{hold}");
        assert!((half / hold - 0.25).abs() < 0.02, "{half} {hold}"); // half way is a quarter of the speed
        assert!((aim(-1.0, 20).0 + hold).abs() < 0.01);
        // Even a key snapped down, held to the end and let go never jerks the finger.
        let (end, jolt) = aim(1.0, 90);
        assert!((-90.0..-89.0).contains(&end) && jolt < 1.2, "{end} {jolt}");
    }

    #[test]
    fn keeps_flying_bosses_in_the_stage_box() {
        let b = stage_box(Vector4f { x: 240.0, y: 240.0, z: 0.0, w: 0.0 });
        assert_eq!(b, (-140.0, 140.0, -80.0, 140.0));
        assert_eq!(in_box(b, 500.0, 0.0, (0.0, 0.0)), (140.0, 0.0));
        assert_eq!(in_box(b, -500.0, -90.0, (0.0, 0.0)), (-140.0, -80.0));
        // Already past the edge: it may come back in or stay, never go further.
        assert_eq!(in_box(b, 205.0, 0.0, (200.0, 0.0)), (200.0, 0.0));
        assert_eq!(in_box(b, 195.0, 0.0, (200.0, 0.0)), (195.0, 0.0));
        // A tiny or missing range never makes a box that panics or inverts.
        let tiny = stage_box(Vector4f { x: 0.0, y: 0.0, z: 0.0, w: 0.0 });
        assert!(tiny.0 <= tiny.1 && tiny.2 <= tiny.3);
        assert_eq!(in_box(tiny, 50.0, 50.0, (10.0, 10.0)), (10.0, 10.0));
    }
}
