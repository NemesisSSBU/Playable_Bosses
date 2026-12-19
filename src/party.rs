//! Party HP: a boss facing several opponents gets a bigger HP pool, so one
//! boss against three friends is a fair fight. The opponent count is locked
//! at GO, so knocking players out never shrinks the boss's pool mid-match.
use crate::{boss_helpers, config::CONFIG, MAX_FIGHTERS};
use smash::app::{
    lua_bind::{FighterEntry, FighterManager, TeamModule},
    sv_battle_object, sv_information, BattleObjectModuleAccessor as Boma, FighterUtil,
};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const PER_EXTRA_OPPONENT: f32 = 0.5; // +50% HP for each opponent after the first
const HUD_MAX: f32 = 999.0; // the HP number on the damage HUD has three digits

// Locked factor per entry as f32 bits; 0 = not locked yet.
static LOCKED: [AtomicU32; MAX_FIGHTERS] = [const { AtomicU32::new(0) }; MAX_FIGHTERS];

/// Forget the locked factor: called when a fighter starts (new match or retry).
pub fn reset(entry: usize) {
    if let Some(slot) = LOCKED.get(entry) {
        slot.store(0, Relaxed);
    }
}

fn factor_for(opponents: u32) -> f32 {
    1.0 + PER_EXTRA_OPPONENT * opponents.saturating_sub(1) as f32
}

/// `base` grown by `factor`, stopping at what the HUD can show unless the
/// config itself already asks for more.
fn grow(base: f32, factor: f32) -> f32 {
    if !(factor > 1.0) || !base.is_finite() {
        return base;
    }
    (base * factor).min(HUD_MAX.max(base))
}

/// The HP pool this boss uses this match: the KO check and the HUD both call it.
pub unsafe fn hp(entry: usize, base: f32) -> f32 {
    grow(base, factor(entry))
}

/// A rage threshold moved with its pool, so rage still starts at the same share of HP.
pub unsafe fn rage(entry: usize, rage: f32, pool: f32) -> f32 {
    if pool > 0.0 {
        rage * hp(entry, pool) / pool
    } else {
        rage
    }
}

unsafe fn factor(entry: usize) -> f32 {
    if !CONFIG.options.party_hp_scaling.unwrap_or(true)
        || entry >= MAX_FIGHTERS
        || crate::mob_smash::is_mob_smash()
    {
        return 1.0;
    }
    let locked = LOCKED[entry].load(Relaxed);
    if locked != 0 {
        return f32::from_bits(locked);
    }
    let Some(opponents) = opponents(entry) else { return 1.0 };
    let f = factor_for(opponents);
    if sv_information::is_ready_go() {
        LOCKED[entry].store(f.to_bits(), Relaxed);
        crate::boss_log!("[PB][Party] entry={entry} opponents={opponents} hp_factor={f:.2}");
    }
    f
}

/// The entry's fighter (a boss's hidden host).
pub unsafe fn host(entry: usize) -> Option<*mut Boma> {
    let manager = boss_helpers::fighter_manager();
    if manager.is_null() {
        return None;
    }
    let fe = FighterManager::get_fighter_entry(manager, smash::app::FighterEntryID(entry as i32))
        as *mut smash::app::FighterEntry;
    if fe.is_null() {
        return None;
    }
    let id = FighterEntry::current_fighter_id(fe) as u32;
    if !sv_battle_object::is_active(id) {
        return None;
    }
    let boma = sv_battle_object::module_accessor(id);
    (!boma.is_null()).then_some(boma)
}

/// Fighters not on this boss's team. Stamina mode keeps the HP the players chose.
unsafe fn opponents(entry: usize) -> Option<u32> {
    let me = host(entry)?;
    if FighterUtil::is_hp_mode(me) {
        return Some(1);
    }
    let team = TeamModule::team_no(me);
    Some(
        (0..MAX_FIGHTERS)
            .filter(|&e| e != entry)
            .filter_map(|e| host(e))
            .filter(|&h| TeamModule::team_no(h) != team)
            .count() as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::{factor_for, grow};

    #[test]
    fn half_again_per_extra_opponent_capped_for_the_hud() {
        assert_eq!(factor_for(0), 1.0);
        assert_eq!(factor_for(1), 1.0);
        assert_eq!(factor_for(3), 2.0);
        assert_eq!(factor_for(7), 4.0);
        assert_eq!(grow(400.0, 2.0), 800.0);
        assert_eq!(grow(600.0, 2.0), 999.0);
        // A config pool already over 999 is never cut down.
        assert_eq!(grow(1500.0, 2.0), 1500.0);
        assert_eq!(grow(400.0, 1.0), 400.0);
        assert_eq!(grow(400.0, f32::NAN), 400.0);
    }
}
