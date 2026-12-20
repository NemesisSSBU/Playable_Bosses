//! All-Star owns the fighter roster, including the empty slots used for later waves.
use smash::{app::BattleObjectModuleAccessor, phx::Hash40};
use std::sync::OnceLock;

extern "C" {
    #[link_name = "_ZN3app9smartbomb14is_kumite_modeEv"]
    pub(super) fn is_mob_smash() -> bool;
    #[link_name = "_ZN3app16kiiladarzmanager20entry_summon_fighterEi"]
    fn reserve(slot: i32);
    #[link_name = "_ZN3app16kiiladarzmanager19is_activate_fighterEi"]
    fn is_puppet_active(slot: i32) -> bool;
    #[link_name = "_ZN3app16kiiladarzmanager18deactivate_fighterEi"]
    fn deactivate(slot: i32);
    #[link_name = "_ZN3app16kiiladarzmanager25load_summon_fighter_lightEiNS_11FighterKindEii"]
    fn load_light(slot: i32, kind: i32, arg2: i32, arg3: i32);
    #[link_name = "_ZN3app16kiiladarzmanager24load_summon_fighter_darkEiNS_11FighterKindEii"]
    fn load_dark(slot: i32, kind: i32, arg2: i32, arg3: i32);
    #[link_name = "_ZN3app16kiiladarzmanager32set_figher_information_parameterERNS_18ItemModuleAccessorEiifffN3phx6Hash40E"]
    fn configure(
        item: *mut BattleObjectModuleAccessor,
        slot: i32,
        arg2: i32,
        a: f32,
        b: f32,
        c: f32,
        param: Hash40,
    );
}

/// Where Galeem and Dharkon get no puppet entries. All-Star and regular Smash have players in those
/// slots, and the World of Light map crashes on entries without a controller as it starts.
unsafe fn no_puppets() -> bool {
    is_mob_smash()
        || crate::roster_summon::regular()
        || crate::boss_helpers::is_world_of_light_boss_preview_stage(
            smash::app::stage::get_stage_id(),
        )
}

// Both bosses prepare puppet fighters at birth, even without a summon input.
// Skipping only the reservation would let the loaders use nonexistent entries.
// Hook each of these only once: hooking a hook reads its random address as code, which crashes some launches.
#[skyline::hook(replace = reserve)]
unsafe fn reserve_puppet(slot: i32) {
    if !no_puppets() {
        original!()(slot)
    }
}

// Slots 2-7 hold real players in these modes. A dying Dharkon (2-4) or Galeem (5-7) removes
// every "puppet" this calls active, so only a summoned fighter may count as one: a player
// would be gone with stocks unspent.
#[skyline::hook(replace = is_puppet_active)]
unsafe fn puppet_active(slot: i32) -> bool {
    let player = (is_mob_smash() || crate::roster_summon::regular())
        && crate::party::host(slot as usize)
            .is_some_and(|b| !smash::app::lua_bind::WorkModule::is_flag(b, *smash::lib::lua_const::FIGHTER_INSTANCE_WORK_ID_FLAG_METAMON));
    !player && original!()(slot)
}

#[skyline::hook(replace = load_light)]
unsafe fn load_light_puppet(slot: i32, kind: i32, arg2: i32, arg3: i32) {
    if !no_puppets() {
        original!()(slot, kind, arg2, arg3)
    }
}

#[skyline::hook(replace = load_dark)]
unsafe fn load_dark_puppet(slot: i32, kind: i32, arg2: i32, arg3: i32) {
    if !no_puppets() {
        original!()(slot, kind, arg2, arg3)
    }
}

#[skyline::hook(replace = configure)]
unsafe fn configure_puppet(
    item: *mut BattleObjectModuleAccessor,
    slot: i32,
    arg2: i32,
    a: f32,
    b: f32,
    c: f32,
    param: Hash40,
) {
    if PASS.load(std::sync::atomic::Ordering::Acquire) || !no_puppets() {
        original!()(item, slot, arg2, a, b, c, param)
    }
}

static PASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Give a roster puppet the native puppet lifetime parameters (13.0.5 Galeem values).
/// Removes a summoned fighter's entry, as its own blast does when it ends. The game's call
/// reads the entry without checking it is there.
pub(crate) unsafe fn remove_puppet(slot: usize) {
    if slot < 8 && is_puppet_active(slot as i32) {
        deactivate(slot as i32);
    }
}

pub(crate) unsafe fn is_puppet(slot: usize) -> bool {
    is_puppet_active(slot as i32)
}

pub(crate) unsafe fn configure_roster_puppet(boss: *mut BattleObjectModuleAccessor, entry: i32) {
    PASS.store(true, std::sync::atomic::Ordering::Release);
    configure(boss, entry, 480, 1.0, 1.5, 1.0, Hash40::new_raw(0x1b9c71ad7e));
    PASS.store(false, std::sync::atomic::Ordering::Release);
}

static DARK_RETIRE_OFFSET: OnceLock<usize> = OnceLock::new();

// Separate from deactivate_fighter: the native Dharkon finalizer deletes
// fighter entries 2, 3 and 4 directly, even when none were reserved.
#[skyline::hook(offset = *DARK_RETIRE_OFFSET.get().unwrap())]
unsafe fn retire_dark_puppets(this: *mut skyline::libc::c_void) {
    if !is_mob_smash() && !crate::roster_summon::regular() {
        original!()(this)
    }
}

static LIGHT_RETIRE_OFFSET: OnceLock<usize> = OnceLock::new();

#[skyline::hook(offset = *LIGHT_RETIRE_OFFSET.get().unwrap())]
unsafe fn retire_light_puppets(this: *mut skyline::libc::c_void) {
    if !crate::roster_summon::regular() {
        original!()(this)
    }
}

pub(super) fn retire_guards_ready() -> bool {
    LIGHT_RETIRE_OFFSET.get().is_some() && DARK_RETIRE_OFFSET.get().is_some()
}

fn retire_site(words: &[u32], first_slot: usize) -> Option<usize> {
    // Identify the entire three-slot cleanup, not a generic fighter destructor.
    // Each block releases its entry, clears the exact slot and decrements the count.
    let mut matches = words.windows(66).enumerate().filter(|(_, w)| {
        w[..4] == [0xf81d0ff5, 0xa9014ff4, 0xa9027bfd, 0x910083fd]
            && w[62..] == [0xa9427bfd, 0xa9414ff4, 0xf84307f5, 0xd65f03c0]
            && [7, 26, 45].iter().enumerate().all(|(j, &s)| {
                let disp = ((4 + first_slot + j) << 10) as u32;
                let load = 0xf9400293 | disp;
                let clear = 0xf900029f | disp;
                w[s] == load
                    && w[s + 7] == load
                    && w[s + 8] == clear
                    && w[s + 1] == if s == 45 { 0xb4000213 } else { 0xb4000253 }
                    && w[s + 2..s + 4] == [0x320003e1, 0xaa1303e0]
                    && [4, 6, 11, 13].iter().all(|&k| w[s + k] >> 26 == 0b100101)
                    && w[s + 14..s + 17] == [0xb940a288, 0x51000508, 0xb900a288]
            })
    });
    let (offset, _) = matches.next()?;
    matches.next().is_none().then_some(offset)
}

unsafe fn install_dark_retire_guard() {
    use skyline::hooks::{getRegionAddress, Region};
    let text = getRegionAddress(Region::Text) as usize;
    let end = getRegionAddress(Region::Rodata) as usize;
    let start = reserve as *const () as usize;
    if start < text || start >= end || start % 4 != 0 {
        return;
    }
    // Both routines are in the same native boss-manager implementation.
    let start = start.saturating_sub(0x4000).max(text);
    let words = std::slice::from_raw_parts(start as *const u32, (end - start).min(0x8000) / 4);
    if let Some(i) = retire_site(words, 5) {
        if LIGHT_RETIRE_OFFSET.set(start - text + i * 4).is_ok() {
            skyline::install_hook!(retire_light_puppets);
        }
    }
    if let Some(i) = retire_site(words, 2) {
        if DARK_RETIRE_OFFSET.set(start - text + i * 4).is_ok() {
            skyline::install_hook!(retire_dark_puppets);
        }
    } else {
        println!("[PB][MobSmash] Unknown Dharkon cleanup; leaving native finalizer unchanged");
    }
}

pub(super) fn install() {
    unsafe { install_dark_retire_guard() };
    skyline::install_hooks!(
        reserve_puppet,
        puppet_active,
        load_light_puppet,
        load_dark_puppet,
        configure_puppet
    );
}

#[cfg(test)]
mod tests {
    use super::retire_site;
    fn dark_retire_site(words: &[u32]) -> Option<usize> {
        retire_site(words, 2)
    }

    #[test]
    fn identifies_only_one_complete_dharkon_cleanup() {
        // 13.0.5: the neighboring Galeem routine has the same shape but clears slots 5-7.
        fn cleanup(first_slot: u32) -> Vec<u32> {
            let mut w = vec![0xf81d0ff5, 0xa9014ff4, 0xa9027bfd, 0x910083fd, 0xd001e335];
            for i in 0..3 {
                let disp = (4 + first_slot + i) << 10;
                w.extend([
                    0xf9427ea8,
                    0xf9400114,
                    0xf9400293 | disp,
                    if i == 2 { 0xb4000213 } else { 0xb4000253 },
                    0x320003e1,
                    0xaa1303e0,
                    0x97bffe65,
                    0xaa1303e0,
                    0x97bffa77,
                    0xf9400293 | disp,
                    0xf900029f | disp,
                    0xb40000b3,
                    0xaa1303e0,
                    0x97bff992,
                    0xaa1303e0,
                    0x948b6c08,
                    0xb940a288,
                    0x51000508,
                    0xb900a288,
                ]);
            }
            w.extend([0xa9427bfd, 0xa9414ff4, 0xf84307f5, 0xd65f03c0]);
            w
        }

        let light = cleanup(5);
        let dark = cleanup(2);
        assert_eq!(retire_site(&light, 5), Some(0));
        assert_eq!(retire_site(&dark, 5), None);
        assert_eq!(dark_retire_site(&light), None);
        assert_eq!(
            dark_retire_site(&[&light[..], &dark].concat()),
            Some(light.len())
        );
        assert_eq!(dark_retire_site(&dark[..dark.len() - 1]), None);
        assert_eq!(dark_retire_site(&[&dark[..], &dark].concat()), None);
        let mut changed = dark;
        changed[45 + 8] = 0xd503201f; // No longer clears its third slot.
        assert_eq!(dark_retire_site(&changed), None);
    }
}
