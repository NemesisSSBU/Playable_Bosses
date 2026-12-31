//! Galeem + Dharkon team attacks. They start the way the game's own Galeem and
//! Dharkon coordinator (KIILADARZMANAGER) starts them: once both bosses are free,
//! each gets the coordinator's "same attack" message and then its attack message,
//! and the bosses' own handlers switch them into the move.
//! "Same attack" is what makes the two Torrents take their paired positions.
//!   Jump: Twin Torrent (the coordinator's joint Torrent)
//!   Grab: Twin Summon (the coordinator's joint summon)
//!   Galeem right taunt / Dharkon left taunt: Chaos Rush (Laser Rush and Space Rush,
//!   one of the coordinator's ordinary pairs, so no "same attack")
//! A CPU boss fights with the game's own solo AI (`cpu_frame`); with a partner on its team
//! it sometimes starts a team attack instead of its next move.
//! A player's boss calls `tick` once per frame before reading its move inputs.
//! `install` also lets CPUs target Galeem and Dharkon themselves.
use crate::MAX_FIGHTERS;
use smash::app::{lua_bind::*, sv_battle_object as bo, sv_information, BattleObjectModuleAccessor as Boma};
use smash::lib::lua_const::*;

const COOLDOWN: u16 = 480; // 8 s between team attacks
const WAIT_LIMIT: u16 = 300; // for the other boss to finish its own move
const GIVE_UP: u16 = 30; // a move that never starts
const MAX_FRAMES: u16 = 900;
/// The boss that finishes first waits this long for the other (Chaos Rush ends 62 frames apart).
const HOLD_LIMIT: u16 = 120;
/// One in this many of a CPU boss's move picks is a team attack.
const CPU_TEAM_ODDS: i32 = 5;

extern "C" {
    /// What the coordinator calls to message each boss (13.0.5 item code +0x488a44).
    #[link_name = "\u{1}_ZN3app7utility12send_messageEjif"]
    fn send_message(object_id: u32, kind: i32, arg: f32);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Combo {
    TwinTorrent,
    TwinSummon,
    ChaosRush,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// Waiting for both bosses to be free; a player is not held meanwhile.
    Waiting,
    /// Messages sent; waiting for this boss's status to change.
    Sent,
    Running,
    /// Finished; hovering until the other boss has finished too.
    Done,
}

#[derive(Clone, Copy)]
struct Slot {
    boss: u32,
    host: u32,
    team: i32,
    light: bool,
    can_act: bool,
    human: bool,
    visible: bool,
    /// Free to start a move and in sight: when the coordinator would send one.
    ready: bool,
    /// Status when the messages went out; a new one means the move began.
    from_status: i32,
    combo: Option<Combo>,
    phase: Phase,
    partner: usize,
    /// The boss that asked; it sends the messages for both.
    lead: bool,
    frames: u16,
    cooldown: u16,
    /// A CPU boss's status last frame, to see it start to hover.
    cpu_status: i32,
}

impl Slot {
    const NEW: Self = Self {
        boss: 0,
        host: 0,
        team: -1,
        light: false,
        can_act: false,
        human: false,
        visible: false,
        ready: false,
        from_status: -1,
        combo: None,
        phase: Phase::Waiting,
        partner: 0,
        lead: false,
        frames: 0,
        cooldown: 0,
        cpu_status: -1,
    };
}

// Only touched from fighter frames, which run on one thread.
static mut SLOTS: [Slot; MAX_FIGHTERS] = [Slot::NEW; MAX_FIGHTERS];

pub fn reset(entry: usize) {
    if entry < MAX_FIGHTERS {
        unsafe { SLOTS[entry] = Slot::NEW };
    }
}

fn combo_for(jump: bool, grab: bool, side_taunt: bool) -> Option<Combo> {
    if jump {
        Some(Combo::TwinTorrent)
    } else if grab {
        Some(Combo::TwinSummon)
    } else if side_taunt {
        Some(Combo::ChaosRush)
    } else {
        None
    }
}

/// The coordinator's message for this boss's half of the move.
unsafe fn message(combo: Combo, light: bool) -> i32 {
    match (combo, light) {
        (Combo::TwinTorrent, true) => *ITEM_KIILADARZ_MESSAGE_KIND_KIILA_TORRENT,
        (Combo::TwinTorrent, false) => *ITEM_KIILADARZ_MESSAGE_KIND_DARZ_TORRENT,
        (Combo::TwinSummon, true) => *ITEM_KIILADARZ_MESSAGE_KIND_KIILA_SUMMON_FIGHTER,
        (Combo::TwinSummon, false) => *ITEM_KIILADARZ_MESSAGE_KIND_DARZ_SUMMON_FIGHTER,
        (Combo::ChaosRush, true) => *ITEM_KIILADARZ_MESSAGE_KIND_KIILA_LASER_RUSH,
        (Combo::ChaosRush, false) => *ITEM_KIILADARZ_MESSAGE_KIND_DARZ_SPACE_RUSH,
    }
}

/// `light` is Galeem, `can_act` the boss's "ready for a new move" flag,
/// `human` false for a CPU boss, `live` false once it is defeated. Returns
/// true while a team attack owns the boss: the caller skips its move inputs.
pub unsafe fn tick(entry: usize, host: *mut Boma, boss: *mut Boma, light: bool, can_act: bool, human: bool, live: bool) -> bool {
    if entry >= MAX_FIGHTERS || host.is_null() || boss.is_null() {
        return false;
    }
    let me = &mut *(&raw mut SLOTS[entry]);
    me.boss = (*boss).battle_object_id;
    me.host = (*host).battle_object_id;
    me.team = TeamModule::team_no(host) as i32;
    me.light = light;
    me.can_act = can_act && live;
    me.human = human;
    me.visible = VisibilityModule::is_visible(boss);
    // The coordinator waits for the `wait` motion; this mod hands control back at the end
    // of a move's last motion instead, so its own "free to move" flag is the match.
    me.ready = me.can_act && me.visible;
    if me.combo.is_none() {
        me.cooldown = me.cooldown.saturating_sub(1); // counts from the end of the last team attack
    }
    if !live {
        if me.combo.is_some() {
            cancel(entry);
        }
        me.boss = 0; // a defeated boss is nobody's partner
        return false;
    }
    if me.combo.is_some() {
        let held = run(entry, boss);
        if human && (!held || me.phase == Phase::Done) {
            rest(boss, light);
        }
        return held;
    }
    if human {
        rest(boss, light);
    }
    if !human || !can_act || me.cooldown > 0 || !sv_information::is_ready_go() {
        return false;
    }
    let side = if light { *CONTROL_PAD_BUTTON_APPEAL_S_R } else { *CONTROL_PAD_BUTTON_APPEAL_S_L };
    let Some(combo) = combo_for(
        ControlModule::check_button_trigger(host, *CONTROL_PAD_BUTTON_JUMP),
        ControlModule::check_button_trigger(host, *CONTROL_PAD_BUTTON_CATCH),
        ControlModule::check_button_trigger(host, side),
    ) else {
        return false;
    };
    let Some(p) = partner(entry).filter(|&p| combo != Combo::TwinSummon || summon_allowed(entry, p)) else {
        crate::boss_log!("[PB][LightDark] entry={entry} {combo:?} pressed, no partner ready");
        return false;
    };
    begin(entry, p, combo);
    true
}

/// The status a player's boss was asked to leave, and for how many more frames to wait for it.
static mut SENT: [(i32, u8); MAX_FIGHTERS] = [(-1, 0); MAX_FIGHTERS];

/// The player just asked for a move. A side, up or down press is only read as one for a single
/// frame, and the boss starts moving a frame or more after that, so without `starting` the button,
/// still held, asks for the neutral move instead.
pub unsafe fn sent(entry: usize, boss: *mut Boma) {
    if entry < MAX_FIGHTERS {
        SENT[entry] = (StatusModule::status_kind(boss), 10);
    }
}

/// Has the boss yet to start the move it was asked for? No buttons are read until then.
pub unsafe fn starting(entry: usize, boss: *mut Boma) -> bool {
    if entry >= MAX_FIGHTERS || boss.is_null() {
        return false;
    }
    let (status, left) = SENT[entry];
    let waiting = still_starting(status, left, StatusModule::status_kind(boss));
    SENT[entry].1 = if waiting { left - 1 } else { 0 };
    waiting
}

fn still_starting(asked_in: i32, left: u8, now: i32) -> bool {
    left > 0 && asked_in == now
}

/// `WAIT`, where every teleport ends, flies the boss around and then picks a move. A player's
/// boss goes straight on to `TRANS_PHASE`, which hovers in place. So does one that just spawned:
/// a respawned boss stayed frozen in `MANAGER_WAIT`, where the game starts its own rage. A stun
/// ends in `TRANS_PHASE` too, but with the boss sunk out of sight, and Galeem never comes back up
/// by himself.
unsafe fn rest(boss: *mut Boma, light: bool) {
    let status = StatusModule::status_kind(boss);
    let spawned = if light { *ITEM_KIILA_STATUS_KIND_MANAGER_WAIT } else { *ITEM_DARZ_STATUS_KIND_MANAGER_WAIT };
    if status == *ITEM_STATUS_KIND_WAIT || status == spawned {
        StatusModule::change_status_request_from_script(boss, *ITEM_STATUS_KIND_TRANS_PHASE, true);
    } else if status == *ITEM_STATUS_KIND_TRANS_PHASE
        && MotionModule::motion_kind(boss) == smash::hash40("down_end")
        && MotionModule::is_end(boss)
    {
        let teleport = if light { *ITEM_KIILA_STATUS_KIND_TELEPORT } else { *ITEM_DARZ_STATUS_KIND_TELEPORT };
        StatusModule::change_status_request_from_script(boss, teleport, true);
    }
}

/// `TRANS_PHASE` also picks teleports on its own, and at half health a rage that never ends.
/// A player's boss does neither: `rage_return` starts its rage. Teleports after a move or a
/// stun go through, since those do not rest in the `wait` motion.
#[skyline::hook(replace = StatusModule::change_status_request)]
unsafe fn refuse_idle_pick(boss: *mut Boma, status: i32, clear: bool) -> u64 {
    if let Some(me) = (*(&raw const SLOTS)).iter().find(|s| s.human && s.boss == (*boss).battle_object_id) {
        let (teleport, rage) = if me.light {
            (*ITEM_KIILA_STATUS_KIND_TELEPORT, *ITEM_KIILA_STATUS_KIND_CHANGE_ANGRY)
        } else {
            (*ITEM_DARZ_STATUS_KIND_TELEPORT, *ITEM_DARZ_STATUS_KIND_CHANGE_ANGRY)
        };
        if StatusModule::status_kind(boss) == *ITEM_STATUS_KIND_TRANS_PHASE
            && (status == rage || (status == teleport && MotionModule::motion_kind(boss) == smash::hash40("wait")))
        {
            return 0;
        }
    }
    original!()(boss, status, clear)
}

/// One frame of a CPU boss. The game's own AI does the fighting: `WAIT` hovers, then
/// `TRANS_PHASE` picks the next spot or attack. The mod only starts rage, team attacks and
/// regular-battle summons, and puts a boss waiting for a coordinator back on its own AI.
pub unsafe fn cpu_frame(entry: usize, host: *mut Boma, boss: *mut Boma, light: bool, live: bool) {
    if entry >= MAX_FIGHTERS {
        return;
    }
    let (wait, vanish, cast, teleport, torrent) = if light {
        (*ITEM_KIILA_STATUS_KIND_MANAGER_WAIT, *ITEM_KIILA_STATUS_KIND_MANAGER_VANISH, *ITEM_KIILA_STATUS_KIND_SUMMON_FIGHTER, *ITEM_KIILA_STATUS_KIND_TELEPORT, *ITEM_KIILA_STATUS_KIND_TORRENT)
    } else {
        (*ITEM_DARZ_STATUS_KIND_MANAGER_WAIT, *ITEM_DARZ_STATUS_KIND_MANAGER_VANISH, *ITEM_DARZ_STATUS_KIND_SUMMON_FIGHTER, *ITEM_DARZ_STATUS_KIND_TELEPORT, *ITEM_DARZ_STATUS_KIND_TORRENT)
    };
    let status = StatusModule::status_kind(boss);
    let hovering = status == *ITEM_STATUS_KIND_WAIT;
    let fresh = hovering && SLOTS[entry].cpu_status != status;
    if SLOTS[entry].cpu_status == -1 {
        SLOTS[entry].cooldown = COOLDOWN; // open the match with its own moves
    }
    SLOTS[entry].cpu_status = status;
    // A finished move idles in its last status before the AI chains the next one; the
    // coordinator takes a boss over from that pose as well.
    let idle = hovering
        || status == wait
        || (VisibilityModule::is_visible(boss) && MotionModule::motion_kind(boss) == smash::hash40("wait"));
    tick(entry, host, boss, light, idle, false, live);
    if !live || crate::roster_summon::returning(entry) {
        return;
    }
    if fresh {
        cpu_turn(entry);
    }
    let held = SLOTS[entry].combo.is_some() && matches!(SLOTS[entry].phase, Phase::Waiting | Phase::Done);
    let next = if held && idle && status != wait {
        wait // until the partner is free, as under the coordinator
    } else if SLOTS[entry].combo == Some(Combo::TwinTorrent)
        && SLOTS[entry].phase == Phase::Running
        && !SLOTS[entry].visible
        && status != torrent
        && status != teleport
    {
        teleport // the AI chained its next attack while still hidden from the Torrent
    } else if !held && SLOTS[entry].combo.is_none() && (status == wait || status == vanish) {
        fight_alone(boss, light);
        *ITEM_STATUS_KIND_WAIT
    } else if status == cast && (crate::mob_smash::is_mob_smash() || crate::roster_summon::regular()) {
        // The AI chose to summon, and no fighter is out yet (`roster_summon::tick` runs first).
        if !crate::mob_smash::is_mob_smash() {
            crate::roster_summon::start(host, boss, light);
        }
        if crate::roster_summon::has_fighter(entry) {
            return;
        }
        *ITEM_STATUS_KIND_WAIT
    } else if status == *ITEM_STATUS_KIND_LOST {
        teleport
    } else {
        return;
    };
    StatusModule::change_status_request_from_script(boss, next, true);
}

/// Makes the boss use its own AI, as on its World of Light map. In any other variation it
/// asks a coordinator for its moves, and outside World of Light there is none.
unsafe fn fight_alone(boss: *mut Boma, light: bool) {
    // What `item::variation` reads (13.0.4/13.0.5); lua_bind has no setter.
    let item = *((boss as *const u8).add(0x190) as *const *const u8);
    let info = *(item.add(0x220) as *const *mut u8);
    let variation = info.add(0x258) as *mut i32;
    if (0..=3).contains(&*variation) {
        *variation = if light { *ITEM_VARIATION_KIILA_LIGHTMAP } else { *ITEM_VARIATION_DARZ_DARKMAP };
    }
}

/// A CPU boss is about to pick a move: sometimes make it a team attack.
unsafe fn cpu_turn(entry: usize) {
    let me = SLOTS[entry];
    if me.combo.is_some() || me.boss == 0 || me.cooldown > 0 || !sv_information::is_ready_go() {
        return;
    }
    if smash::app::sv_math::rand(smash::hash40("fighter"), CPU_TEAM_ODDS) != 0 {
        return;
    }
    let Some(p) = partner(entry) else {
        return;
    };
    let picks = if summon_allowed(entry, p) { 3 } else { 2 };
    let combo = [Combo::TwinTorrent, Combo::ChaosRush, Combo::TwinSummon]
        [smash::app::sv_math::rand(smash::hash40("fighter"), picks) as usize];
    begin(entry, p, combo);
}

/// Summons are off in All-Star, as for the solo summon. In regular battles both bosses
/// summon through roster_summon, so neither may have a fighter out or a CPU re-summon wait.
unsafe fn summon_allowed(a: usize, b: usize) -> bool {
    !crate::mob_smash::is_mob_smash()
        && (!crate::roster_summon::regular() || crate::roster_summon::can_start(a) && crate::roster_summon::can_start(b))
}

/// A visible Galeem or Dharkon of the other colour on this boss's team that is not
/// already in a team attack. A partner busy with its own move is waited for.
unsafe fn partner(entry: usize) -> Option<usize> {
    let me = SLOTS[entry];
    (0..MAX_FIGHTERS).find(|&e| {
        let s = SLOTS[e];
        e != entry
            && s.boss != 0
            && s.light != me.light
            && s.team == me.team
            && s.visible
            && bo::is_active(s.boss)
            && s.combo.is_none()
    })
}

unsafe fn begin(lead: usize, p: usize, combo: Combo) {
    for (e, other, is_lead) in [(lead, p, true), (p, lead, false)] {
        let s = &mut *(&raw mut SLOTS[e]);
        s.combo = Some(combo);
        s.phase = Phase::Waiting;
        s.partner = other;
        s.lead = is_lead;
        s.frames = 0;
        s.cooldown = COOLDOWN;
    }
    crate::boss_log!("[PB][LightDark] entry={lead} partner={p} combo={combo:?}");
}

/// Ends the team attack for this boss and, if still paired with it, its partner.
unsafe fn cancel(entry: usize) {
    let me = &mut *(&raw mut SLOTS[entry]);
    let p = me.partner;
    me.combo = None;
    if p < MAX_FIGHTERS && SLOTS[p].combo.is_some() && SLOTS[p].partner == entry && SLOTS[p].phase == Phase::Waiting {
        SLOTS[p].combo = None;
    }
}

/// Both bosses are free: send what the coordinator sends for this move.
unsafe fn send(lead: usize) {
    let p = SLOTS[lead].partner;
    let combo = SLOTS[lead].combo.unwrap_or(Combo::TwinTorrent);
    let duet = combo != Combo::ChaosRush;
    let roster = combo == Combo::TwinSummon && crate::roster_summon::regular();
    for e in [lead, p] {
        let s = &mut *(&raw mut SLOTS[e]);
        s.from_status = StatusModule::status_kind(bo::module_accessor(s.boss));
        if duet {
            send_message(s.boss, *ITEM_KIILADARZ_MESSAGE_KIND_COMMON_SAME_ATTACK, 0.0);
        }
        if roster {
            // Regular battles summon through roster_summon, as the solo summon does.
            crate::roster_summon::start(bo::module_accessor(s.host), bo::module_accessor(s.boss), s.light);
        } else {
            send_message(s.boss, message(combo, s.light), 0.0);
        }
        s.phase = Phase::Sent;
        s.frames = 0;
    }
    crate::boss_log!("[PB][LightDark] entry={lead} partner={p} {combo:?} sent");
}

unsafe fn run(entry: usize, boss: *mut Boma) -> bool {
    let me = &mut *(&raw mut SLOTS[entry]);
    me.frames = me.frames.saturating_add(1);
    match me.phase {
        Phase::Waiting => {
            let p = me.partner;
            if me.lead {
                let other = SLOTS[p];
                if other.boss == 0 || !bo::is_active(other.boss) || other.combo != me.combo || other.partner != entry {
                    crate::boss_log!("[PB][LightDark] entry={entry} partner left");
                    cancel(entry);
                    return false;
                }
                if me.ready && other.ready {
                    send(entry);
                    return true;
                }
            }
            if me.frames >= WAIT_LIMIT {
                crate::boss_log!("[PB][LightDark] entry={entry} never both free (ready={} partner ready={})", me.ready, SLOTS[p].ready);
                cancel(entry);
                return false;
            }
            // Like the coordinator, never cut a move short: a player keeps control while
            // the other boss finishes, and the move starts once both are free.
            // A CPU boss is held by `cpu_frame`.
            false
        }
        Phase::Sent => {
            let status = StatusModule::status_kind(boss);
            if status != me.from_status && status != *ITEM_STATUS_KIND_TRANS_PHASE {
                crate::boss_log!("[PB][LightDark] entry={entry} started status={}", StatusModule::status_kind(boss));
                me.phase = Phase::Running;
                me.frames = 0;
            } else if me.frames >= GIVE_UP {
                crate::boss_log!("[PB][LightDark] entry={entry} move never started");
                me.combo = None;
                return false;
            }
            true
        }
        Phase::Running => {
            if (me.can_act && me.frames > 1) || me.frames >= MAX_FRAMES {
                crate::boss_log!("[PB][LightDark] entry={entry} done after {} frames status={}", me.frames, StatusModule::status_kind(boss));
                // A summoned fighter can stay out for long, so a summon is not waited for.
                if me.frames >= MAX_FRAMES || me.combo == Some(Combo::TwinSummon) {
                    me.combo = None;
                    return false;
                }
                me.phase = Phase::Done;
                me.frames = 0;
            }
            hold(entry)
        }
        Phase::Done => hold(entry),
    }
}

/// The coordinator gives both bosses their next move together, so neither is free before
/// the other. Returns true while this one still has to wait, or is still in its move.
unsafe fn hold(entry: usize) -> bool {
    let me = SLOTS[entry];
    let other = SLOTS[me.partner];
    let paired = other.boss != 0 && bo::is_active(other.boss) && other.combo == me.combo && other.partner == entry;
    if me.phase != Phase::Done || (paired && other.phase != Phase::Done && me.frames < HOLD_LIMIT) {
        return true;
    }
    crate::boss_log!("[PB][LightDark] entry={entry} free after waiting {} frames", me.frames);
    SLOTS[entry].combo = None;
    if paired && other.phase == Phase::Done {
        SLOTS[me.partner].combo = None;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{combo_for, still_starting, Combo};

    #[test]
    fn jump_then_grab_then_side_taunt() {
        assert_eq!(combo_for(true, true, true), Some(Combo::TwinTorrent));
        assert_eq!(combo_for(false, true, true), Some(Combo::TwinSummon));
        assert_eq!(combo_for(false, false, true), Some(Combo::ChaosRush));
        assert_eq!(combo_for(false, false, false), None);
    }

    #[test]
    fn buttons_wait_until_the_boss_starts_its_move() {
        assert!(still_starting(63, 10, 63));
        assert!(!still_starting(63, 9, 74)); // it started
        assert!(!still_starting(63, 0, 63)); // it never will
    }
}

/// The CPU AI's boss-target list (13.0.5 +0x311160) skips Kiila, Darz and their
/// manager by kind: ldr kind / sub 0x18f / cmp 0x16 / b.hi / lsl / tst w8, w28 / b.ne skip.
/// The hook goes on the tst, where w8 holds the kind's bit in the skip mask.
const CPU_TARGET_KIND_TEST: [u32; 7] =
    [0xb9400e88, 0x51063d08, 0x7100591f, 0x54000088, 0x1ac82348, 0x6a1c011f, 0x54000bc1];

/// A visible Galeem or Dharkon becomes a CPU target like any other boss, so
/// CPUs leave it alone while it is hidden (puppets out, teleporting back).
unsafe extern "C" fn cpu_target_kind(ctx: &mut skyline::hooks::InlineCtx) {
    // x20: the candidate item object (+8 id, +0xc kind).
    let item = ctx.registers[20].x() as *const u32;
    if item.is_null() {
        return;
    }
    let (id, kind) = (*item.add(2), *item.add(3) as i32);
    if (kind == *ITEM_KIND_KIILA || kind == *ITEM_KIND_DARZ) && bo::is_active(id) {
        let boss = bo::module_accessor(id);
        if !boss.is_null() && VisibilityModule::is_visible(boss) {
            ctx.registers[8].set_w(0);
        }
    }
}

/// The same AI picks a boss target's position by kind (13.0.5 +0x2fa04c):
/// ldr w25 kind / ldr q0 / sub 0x160 / cmp 0x46 / str q0 / b.hi, and reloads the kind
/// at +0x14c. Kinds it does not list keep (0, 0), so CPUs would aim at stage center.
const CPU_TARGET_POS_SWITCH: [u32; 6] =
    [0xb9400e99, 0x3dc00660, 0x51058328, 0x7101191f, 0x3d801be0, 0x540009e8];

/// The bosses whose branch aims at their hit center.
fn aims_at_hit_center(kind: i32) -> bool {
    kind == *ITEM_KIND_GALLEOM
        || kind == *ITEM_KIND_GANONBOSS
        || kind == *ITEM_KIND_DRACULA
        || kind == *ITEM_KIND_DRACULA2
        || kind == *ITEM_KIND_MARX
        || kind == *ITEM_KIND_LIOLEUSBOSS
}

/// Galeem and Dharkon take Galleom's branch: aim at the hit center. The kind
/// is reloaded after the switch, so only the position branch changes.
/// A boss between hurtboxes (`HitModule::clean` sets its current one to -1) has no hit center,
/// and the game crashes reading it, so it takes Master Hand's branch: aim at its position.
unsafe extern "C" fn cpu_target_pos(ctx: &mut skyline::hooks::InlineCtx) {
    let mut kind = ctx.registers[25].w() as i32;
    if kind == *ITEM_KIND_KIILA || kind == *ITEM_KIND_DARZ {
        kind = *ITEM_KIND_GALLEOM;
    }
    if aims_at_hit_center(kind) {
        // x23: the target's module accessor (+0xb0 HitModule, whose +0x60 starts with the current hurtbox).
        let hit = *((ctx.registers[23].x() + 0xb0) as *const u64);
        if **((hit + 0x60) as *const *const i32) < 0 {
            kind = *ITEM_KIND_MASTERHAND;
        }
        ctx.registers[25].set_w(kind as u32);
    }
}

/// The only place `code` occurs in the game's text, so any version with the same code works.
pub(crate) unsafe fn find_unique(code: &[u32]) -> Option<usize> {
    use skyline::hooks::{getRegionAddress, Region};
    let base = getRegionAddress(Region::Text) as usize;
    let end = getRegionAddress(Region::Rodata) as usize;
    let text = std::slice::from_raw_parts(base as *const u32, (end - base) / 4);
    let mut hits = text.windows(code.len()).enumerate().filter(|(_, w)| *w == code);
    let (first, _) = hits.next()?;
    hits.next().is_none().then_some(base + first * 4)
}

/// `app::kiila::can_exist` and `app::darz::can_exist`, after their `adrp`: "none of my kind is
/// out". Each boss asks once as it spawns, and removes itself when another copy is already there.
const CAN_EXIST: [[u32; 6]; 2] = [
    [0xf9403908, 0xf9402d08, 0xf9463d08, 0xf100011f, 0x1a9f17e0, 0xd65f03c0],
    [0xf9403908, 0xf9402d08, 0xf9466908, 0xf100011f, 0x1a9f17e0, 0xd65f03c0],
];

pub unsafe fn install() {
    skyline::install_hooks!(refuse_idle_pick);
    for code in &CAN_EXIST {
        match find_unique(code) {
            Some(at) => {
                let base = skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
                let _ = skyline::patching::Patch::in_text(at + 0x10 - base).data(0x52800020u32); // mov w0, #1
            }
            None => println!("[PB][LightDark] can_exist not found; only one Galeem or Dharkon can be out"),
        }
    }
    let kind_test = find_unique(&CPU_TARGET_KIND_TEST);
    let pos_switch = find_unique(&CPU_TARGET_POS_SWITCH)
        .filter(|&at| *((at + 0x14c) as *const u32) == CPU_TARGET_POS_SWITCH[0]);
    let (Some(kind_test), Some(pos_switch)) = (kind_test, pos_switch) else {
        println!("[PB][LightDark] CPU target code not found; CPUs will not target Galeem/Dharkon");
        return;
    };
    skyline::hooks::A64InlineHook((kind_test + 0x14) as _, cpu_target_kind as _);
    skyline::hooks::A64InlineHook((pos_switch + 8) as _, cpu_target_pos as _);
    let base = skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
    println!("[PB][LightDark] CPU targeting hooked at {:#x}, {:#x}", kind_test - base, pos_switch - base);
}
