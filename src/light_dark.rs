//! Galeem + Dharkon team attacks: with both on one team, a human boss can
//! pull its partner into a light and dark combo move.
//!   Jump: Twin Torrent (Light Torrent and Dark Torrent at once)
//!   Galeem right taunt / Dharkon left taunt: Chaos Rush (Laser Rush and Space Rush)
//! Each boss calls `tick` once per frame before reading its move inputs.
use crate::MAX_FIGHTERS;
use smash::app::{lua_bind::*, sv_battle_object as bo, sv_information, BattleObjectModuleAccessor as Boma};
use smash::lib::lua_const::*;

const COOLDOWN: u16 = 480; // 8 s between team attacks
const GIVE_UP: u16 = 30; // a partner move that never starts
const MAX_FRAMES: u16 = 900;

#[derive(Clone, Copy)]
struct Slot {
    boss: u32,
    team: i32,
    light: bool,
    can_act: bool,
    human: bool,
    // the team attack move this boss is running, 0 = none
    job: i32,
    started: bool,
    frames: u16,
    cooldown: u16,
}

impl Slot {
    const NEW: Self = Self {
        boss: 0,
        team: -1,
        light: false,
        can_act: false,
        human: false,
        job: 0,
        started: false,
        frames: 0,
        cooldown: 0,
    };
}

// Only touched from fighter frames, which run on one thread.
static mut SLOTS: [Slot; MAX_FIGHTERS] = [Slot::NEW; MAX_FIGHTERS];

pub fn reset(entry: usize) {
    if entry < MAX_FIGHTERS {
        unsafe { SLOTS[entry] = Slot::NEW };
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Combo {
    TwinTorrent,
    ChaosRush,
}

fn combo_for(jump: bool, side_taunt: bool) -> Option<Combo> {
    if jump {
        Some(Combo::TwinTorrent)
    } else if side_taunt {
        Some(Combo::ChaosRush)
    } else {
        None
    }
}

unsafe fn status(combo: Combo, light: bool) -> i32 {
    match (combo, light) {
        (Combo::TwinTorrent, true) => *ITEM_KIILA_STATUS_KIND_TORRENT,
        (Combo::TwinTorrent, false) => *ITEM_DARZ_STATUS_KIND_TORRENT,
        (Combo::ChaosRush, true) => *ITEM_KIILA_STATUS_KIND_LASER_RUSH_START,
        (Combo::ChaosRush, false) => *ITEM_DARZ_STATUS_KIND_SPACE_RUSH_START,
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
    me.team = TeamModule::team_no(host) as i32;
    me.light = light;
    me.can_act = can_act && live;
    me.human = human;
    me.cooldown = me.cooldown.saturating_sub(1);
    if !live {
        me.job = 0;
        me.boss = 0; // a defeated boss is nobody's partner
        return false;
    }
    if me.job != 0 {
        return run(entry, me, boss, can_act);
    }
    if !human || !can_act || me.cooldown > 0 || !sv_information::is_ready_go() {
        return false;
    }
    let side = if light { *CONTROL_PAD_BUTTON_APPEAL_S_R } else { *CONTROL_PAD_BUTTON_APPEAL_S_L };
    let Some(combo) = combo_for(
        ControlModule::check_button_trigger(host, *CONTROL_PAD_BUTTON_JUMP),
        ControlModule::check_button_trigger(host, side),
    ) else {
        return false;
    };
    let Some(p) = partner(entry) else {
        crate::boss_log!("[PB][LightDark] entry={entry} {combo:?} pressed, no partner ready");
        return false;
    };
    let partner_boss = bo::module_accessor(SLOTS[p].boss);
    for (e, b, l) in [(entry, boss, light), (p, partner_boss, !light)] {
        let s = &mut *(&raw mut SLOTS[e]);
        s.job = status(combo, l);
        s.started = false;
        s.frames = 0;
        s.cooldown = COOLDOWN;
        StatusModule::change_status_request_from_script(b, s.job, true);
    }
    crate::boss_log!("[PB][LightDark] entry={entry} partner={p} combo={combo:?}");
    true
}

/// A Galeem or Dharkon of the other colour on this boss's team, ready to move.
unsafe fn partner(entry: usize) -> Option<usize> {
    let me = SLOTS[entry];
    (0..MAX_FIGHTERS).find(|&e| {
        let s = SLOTS[e];
        e != entry
            && s.boss != 0
            && s.light != me.light
            && s.team == me.team
            && bo::is_active(s.boss)
            // A CPU partner is pulled in at once; a player's only between moves.
            && (s.can_act || !s.human)
            && s.job == 0
    })
}

unsafe fn run(entry: usize, me: &mut Slot, boss: *mut Boma, can_act: bool) -> bool {
    me.frames = me.frames.saturating_add(1);
    let in_move = StatusModule::status_kind(boss) == me.job;
    if !me.started {
        me.started = in_move || !can_act;
        if !me.started && me.frames >= GIVE_UP {
            crate::boss_log!("[PB][LightDark] entry={entry} move never started");
            me.job = 0;
            return false;
        }
        return true;
    }
    if can_act || me.frames >= MAX_FRAMES {
        me.job = 0;
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{combo_for, Combo};

    #[test]
    fn jump_wins_over_the_side_taunt() {
        assert_eq!(combo_for(true, true), Some(Combo::TwinTorrent));
        assert_eq!(combo_for(false, true), Some(Combo::ChaosRush));
        assert_eq!(combo_for(false, false), None);
    }
}
