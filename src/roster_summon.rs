//! A tagged Ditto supplies a temporary fighter without borrowing another player's stock.
use parking_lot::Mutex;
use skyline::hooks::{getRegionAddress, A64InlineHook, InlineCtx, Region};
use smash::{
    app::{
        self, lua_bind::*, sv_battle_object as bo, BattleObjectModuleAccessor as Boma,
        FighterEntryID,
    },
    lib::lua_const::*,
};
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    OnceLock,
};
const INVALID: u32 = 0x50000000;
#[derive(Clone, Copy)]
struct Lease {
    body: u32,
    host: u32,
    item: u32,
    kind: i32,
    child: u32,
    ticks: u32,
    born: u32,
    ai: usize,
    light: bool,
    /// Loaded as the boss's own light/dark puppet (see `load_type`).
    native: bool,
    /// The fighter has been lifted to drop in (see `drop_in`).
    dropped: bool,
}
static LEASES: Mutex<[Option<Lease>; 8]> = Mutex::new([None; 8]);
static LAST: Mutex<[i32; 8]> = Mutex::new([-1; 8]);
static CPU_SITE: OnceLock<usize> = OnceLock::new();
static MODE_BYTE: OnceLock<usize> = OnceLock::new();
static METAMON_LOAD: OnceLock<usize> = OnceLock::new();
static NO_STALL: OnceLock<NoStall> = OnceLock::new();
/// A summon is replacing an old fighter this frame (see `release_bank`).
static REPLACING: AtomicBool = AtomicBool::new(false);
/// Sound banks of replaced fighters that are still unloading: (bank, generation).
static UNLOADING: Mutex<Vec<(usize, i32)>> = Mutex::new(Vec::new());
/// Each boss's last fighter, (object id, frames since it left), until its weapons are cleared.
static LEFTOVER: Mutex<[Option<(u32, u32)>; 8]> = Mutex::new([None; 8]);
static HUMAN_ROUTES: AtomicU8 = AtomicU8::new(0);
/// Bosses whose body is hidden while their puppet fights.
static HIDDEN: AtomicU8 = AtomicU8::new(0);
/// Per-boss frame clock and the frame a CPU boss may summon again.
static CLOCK: Mutex<[(u32, u32); 8]> = Mutex::new([(0, 0); 8]);
// A puppet sent off by `abandon`, and when (see `remove_stray`).
static STRAY: Mutex<[(u32, u32); 8]> = Mutex::new([(0, 0); 8]);
/// Clock frame a hidden boss began its return teleport (0 = not returning).
static RETURNING: Mutex<[u32; 8]> = Mutex::new([0; 8]);
/// Native TELEPORT plays a vanish (teleport_start) first, then this appear motion at the new spot.
const TELEPORT_END_MOTION: u64 = 0xc57f0d485;
/// Native puppet life (13.0.5 Galeem configure: 480 frames, then SUICIDE_BOMB).
const PUPPET_LIFE: u32 = 480;
/// A CPU boss would otherwise re-summon as soon as it returns and stay hidden.
const CPU_COOLDOWN: u32 = 600;
/// Native puppets show sys_explosion_sign for their last 150 frames.
const READY_FRAMES: u32 = 150;
/// Frames a Ditto may take to release its fighter; a slow first load of the
/// fighter can pass 300.
const BIND_LIMIT: u32 = 600;

// The native getter initializes the mode singleton before reading this byte.
pub unsafe fn regular() -> bool {
    let Some(&addr) = MODE_BYTE.get() else {
        return false;
    };
    !crate::mob_smash::is_mob_smash() && std::ptr::read_volatile(addr as *const u8) & 0xfe == 0
}

/// Match lifecycle reset: forget the lease, the hidden phase and the cooldown.
pub fn reset(n: usize) {
    if n < 8 {
        release(n);
        HIDDEN.fetch_and(!(1 << n), Ordering::Release);
        CLOCK.lock()[n] = (0, 0);
        RETURNING.lock()[n] = 0;
        LEFTOVER.lock()[n] = None;
    }
}
/// The summoned fighter is gone and the boss is teleporting back in.
pub fn returning(n: usize) -> bool {
    RETURNING.lock().get(n).is_some_and(|&t| t != 0)
}
fn release(n: usize) {
    if n < 8 {
        let lease = LEASES.lock()[n].take();
        HUMAN_ROUTES.fetch_and(!(1 << n), Ordering::Release);
        if lease.is_some() {
            let mut c = CLOCK.lock();
            c[n].1 = c[n].0 + CPU_COOLDOWN;
        }
        if let Some(x) = lease.filter(|x| x.child != INVALID) {
            // The boss plays the puppet's countdown (see `lease_tick`); it ends with the puppet.
            if let Some(body) = unsafe { obj(x.body) } {
                unsafe { SoundModule::stop_se(body, smash::phx::Hash40::new_raw(countdown_se(x.light)), 0) };
            }
            LEFTOVER.lock()[n] = Some((x.child, 0));
            crate::boss_log!("[PB][RosterSummon] release entry={n} child={:x} body={:x}", x.child, x.body);
        }
    }
}
/// Without its lease the blast stops halfway and the fighter stays, unseen but still hittable,
/// for the rest of the match: a boss knocked out mid-summon left one each life (13.0.5).
/// A second on, remove it the way a finished blast does.
unsafe fn remove_stray(n: usize, now: u32) {
    let (id, since) = STRAY.lock()[n];
    if id == 0 || now.wrapping_sub(since) < 60 {
        return;
    }
    STRAY.lock()[n] = (0, 0);
    if let Some(b) = obj(id) {
        let slot = crate::boss_helpers::entry_id(b);
        crate::boss_log!("[PB][RosterSummon] removed {id:x} (entry {slot}), stuck in its blast");
        crate::mob_smash::remove_puppet(slot);
    }
}
/// End a lease early without leaving its fighter behind as a CPU puppet: blow
/// the puppet up, or take back a Ditto that has not released one yet.
unsafe fn abandon(n: usize, x: &Lease, child: Option<*mut Boma>) {
    if let Some(b) = child.or_else(|| obj(x.child)) {
        StatusModule::change_status_request_from_script(b, *FIGHTER_STATUS_KIND_SUICIDE_BOMB, false);
        STRAY.lock()[n] = ((*b).battle_object_id, CLOCK.lock()[n].0);
    } else if let Some(item) = obj(x.item).filter(|&i| StatusModule::status_kind(i) != *ITEM_STATUS_KIND_LOST) {
        let manager = crate::boss_helpers::item_manager();
        if !manager.is_null() {
            ItemManager::remove_item_from_id(manager, (*item).battle_object_id);
        }
    }
    crate::boss_log!("[PB][RosterSummon] abandon entry={n} child={:x}", x.child);
    release(n);
}
unsafe fn obj(id: u32) -> Option<*mut Boma> {
    if id == INVALID || !bo::is_active(id) {
        return None;
    }
    let p = bo::module_accessor(id);
    (!p.is_null()).then_some(p)
}
unsafe fn landing_point(host: *mut Boma, body: *mut Boma) -> Option<smash::phx::Vector3f> {
    use smash::phx::{Vector2f, Vector3f};
    let x = PostureModule::pos_x(body);
    let y = PostureModule::pos_y(body).max(70.);
    for xx in [x, x * 0.5, 0.] {
        if let Some(hit) = crate::aim::ray_hit(host, Vector2f { x: xx, y }, Vector2f { x: 0., y: -300. }) {
            return Some(Vector3f {
                x: hit.x,
                y: hit.y + 4.,
                z: 0.,
            });
        }
    }
    None
}
fn pick_kind(pool: &[i32; 4], occupied: &[i32], last: i32, roll: usize) -> Option<i32> {
    for allow_repeat in [false, true] {
        for offset in 0..pool.len() {
            let k = pool[(roll % pool.len() + offset) % pool.len()];
            if !occupied.contains(&k) && (allow_repeat || k != last) {
                return Some(k);
            }
        }
    }
    None
}

/// Per boss entry: a Ditto thrown for an entrance stand-in, and the fighter kind it releases (see `pick`).
static STAND_INS: Mutex<[(u32, i32); 8]> = Mutex::new([(INVALID, 0); 8]);

/// A Ditto can bring in a stand-in fighter now: regular Smash, hooks in, a free entry.
pub(crate) unsafe fn stand_in_room() -> bool {
    let manager = crate::boss_helpers::fighter_manager();
    CPU_SITE.get().is_some() && regular() && !manager.is_null() && FighterManager::entry_count(manager) < 8
}

/// Drops a hidden Ditto at `host`'s feet that releases a `kind` fighter, for an entrance with a
/// second fighter in it. Needs Ditto's files in (`preload_item`). Returns the Ditto's object id.
pub(crate) unsafe fn throw_stand_in(host: *mut Boma, kind: i32) -> Option<u32> {
    let n = crate::boss_helpers::entry_id(host);
    if n >= 8 || !stand_in_room() {
        return None;
    }
    let slot = [*FIGHTER_HAVE_ITEM_WORK_MAIN, *FIGHTER_HAVE_ITEM_WORK_TEMPORARY]
        .into_iter()
        .find(|&s| !ItemModule::is_have_item(host, s))?;
    ItemModule::have_item(host, app::ItemKind(*ITEM_KIND_METAMON), 0, slot, false, false);
    let id = ItemModule::get_have_item_id(host, slot) as u32;
    let item = obj(id).filter(|&i| app::utility::get_kind(&mut *i) == *ITEM_KIND_METAMON)?;
    STAND_INS.lock()[n] = (id, kind);
    ItemModule::throw_item(host, 0., 0., 0., slot, true, 0.);
    let pos = smash::phx::Vector3f { x: PostureModule::pos_x(host), y: PostureModule::pos_y(host), z: 0. };
    PostureModule::set_pos(item, &pos);
    StatusModule::change_status_request_from_script(item, *ITEM_METAMON_STATUS_KIND_WAIT, false);
    VisibilityModule::set_whole(item, false);
    crate::boss_log!("[PB][RosterSummon] stand-in Ditto {id:x} for entry={n} kind={kind}");
    Some(id)
}

/// The fighter a stand-in Ditto has released, once it is out. Keeps the Ditto unseen meanwhile.
pub(crate) unsafe fn stand_in_fighter(item: u32, kind: i32) -> Option<*mut Boma> {
    let i = obj(item).filter(|&i| app::utility::get_kind(&mut *i) == *ITEM_KIND_METAMON)?;
    VisibilityModule::set_whole(i, false);
    let b = obj(TeamModule::team_owner_id(i) as u32)?;
    (app::utility::get_category(&mut *b) == *BATTLE_OBJECT_CATEGORY_FIGHTER
        && WorkModule::is_flag(b, *FIGHTER_INSTANCE_WORK_ID_FLAG_METAMON)
        && app::utility::get_kind(&mut *b) == kind)
        .then_some(b)
}

/// Takes entry `n`'s stand-in away: its fighter's entry, as a finished summon's, and the Ditto if still out.
pub(crate) unsafe fn remove_stand_in(n: usize, fighter: Option<u32>) {
    if n >= 8 {
        return;
    }
    let (item, _) = std::mem::replace(&mut STAND_INS.lock()[n], (INVALID, 0));
    if let Some((b, fighter)) = fighter.and_then(|id| Some((obj(id)?, id))) {
        let slot = crate::boss_helpers::entry_id(b);
        crate::boss_log!("[PB][RosterSummon] stand-in {fighter:x} (entry {slot}) leaves; puppet {}", slot < 8 && crate::mob_smash::is_puppet(slot));
        crate::mob_smash::remove_puppet(slot);
    }
    if let Some(i) = obj(item).filter(|&i| StatusModule::status_kind(i) != *ITEM_STATUS_KIND_LOST) {
        let manager = crate::boss_helpers::item_manager();
        if !manager.is_null() {
            ItemManager::remove_item_from_id(manager, (*i).battle_object_id);
        }
    }
}

/// A new battle: no stand-in Ditto is out.
pub(crate) fn forget_stand_ins() {
    *STAND_INS.lock() = [(INVALID, 0); 8];
}

pub fn has_fighter(n: usize) -> bool {
    n < 8 && LEASES.lock()[n].is_some()
}

/// False while this boss has a fighter out or, for a CPU, while its re-summon wait runs.
pub unsafe fn can_start(n: usize) -> bool {
    if n >= 8 || LEASES.lock()[n].is_some() {
        return false;
    }
    let manager = crate::boss_helpers::fighter_manager();
    let (now, ready) = CLOCK.lock()[n];
    !(now < ready && !manager.is_null() && crate::boss_helpers::is_operation_cpu_entry(manager, n))
}

pub unsafe fn start(host: *mut Boma, body: *mut Boma, light: bool) {
    let n = crate::boss_helpers::entry_id(host);
    if !can_start(n) {
        return;
    }
    let manager = crate::boss_helpers::fighter_manager();
    if manager.is_null() || FighterManager::entry_count(manager) >= 8 {
        return;
    }
    let Some(slot) = [
        *FIGHTER_HAVE_ITEM_WORK_MAIN,
        *FIGHTER_HAVE_ITEM_WORK_TEMPORARY,
    ]
    .into_iter()
    .find(|&s| !ItemModule::is_have_item(host, s)) else {
        return;
    };
    let Some(pos) = landing_point(host, body) else {
        return;
    };
    let pool = [
        *FIGHTER_KIND_LINK,
        *FIGHTER_KIND_FOX,
        *FIGHTER_KIND_SAMUS,
        *FIGHTER_KIND_CAPTAIN,
    ];
    let mut occupied = [-1; 16];
    // The other boss can request a fighter before its child has an active entry.
    for (kind, lease) in occupied[8..].iter_mut().zip(LEASES.lock().iter()) {
        if let Some(x) = lease { *kind = x.kind; }
    }
    for (slot, kind) in occupied[..8].iter_mut().enumerate() {
        let entry = FighterManager::get_fighter_entry(manager, FighterEntryID(slot as i32))
            as *mut app::FighterEntry;
        if !entry.is_null() {
            let id = smash::app::lua_bind::FighterEntry::current_fighter_id(entry);
            if let Ok(id) = u32::try_from(id) {
                if let Some(actor) = obj(id) {
                    *kind = app::utility::get_kind(&mut *actor);
                }
            }
        }
    }
    let i = app::sv_math::rand(smash::hash40("fighter"), pool.len() as i32) as usize;
    let Some(kind) = pick_kind(&pool, &occupied, LAST.lock()[n], i) else {
        return;
    };
    ItemModule::have_item(
        host,
        app::ItemKind(*ITEM_KIND_METAMON),
        0,
        slot,
        false,
        false,
    );
    let id = ItemModule::get_have_item_id(host, slot) as u32;
    let Some(item) = obj(id) else { return };
    if app::utility::get_kind(&mut *item) != *ITEM_KIND_METAMON {
        return;
    }
    LAST.lock()[n] = kind;
    LEASES.lock()[n] = Some(Lease {
        body: (*body).battle_object_id,
        host: (*host).battle_object_id,
        item: id,
        kind: kind,
        child: INVALID,
        ticks: 0,
        born: 0,
        ai: 0,
        light,
        native: false,
        dropped: false,
    });
    ItemModule::throw_item(host, 0., 0., 0., slot, true, 0.);

    PostureModule::set_pos(item, &pos);

    StatusModule::change_status_request_from_script(item, *ITEM_METAMON_STATUS_KIND_WAIT, false);
    StatusModule::change_status_request_from_script(body, cast_status(light), false);
    crate::boss_log!("[PB][RosterSummon] start entry={n} light={light} kind={kind}");
}
/// Game code behind the summon's stalls (13.0.5): the main thread slept until files were in
/// or out, and destroyed the last summoned fighter with all its weapons in one frame.
struct NoStall {
    /// Loads an item's files in the background, once per match: (item files, kind, true).
    load_item: extern "C" fn(usize, i32, bool),
    /// The game's own pointer to them, filled in after the plugin loads.
    item_files: *const *const usize,
    /// Asks the sound thread to unload a sound bank; true until it has.
    unload: extern "C" fn(usize) -> bool,
    destroy: extern "C" fn(u32),
    fighters: *const *const usize,
}
unsafe impl Send for NoStall {}
unsafe impl Sync for NoStall {}

/// Asks for an item kind's files in the background; false if this game version can't.
/// Only items the match rules allow are loaded up front.
pub(crate) unsafe fn preload_item(kind: i32) -> bool {
    let Some(g) = NO_STALL.get() else { return false };
    let files = (*g.item_files).as_ref().copied().unwrap_or(0);
    if files != 0 {
        (g.load_item)(files, kind, true);
    }
    files != 0
}

/// True while `bank` is ours alone and the sound thread still has it.
unsafe fn still_unloading(g: &NoStall, bank: usize, generation: i32) -> bool {
    let (users, live) = (*((bank + 4) as *const i32), *((bank + 0x58) as *const u8) != 0);
    if !live || *(bank as *const i32) != generation || users != 1 {
        return false;
    }
    if (g.unload)(bank + 8) {
        return true;
    }
    // Asked already: is the sound thread's own object for the bank finished?
    let sound = *((bank + 0x10) as *const *const *const usize);
    if sound.is_null() {
        return false;
    }
    let finished: extern "C" fn(*const *const usize) -> bool = std::mem::transmute(*(*sound).add(4));
    !finished(sound)
}

/// Gives a sound bank back. A summon reuses the place of the last summoned fighter, and the
/// game then slept on every bank of that fighter and its weapons. Let those finish later.
#[skyline::hook(offset = SOUND_BANK_RELEASE)]
unsafe fn release_bank(handle: *mut (usize, i32)) {
    if REPLACING.load(Ordering::Acquire) {
        let (bank, generation) = *handle;
        let g = NO_STALL.get();
        if bank != 0 && generation != -1 && g.is_some_and(|g| still_unloading(g, bank, generation)) {
            UNLOADING.lock().push((bank, generation));
            *handle = (0, -1);
            return;
        }
    }
    original!()(handle)
}
const SOUND_BANK_RELEASE: usize = 0x3737e70;

/// Every frame, right after the game's own place for destroying a fighter that is replaced.
unsafe extern "C" fn after_replacing(_: &mut InlineCtx) {
    REPLACING.store(false, Ordering::Release);
    let Some(g) = NO_STALL.get() else { return };
    let mut banks = std::mem::take(&mut *UNLOADING.lock());
    banks.retain(|&(bank, generation)| {
        let busy = still_unloading(g, bank, generation);
        if !busy {
            release_bank(&mut (bank, generation));
        }
        busy
    });
    UNLOADING.lock().append(&mut banks);
    for slot in LEFTOVER.lock().iter_mut() {
        let Some((id, age)) = slot else { continue };
        *age += 1;
        if !clear_weapon(g, *id) || *age > WEAPON_LIMIT {
            crate::boss_log!("[PB][RosterSummon] cleared {id:x}'s weapons in {age} frames");
            *slot = None;
        }
    }
}
/// A weapon still in flight this long after its fighter is left to the game.
const WEAPON_LIMIT: u32 = 600;

/// A dead fighter keeps its place, and up to 20 weapon objects, until the next summon needs
/// the place. Destroys one unused weapon the way the game then would; false when none is left.
unsafe fn clear_weapon(g: &NoStall, id: u32) -> bool {
    let pool = (*g.fighters).as_ref().copied().unwrap_or(0) as *const usize;
    let index = (id >> 16 & 0xfff) as usize;
    if pool.is_null() || index >= *(pool.add(3) as *const u32) as usize {
        return false;
    }
    let fighter = *pool.add(1) + index * 0xf940;
    if *((fighter + 8) as *const u32) != id || bo::is_active(id) {
        return false;
    }
    let articles = *((*((fighter + 0x20) as *const usize) + 0x98) as *const usize);
    let weapons = *((articles + 0x240) as *const usize);
    if weapons == 0 || *((weapons + 0x18) as *const usize) != weapons + 0x20 {
        return false;
    }
    let count = *((weapons + 0x10) as *const u32) as usize;
    let mut in_use = false;
    for slot in std::slice::from_raw_parts_mut((weapons + 0x20) as *mut *const *const usize, count.min(64)) {
        if slot.is_null() {
            continue;
        }
        let functions = **slot;
        let used: extern "C" fn(*const *const usize) -> bool = std::mem::transmute(*functions.add(26));
        if used(*slot) {
            in_use = true;
            continue;
        }
        let weapon_id: extern "C" fn(*const *const usize) -> u32 = std::mem::transmute(*functions.add(6));
        REPLACING.store(true, Ordering::Release);
        (g.destroy)(weapon_id(*slot));
        REPLACING.store(false, Ordering::Release);
        *slot = std::ptr::null();
        return true;
    }
    in_use
}

/// Height above its landing point that a puppet drops in from.
const DROP_HEIGHT: f32 = 60.;
/// Countdown sound the game plays for a light puppet, and for a dark one or a Ditto copy.
fn countdown_se(light: bool) -> u64 {
    if light { 0x1ebe9a26bd } else { 0x1d6a483045 }
}
/// The native summon starts its fighter above the stage (Galeem 13.0.5 +0x4704dc,
/// Dharkon +0x3b528c) in a column of light (`sys_zakomii_in`) with the boss's appear
/// sound, and the fighter falls in.
unsafe fn drop_in(child: *mut Boma, body: *mut Boma, light: bool) {
    let pos = smash::phx::Vector3f {
        x: PostureModule::pos_x(child),
        y: PostureModule::pos_y(child) + DROP_HEIGHT,
        z: 0.,
    };
    PostureModule::set_pos(child, &pos);
    StatusModule::change_status_request_from_script(child, *FIGHTER_STATUS_KIND_FALL, false);
    let zero = smash::phx::Vector3f { x: 0., y: 0., z: 0. };
    EffectModule::req(body, smash::phx::Hash40::new_raw(0xe87f9a789), &pos, &zero, 1.0, 0, -1, false, 0);
    let se = if light { 0x18ccecf813 } else { 0x17ebb84f53 };
    SoundModule::play_se(body, smash::phx::Hash40::new_raw(se), true, false, false, false, app::enSEType(0));
}
/// Native cast motions (180 frames); Galeem's runs 720 frames on Dharkon.
fn cast_motion(light: bool) -> u64 {
    if light { 0x1469f80726 } else { 0xe12fc6e34 }
}
fn cast_status(light: bool) -> i32 {
    if light { *ITEM_KIILA_STATUS_KIND_SUMMON_FIGHTER } else { *ITEM_DARZ_STATUS_KIND_SUMMON_FIGHTER }
}

/// The boss casts, stays hidden while its puppet fights, then teleports back.
pub unsafe fn tick(host: *mut Boma, body: *mut Boma, dead: bool) -> bool {
    let n = crate::boss_helpers::entry_id(host);
    if n >= 8 || body.is_null() {
        return false;
    }
    let now = {
        let mut c = CLOCK.lock();
        c[n].0 += 1;
        c[n].0
    };
    // Otherwise the first summon waits for Ditto's files.
    if now == 1 && regular() {
        let _ = preload_item(*ITEM_KIND_METAMON);
    }
    remove_stray(n, now);
    let light = app::utility::get_kind(&mut *body) == *ITEM_KIND_KIILA;
    let teleport = if light { *ITEM_KIILA_STATUS_KIND_TELEPORT } else { *ITEM_DARZ_STATUS_KIND_TELEPORT };
    let since = RETURNING.lock()[n];
    if since != 0 {
        // Stay hidden until the appear motion plays: before it (the vanish half, and any
        // frame between) the parked body shows in its bind pose.
        let st = StatusModule::status_kind(body);
        let motion = MotionModule::motion_kind(body);
        let vanishing = st == teleport && motion != TELEPORT_END_MOTION;
        let pending = now - since < 3 && st != teleport;
        if dead || now - since > 120 || !(vanishing || pending) {
            crate::boss_log!("[PB][RosterSummon] back entry={n} status={st} motion={motion:#x} after {} frames", now - since);
            RETURNING.lock()[n] = 0;
            VisibilityModule::set_whole(body, true);
            HitModule::set_whole(body, app::HitStatus(*HIT_STATUS_NORMAL), 0);
        } else {
            VisibilityModule::set_whole(body, false);
        }
    }
    let leased = LEASES.lock()[n].is_some();
    if leased && lease_tick(host, body, dead) {
        let st = StatusModule::status_kind(body);
        if st == cast_status(light) && HIDDEN.load(Ordering::Acquire) & (1 << n) == 0 {
            if MotionModule::motion_kind(body) != cast_motion(light) {
                MotionModule::change_motion(body, smash::phx::Hash40::new_raw(cast_motion(light)), 0.0, 1.0, false, 0.0, false, false);
            } else if MotionModule::frame(body) >= MotionModule::end_frame(body) - 1.0 {
                HIDDEN.fetch_or(1 << n, Ordering::Release);
            }
        }
        if HIDDEN.load(Ordering::Acquire) & (1 << n) != 0 {
            // Native SUMMON_FIGHTER_WAIT teleports out at once without a native puppet,
            // so the body is parked in NONE (no script moves it) and hidden here.
            if st != *ITEM_STATUS_KIND_NONE {
                StatusModule::change_status_request_from_script(body, *ITEM_STATUS_KIND_NONE, false);
            }
            VisibilityModule::set_whole(body, false);
            HitModule::set_whole(body, app::HitStatus(*HIT_STATUS_OFF), 0);
        }
        return true;
    }
    let was_hidden = HIDDEN.fetch_and(!(1 << n), Ordering::AcqRel) & (1 << n) != 0;
    if leased && !dead && (was_hidden || StatusModule::status_kind(body) == cast_status(light)) {
        StatusModule::change_status_request_from_script(body, teleport, false);
        if was_hidden {
            RETURNING.lock()[n] = now;
        }
    } else if was_hidden {
        VisibilityModule::set_whole(body, true);
        HitModule::set_whole(body, app::HitStatus(*HIT_STATUS_NORMAL), 0);
    }
    false
}

unsafe fn lease_tick(host: *mut Boma, body: *mut Boma, dead: bool) -> bool {
    let n = crate::boss_helpers::entry_id(host);
    let Some(mut x) = LEASES.lock().get(n).copied().flatten() else {
        return false;
    };
    // Once the puppet is out it is followed by itself: its Ditto may be gone.
    let item = obj(x.item).filter(|&i| {
        app::utility::get_kind(&mut *i) == *ITEM_KIND_METAMON
            && StatusModule::status_kind(i) != *ITEM_STATUS_KIND_LOST
    });
    if dead
        || body.is_null()
        || x.body != (*body).battle_object_id
        || x.host != (*host).battle_object_id
        || (item.is_none() && x.child == INVALID)
    {
        abandon(n, &x, None);
        return false;
    }
    x.ticks += 1;
    let id = item.map_or(x.child, |i| TeamModule::team_owner_id(i) as u32);
    let child = obj(id).filter(|&b| {
        id != x.host
            && app::utility::get_category(&mut *b) == *BATTLE_OBJECT_CATEGORY_FIGHTER
            && WorkModule::is_flag(b, *FIGHTER_INSTANCE_WORK_ID_FLAG_METAMON)
            && app::utility::get_kind(&mut *b) == x.kind
    });
    if let Some(b) = child {
        if !x.dropped {
            x.dropped = true;
            drop_in(b, body, x.light);
        }
        if x.child == INVALID {
            let cm = crate::boss_helpers::fighter_manager();
            let cn = crate::boss_helpers::entry_id(b);
            if cm.is_null() || cn >= 8 {
                abandon(n, &x, child);
                return false;
            }
            let e = FighterManager::get_fighter_entry(cm, FighterEntryID(cn as i32)) as *const u8;
            if e.is_null() {
                abandon(n, &x, child);
                return false;
            }
            if !crate::boss_helpers::is_operation_cpu_entry(cm, n) {
                // Native Ditto AI belongs to the temporary child, not the owner or an opponent.
                let ctl = *(e.add(0x4178) as *const *const u8);
                if !ctl.is_null() {
                    x.ai = *(ctl.add(0x58) as *const usize);
                }
                if x.ai == 0 {
                    // The child can appear a frame or two before its AI does.
                    if x.ticks > BIND_LIMIT {
                        abandon(n, &x, child);
                        return false;
                    }
                    LEASES.lock()[n] = Some(x);
                    return true;
                }
            }
            x.child = id;
            x.born = x.ticks;
            crate::mob_smash::configure_roster_puppet(body, cn as i32);
            WorkModule::set_int(b, PUPPET_LIFE as i32, *FIGHTER_INSTANCE_WORK_ID_INT_SUMMON_LIFE);
            crate::boss_log!(
                "[PB][RosterSummon] bind entry={n} child={id:x} kind={} human={}",
                x.kind,
                x.ai != 0
            );
        } else if x.child != id {
            abandon(n, &x, None);
            return false;
        }
    } else if x.child != INVALID {
        release(n); // the puppet is gone: exploded or KO'd
        return false;
    } else if x.ticks > BIND_LIMIT {
        abandon(n, &x, None);
        return false;
    }
    // The puppet arrives from the boss's light/dark, not from a visible Ditto.
    if let Some(i) = item {
        VisibilityModule::set_whole(i, false);
    }
    if let Some(b) = child {
        // Ditto children never tick SUMMON_LIFE natively, so count it down here.
        // A puppet of the boss's own type then warns and blows up by itself.
        let left = PUPPET_LIFE.saturating_sub(x.ticks - x.born);
        WorkModule::set_int(b, left as i32, *FIGHTER_INSTANCE_WORK_ID_INT_SUMMON_LIFE);
        if left == 0 && x.ticks - x.born == PUPPET_LIFE {
            let st = StatusModule::status_kind(b);
            crate::boss_log!("[PB][RosterSummon] suicide_bomb entry={n} st={st}");
            // A puppet of the boss's own type may already be on its way off.
            if st != *FIGHTER_STATUS_KIND_SUICIDE_BOMB {
                StatusModule::change_status_request_from_script(b, *FIGHTER_STATUS_KIND_SUICIDE_BOMB, false);
            }
        } else {
            WorkModule::set_int(b, left.min(READY_FRAMES) as i32, *FIGHTER_INSTANCE_WORK_ID_INT_SUICIDE_BOMB_READY_FRAME);
            if left == READY_FRAMES {
                // A Ditto-loaded fighter cannot play the countdown sound itself (the game's
                // call gets no handle), so the boss plays it until the fighter is released.
                SoundModule::play_se(body, smash::phx::Hash40::new_raw(countdown_se(x.light)), true, false, false, false, app::enSEType(0));
            }
            if left == READY_FRAMES && !x.native {
                // A plain Ditto copy gets the warning glow made for it
                // (the call the native countdown makes, 13.0.5 trace).
                let zero = smash::phx::Vector3f { x: 0., y: 0., z: 0. };
                let h = EffectModule::req_follow(
                    b,
                    smash::phx::Hash40::new("sys_explosion_sign"),
                    smash::phx::Hash40::new("virtualcenter"),
                    &zero, &zero, 1.0, false, 0, 0, 0, 0, 0, false, false,
                );
                WorkModule::set_int(b, h as i32, *FIGHTER_INSTANCE_WORK_ID_INT_SUICIDE_BOMB_READY_EFFECT_HANDLE);
            }
        }
    }
    LEASES.lock()[n] = Some(x);
    if x.ai != 0 {
        HUMAN_ROUTES.fetch_or(1 << n, Ordering::Release);
    }
    true
}
/// Fighter-entry load requests carry the puppet type at +0x24: a Ditto copy is
/// 1, Galeem's and Dharkon's own puppets 2 and 5. The type gives a puppet its
/// light or dark look, so a boss's Ditto is loaded as the boss's own puppet.
unsafe extern "C" fn load_type(ctx: &mut InlineCtx) {
    let req = ctx.registers[1].x() as *mut u8;
    // Return address of Ditto's own load call, relative to load_metamon_fighter (13.0.5).
    let from = (ctx.registers[30].x() as usize).wrapping_sub(METAMON_LOAD.get().copied().unwrap_or(0));
    if req.is_null() || *req.add(0x24) != 1 || from != 0x313ea4usize.wrapping_neg() {
        return;
    }
    if let Some(x) = LEASES.lock().iter_mut().flatten().find(|x| x.child == INVALID) {
        *req.add(0x24) = if x.light { 2 } else { 5 };
        x.native = true;
        REPLACING.store(true, Ordering::Release);
    } else if STAND_INS.lock().iter().any(|&(id, _)| id != INVALID) {
        // Giga Bowser's Bowser looks like himself, not like a purple Ditto copy.
        *req.add(0x24) = 0;
    }
}
unsafe extern "C" fn pick(ctx: &mut InlineCtx) {
    let item = ctx.registers[19].x() as *mut Boma;
    for x in LEASES.lock().iter().flatten() {
        if obj(x.item) == Some(item) {
            ctx.registers[22].set_w(x.kind as u32);
            return;
        }
    }
    if let Some(&(_, kind)) = STAND_INS.lock().iter().find(|&&(id, _)| obj(id) == Some(item)) {
        ctx.registers[22].set_w(kind as u32);
    }
}
#[skyline::hook(offset=*CPU_SITE.get().unwrap())]
unsafe fn route(ai: *mut usize) {
    original!()(ai);
    if ai.is_null() || HUMAN_ROUTES.load(Ordering::Acquire) == 0 {
        return;
    }
    let lease = LEASES
        .lock()
        .iter()
        .flatten()
        .find(|x| x.ai == ai as usize)
        .copied();
    let Some(x) = lease else { return };
    // The AI was read from this child's own entry at bind; its Ditto may be gone since.
    let (Some(host), Some(child)) = (obj(x.host), obj(x.child)) else {
        return;
    };
    if obj(x.body).is_none()
        || app::utility::get_kind(&mut *child) != x.kind
        || !WorkModule::is_flag(child, *FIGHTER_INSTANCE_WORK_ID_FLAG_METAMON)
    {
        return;
    }
    // Override only the native CPU input packet that belongs to this human-owned puppet.
    let packet = *ai.add(1) as *mut u8;
    if packet.is_null() {
        return;
    }
    let sx = ControlModule::get_stick_x(host);
    let sy = ControlModule::get_stick_y(host);
    *(packet.add(0xc) as *mut i32) = ControlModule::get_button(host);
    for (offset, v) in [
        (0x10, sx),
        (0x14, sy),
        (0x40, sx),
        (0x44, sy),
        (0x50, ControlModule::get_sub_stick_x(host)),
        (0x54, ControlModule::get_sub_stick_y(host)),
    ] {
        *(packet.add(offset) as *mut f32) = v;
    }
}
pub unsafe fn install() {
    if *crate::selection::TITLE_VERSION != (13, 0, 5) || !crate::mob_smash::retire_guards_ready() {
        return;
    }
    let base = getRegionAddress(Region::Text) as usize;
    let end = getRegionAddress(Region::Rodata) as usize;
    let mut mode = 0;
    skyline::nn::ro::LookupSymbol(&mut mode, b"_ZN3app9smartbomb14is_kumite_modeEv\0".as_ptr());
    if mode < base || mode + 44 >= end || mode % 4 != 0 {
        return;
    }
    let pc = mode + 24;
    let w = std::slice::from_raw_parts(pc as *const u32, 5);
    if w != [0x9001e2a8, 0x3946c108, 0x121f1908, 0x7100291f, 0x1a9f17e0] {
        return;
    }
    // Resolve the exact ADRP/LDRB pair of the verified 13.0.5 mode getter.
    let imm = ((w[0] >> 29) & 3) | (((w[0] >> 5) & 0x7ffff) << 2);
    let page = (pc & !4095).wrapping_add_signed((((imm << 11) as i32 >> 11) as isize) << 12);
    let mode_byte = page + ((w[1] >> 10) & 0xfff) as usize;
    let mut p = 0;
    skyline::nn::ro::LookupSymbol(
        &mut p,
        b"_ZN3app7metamon20load_metamon_fighterERNS_18ItemModuleAccessorE\0".as_ptr(),
    );
    if p < base
        || p + 0x28c >= end
        || p % 4 != 0
        || std::slice::from_raw_parts((p + 0x274) as *const u32, 2) != [0x8b080b48, 0xb9401916]
    {
        return;
    }
    let c = 0x2da180;
    if base + c + 32 >= end
        || std::slice::from_raw_parts((base + c) as *const u32, 8)
            != [
                0xd10603ff, 0xfd0073ee, 0x6d0f33ed, 0x6d102beb, 0x6d1123e9, 0xa9126ffc, 0xa91367fa,
                0xa9145ff8,
            ]
    {
        return;
    }
    let _ = CPU_SITE.set(c);
    A64InlineHook((p + 0x27c) as _, pick as _);
    // The native dark-puppet loader ends with `bl` to the entry loader (13.0.5).
    let (summon, load) = (0x16530ec, 0x653240);
    if base + summon + 4 < end && *((base + summon) as *const u32) == 0x97c00055 {
        let _ = METAMON_LOAD.set(p);
        A64InlineHook((base + load) as _, load_type as _);
    }
    let (load_item, release, unload) = (base + 0x160ac80, base + SOUND_BANK_RELEASE, base + 0x39602c0);
    let (destroy, replaced) = (base + 0x3aeb50, base + 0x672070);
    if [
        (load_item, 0xa90167fa_f81a0ffb_u64),
        (release, 0xa9014ff4_f81d0ff5),
        (unload, 0xa9014ff4_f81d0ff5),
        (destroy, 0xa9014ff4_a9bd57f6),
        (replaced, 0x3902f67f_12800008),
    ]
        .iter()
        .all(|&(at, code)| *(at as *const u64) == code)
    {
        let _ = NO_STALL.set(NoStall {
            load_item: std::mem::transmute(load_item),
            item_files: (base + 0x52c4498) as _,
            unload: std::mem::transmute(unload),
            destroy: std::mem::transmute(destroy),
            fighters: (base + 0x52b8548) as _,
        });
        A64InlineHook(replaced as _, after_replacing as _);
        skyline::install_hook!(release_bank);
    }
    skyline::install_hook!(route);
    let _ = MODE_BYTE.set(mode_byte);
    println!("[PB][RosterSummon] regular Smash enabled (13.0.5)");
}

#[cfg(test)]
mod tests {
    use super::pick_kind;
    #[test]
    fn chooses_independently_without_repeating_or_copying_an_opponent() {
        let p = [2, 7, 3, 11];
        for roll in 0..4 {
            assert!(matches!(pick_kind(&p, &[7], 2, roll), Some(3 | 11)));
        }
        assert_eq!(pick_kind(&p, &[2, 7, 11], 3, 1), Some(3));
        assert_eq!(pick_kind(&p, &p, -1, 4), None);
    }
}
