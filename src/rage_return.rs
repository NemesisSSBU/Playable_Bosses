//! Playable light/dark bosses do not have the Adventure director to call them back in.
use smash::{
    app::{lua_bind::*, BattleObjectModuleAccessor},
    lib::lua_const::*,
};

/// Starts the boss's rage, once, when its fighter has taken `rage_hp` damage.
pub unsafe fn enrage(
    host: *mut BattleObjectModuleAccessor,
    body: *mut BattleObjectModuleAccessor,
    light: bool,
    rage_hp: f32,
    angry: &mut bool,
) -> bool {
    // A boss starts Sudden Death at a tenth of its HP; that is not a reason to rage.
    if *angry
        || DamageModule::damage(host, 0) < rage_hp
        || crate::boss_helpers::in_sudden_death(crate::boss_helpers::entry_id(host))
    {
        return false;
    }
    *angry = true;
    DamageModule::add_damage(host, 1.1, 0);
    let status = if light { *ITEM_KIILA_STATUS_KIND_CHANGE_ANGRY } else { *ITEM_DARZ_STATUS_KIND_CHANGE_ANGRY };
    StatusModule::change_status_request_from_script(body, status, true);
    true
}

#[derive(Clone, Copy, Default)]
pub struct RageReturn {
    observed: bool,
    requested: bool,
    settled: u8,
}

// Rage chains a 40-frame wind-up into the main 179-frame animation, and the
// status never leaves on its own. Only a motion that stays finished is the end.
const SETTLE_FRAMES: u8 = 10;

impl RageReturn {
    pub const NEW: Self = Self {
        observed: false,
        requested: false,
        settled: 0,
    };

    fn advance(&mut self, angry: bool, ended: bool, waiting: bool) -> bool {
        self.settled = if angry && ended { self.settled.saturating_add(1) } else { 0 };
        let ready = !self.requested
            && (self.settled >= SETTLE_FRAMES || (!angry && self.observed && waiting));
        if angry {
            self.observed = true;
            self.requested |= ready;
        } else {
            *self = Self::NEW;
        }
        ready
    }

    // Only the completed rage transition may request teleport, not an unrelated vanish or knockdown.
    // Any rage counts: the game starts its own at half health, before the mod's, and left the boss
    // invisible for good (GitHub issue 101).
    pub unsafe fn update(
        &mut self,
        body: *mut BattleObjectModuleAccessor,
        live: bool,
        light: bool,
    ) -> bool {
        if !live || body.is_null() {
            *self = Self::NEW;
            return false;
        }
        let status = StatusModule::status_kind(body);
        let angry = status
            == if light {
                *ITEM_KIILA_STATUS_KIND_CHANGE_ANGRY
            } else {
                *ITEM_DARZ_STATUS_KIND_CHANGE_ANGRY
            };
        let waiting = status == *ITEM_STATUS_KIND_WAIT
            || if light {
                status == *ITEM_KIILA_STATUS_KIND_MANAGER_WAIT
                    || status == *ITEM_KIILA_STATUS_KIND_MANAGER_VANISH
            } else {
                status == *ITEM_DARZ_STATUS_KIND_MANAGER_WAIT
                    || status == *ITEM_DARZ_STATUS_KIND_MANAGER_VANISH
            };
        let ended = angry && MotionModule::frame(body) > 0.0 && MotionModule::is_end(body);
        if angry && !self.observed {
            crate::boss_log!(
                "[PB][RageReturn] begin body={:x} light={light}",
                (*body).battle_object_id
            );
        }
        if self.advance(angry, ended, waiting) {
            let teleport = if light {
                *ITEM_KIILA_STATUS_KIND_TELEPORT
            } else {
                *ITEM_DARZ_STATUS_KIND_TELEPORT
            };
            StatusModule::change_status_request_from_script(body, teleport, true);
            crate::boss_log!(
                "[PB][RageReturn] teleport body={:x} light={light} from={status} frame={} end={}",
                (*body).battle_object_id,
                MotionModule::frame(body),
                MotionModule::end_frame(body)
            );
            return true;
        }
        angry
    }
}

#[cfg(test)]
mod tests {
    use super::{RageReturn, SETTLE_FRAMES};
    #[test]
    fn requests_once_after_the_whole_rage_not_after_the_wind_up() {
        let mut r = RageReturn::NEW;
        assert!(!r.advance(false, false, true));
        // Wind-up motion ends for one frame, then the main animation starts.
        assert!(!r.advance(true, false, false));
        assert!(!r.advance(true, true, false));
        assert!(!r.advance(true, false, false));
        for _ in 1..SETTLE_FRAMES {
            assert!(!r.advance(true, true, false));
        }
        assert!(r.advance(true, true, false));
        assert!(!r.advance(true, true, false));
        assert!(!r.advance(false, false, true));
        // A native exit to a waiting status also returns the boss.
        assert!(!r.advance(true, false, false));
        assert!(r.advance(false, false, true));
        assert!(!r.advance(false, false, true));
        assert!(!r.advance(true, false, false));
        assert!(!r.advance(false, false, false)); // unrelated interruption
        assert!(!r.advance(false, false, true));
    }
}
