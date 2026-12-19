//! Boss entrance motions play their sounds as status sounds. The game sometimes drops those on
//! the entrance's first frame, and the hands' team entrance leaves the entry status as it starts,
//! which cuts them. Entrance motions play them as ordinary sounds, which run to their end.
use skyline::hooks::{getRegionAddress, A64InlineHook, InlineCtx, Region};
use smash::app::{lua_bind::{MotionModule, SoundModule}, utility, BattleObjectModuleAccessor as Boma};
use smash::lib::lua_const::*;
use smash::phx::Hash40;

// sv_animcmd::PLAY_STATUS once x8 holds the module's play_status_se and before the call.
const PLAY_STATUS: usize = 0x22b4288;
const SIGNATURE: [(usize, u32); 3] =
    [(PLAY_STATUS - 8, 0xf9406108), (PLAY_STATUS, 0x2a1f03e3), (PLAY_STATUS + 8, 0xd63f0100)];
// SoundModule vtable: play_se.
const PLAY_SE: usize = 0xa8;

unsafe extern "C" fn play_status(ctx: &mut InlineCtx) {
    let boma = ctx.registers[20].x() as *mut Boma;
    if boma.is_null()
        || utility::get_category(&mut *boma) != *BATTLE_OBJECT_CATEGORY_ITEM
        || !crate::ai_diagnostics::is_known_boss_item_kind(utility::get_kind(&mut *boma))
    {
        return;
    }
    let motion = MotionModule::motion_kind(boma);
    // The team entrance can start twice in one frame; a second ordinary copy would double it.
    let hash = Hash40::new_raw(ctx.registers[1].x());
    if (motion == smash::hash40("entry") || motion == smash::hash40("entry2"))
        && !SoundModule::is_playing(boma, hash)
    {
        // play_se(module, hash, true, false, false, false, 0), as ACMD PLAY_SE calls it.
        let vtable = *(ctx.registers[0].x() as *const *const u64);
        ctx.registers[8].set_x(*vtable.add(PLAY_SE / 8));
        ctx.registers[5].set_x(0);
        ctx.registers[6].set_x(0);
    }
}

pub(super) fn install() {
    if *crate::selection::TITLE_VERSION != (13, 0, 5) {
        return;
    }
    unsafe {
        let text = getRegionAddress(Region::Text) as usize;
        if !SIGNATURE.iter().all(|&(off, word)| ((text + off) as *const u32).read() == word) {
            println!("[PB][EntrySound] native PLAY_STATUS differs; boss entrance sounds unchanged");
            return;
        }
        A64InlineHook((text + PLAY_STATUS) as _, play_status as _);
    }
}
