//! The game's boss finish for the last boss to die. A boss's dead status starts the boss
//! manager's finish: a hit flash, a close cut-in camera on the boss, then slow motion.
//! Only the last boss still fighting gets it. Other deaths skip it and keep the mod's own
//! short death camera, which would otherwise cancel the finish. 13.0.5 offsets only.
use skyline::hooks::{getRegionAddress, Region};
use smash::app::{lua_bind::*, BattleObjectModuleAccessor};
use smash::lib::lua_const::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Starts the boss manager's finish for one boss: (manager data, object id, item kind, param group).
const START_FINISH: usize = 0x4eb4b0;
const SIGNATURE: [u32; 2] = [0xa9bd57f6, 0xa9014ff4];
/// Boss manager singleton; its data (+8) runs the finish states at +0x170.
const BOSS_MANAGER: usize = 0x52b8ef8;
/// Finish states: 1 holds the cut-in camera, 2 is the slow motion.
const FINISH_STATE: usize = 0x170;

static BASE: AtomicUsize = AtomicUsize::new(0);

unsafe fn manager_data() -> usize {
    let base = BASE.load(Relaxed);
    let manager = if base == 0 { 0 } else { ((base + BOSS_MANAGER) as *const usize).read() };
    if manager == 0 { 0 } else { ((manager + 8) as *const usize).read() }
}

/// A boss other than `id` that is still fighting.
unsafe fn other_boss_fighting(id: u32) -> bool {
    crate::boss_intro::boss_items().iter().any(|&(other, boma, _)| {
        let status = StatusModule::status_kind(boma);
        other != id && status != *ITEM_STATUS_KIND_DEAD && status != *ITEM_STATUS_KIND_STANDBY
    })
}

#[skyline::hook(offset = START_FINISH)]
unsafe fn start_finish(data: usize, id: u32, kind: i32, params: u64) {
    if other_boss_fighting(id) {
        crate::boss_log!("[PB][BossFinish] {id:#x} kind {kind}: another boss still fighting; no finish");
        return;
    }
    crate::boss_log!("[PB][BossFinish] {id:#x} kind {kind}: last boss; the game's finish plays");
    call_original!(data, id, kind, params);
}

/// This boss's death uses the game's finish camera and slow motion instead of the mod's own:
/// it is the last boss still fighting, or the last boss's finish is playing.
pub(crate) unsafe fn native(boss_boma: *mut BattleObjectModuleAccessor) -> bool {
    let data = manager_data();
    let state = if data == 0 { 0 } else { ((data + FINISH_STATE) as *const i32).read() };
    data != 0 && (state == 1 || state == 2 || !other_boss_fighting((*boss_boma).battle_object_id))
}

pub(super) fn install() {
    if *crate::selection::TITLE_VERSION != (13, 0, 5) {
        return;
    }
    unsafe {
        let text = getRegionAddress(Region::Text) as usize;
        let code = (text + START_FINISH) as *const u32;
        if !SIGNATURE.iter().enumerate().all(|(i, &word)| code.add(i).read() == word)
            || !crate::boss_bar::open_manager(text)
        {
            println!("[PB][BossFinish] native boss finish differs or no boss manager; off");
            return;
        }
        BASE.store(text, Relaxed);
    }
    skyline::install_hook!(start_finish);
}

