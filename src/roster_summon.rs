//! A tagged Ditto supplies a temporary fighter without borrowing another player's stock.
use parking_lot::Mutex;
use skyline::hooks::{getRegionAddress, A64InlineHook, InlineCtx, Region};
use smash::{
    app::{
        self, lua_bind::*, sv_battle_object as bo, BattleObjectModuleAccessor as Boma,
        FighterEntryID,
    },
    lib::lua_const::*,
    phx::Vector4f,
};
use std::sync::{
    atomic::{AtomicU8, Ordering},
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
}
static LEASES: Mutex<[Option<Lease>; 8]> = Mutex::new([None; 8]);
static LAST: Mutex<[i32; 8]> = Mutex::new([-1; 8]);
static CPU_SITE: OnceLock<usize> = OnceLock::new();
static MODE_BYTE: OnceLock<usize> = OnceLock::new();
static HUMAN_ROUTES: AtomicU8 = AtomicU8::new(0);
/// Bosses whose body is hidden while their puppet fights.
static HIDDEN: AtomicU8 = AtomicU8::new(0);
/// Per-boss frame clock and the frame a CPU boss may summon again.
static CLOCK: Mutex<[(u32, u32); 8]> = Mutex::new([(0, 0); 8]);
/// Clock frame a hidden boss began its return teleport (0 = not returning).
static RETURNING: Mutex<[u32; 8]> = Mutex::new([0; 8]);
/// Native TELEPORT plays this vanish first, then the appear motion at the new spot.
const TELEPORT_START_MOTION: u64 = 0xe1a3d86af;
/// Native puppet life (13.0.5 Galeem configure: 480 frames, then SUICIDE_BOMB).
const PUPPET_LIFE: u32 = 480;
/// A CPU boss would otherwise re-summon as soon as it returns and stay hidden.
const CPU_COOLDOWN: u32 = 600;
/// Native puppets show sys_explosion_sign for their last 150 frames.
const READY_FRAMES: u32 = 150;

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
    }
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
            crate::boss_log!("[PB][RosterSummon] release entry={n} child={:x} body={:x}", x.child, x.body);
        }
    }
}
unsafe fn obj(id: u32) -> Option<*mut Boma> {
    if id == INVALID || !bo::is_active(id) {
        return None;
    }
    let p = bo::module_accessor(id);
    (!p.is_null()).then_some(p)
}
unsafe fn tint(b: *mut Boma, light: bool) {
    let base = if light {
        Vector4f {
            x: 1.,
            y: 0.74,
            z: 0.29,
            w: 0.55,
        }
    } else {
        Vector4f {
            x: 0.26,
            y: 0.025,
            z: 0.42,
            w: 0.73,
        }
    };
    let glow = if light {
        Vector4f {
            x: 1.,
            y: 0.96,
            z: 0.71,
            w: 0.7,
        }
    } else {
        Vector4f {
            x: 0.64,
            y: 0.04,
            z: 0.82,
            w: 0.70,
        }
    };
    ColorBlendModule::set_main_color(b, &base, &glow, 0.38, 0.6, 0, true);
}

unsafe fn landing_point(host: *mut Boma, body: *mut Boma) -> Option<smash::phx::Vector3f> {
    use smash::phx::{Vector2f, Vector3f};
    let x = PostureModule::pos_x(body);
    let y = PostureModule::pos_y(body).max(70.);
    let ray = Vector2f { x: 0., y: -300. };
    let mut hit = Vector2f { x: 0., y: 0. };
    for xx in [x, x * 0.5, 0.] {
        if GroundModule::ray_check_hit_pos(host, &Vector2f { x: xx, y }, &ray, &mut hit, true) {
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

pub unsafe fn start(host: *mut Boma, body: *mut Boma, light: bool) {
    let n = crate::boss_helpers::entry_id(host);
    if n >= 8 || LEASES.lock()[n].is_some() {
        return;
    }
    let manager = crate::boss_helpers::fighter_manager();
    if manager.is_null() || FighterManager::entry_count(manager) >= 8 {
        return;
    }
    let (now, ready) = CLOCK.lock()[n];
    if now < ready && crate::boss_helpers::is_operation_cpu_entry(manager, n) {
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
    });
    ItemModule::throw_item(host, 0., 0., 0., slot, true, 0.);

    PostureModule::set_pos(item, &pos);

    StatusModule::change_status_request_from_script(item, *ITEM_METAMON_STATUS_KIND_WAIT, false);
    StatusModule::change_status_request_from_script(body, cast_status(light), false);
    crate::boss_log!("[PB][RosterSummon] start entry={n} light={light} kind={kind}");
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
    let light = app::utility::get_kind(&mut *body) == *ITEM_KIND_KIILA;
    let teleport = if light { *ITEM_KIILA_STATUS_KIND_TELEPORT } else { *ITEM_DARZ_STATUS_KIND_TELEPORT };
    let since = RETURNING.lock()[n];
    if since != 0 {
        // Stay hidden through the vanish half; the boss should only be seen arriving.
        let st = StatusModule::status_kind(body);
        let vanishing = st == teleport && MotionModule::motion_kind(body) == TELEPORT_START_MOTION;
        let pending = now - since < 3 && st != teleport;
        if dead || now - since > 120 || !(vanishing || pending) {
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
    let Some(item) = obj(x.item) else {
        release(n);
        return false;
    };
    if dead
        || body.is_null()
        || x.body != (*body).battle_object_id
        || x.host != (*host).battle_object_id
        || app::utility::get_kind(&mut *item) != *ITEM_KIND_METAMON
        || StatusModule::status_kind(item) == *ITEM_STATUS_KIND_LOST
    {
        release(n);
        return false;
    }
    x.ticks += 1;
    let id = TeamModule::team_owner_id(item) as u32;
    let child = obj(id).filter(|&b| {
        id != x.host
            && app::utility::get_category(&mut *b) == *BATTLE_OBJECT_CATEGORY_FIGHTER
            && WorkModule::is_flag(b, *FIGHTER_INSTANCE_WORK_ID_FLAG_METAMON)
            && app::utility::get_kind(&mut *b) == x.kind
    });
    if let Some(b) = child {
        if x.child == INVALID {
            let cm = crate::boss_helpers::fighter_manager();
            let cn = crate::boss_helpers::entry_id(b);
            if cm.is_null() || cn >= 8 {
                release(n);
                return false;
            }
            let e = FighterManager::get_fighter_entry(cm, FighterEntryID(cn as i32)) as *const u8;
            if e.is_null() {
                release(n);
                return false;
            }
            if !crate::boss_helpers::is_operation_cpu_entry(cm, n) {
                // Native Ditto AI belongs to the temporary child, not the owner or an opponent.
                let ctl = *(e.add(0x4178) as *const *const u8);
                if !ctl.is_null() {
                    x.ai = *(ctl.add(0x58) as *const usize);
                }
                if x.ai == 0 {
                    release(n);
                    return false;
                }
            }
            x.child = id;
            x.born = x.ticks;
            tint(b, x.light);
            crate::mob_smash::configure_roster_puppet(body, cn as i32);
            WorkModule::set_int(b, PUPPET_LIFE as i32, *FIGHTER_INSTANCE_WORK_ID_INT_SUMMON_LIFE);
            crate::boss_log!(
                "[PB][RosterSummon] bind entry={n} child={id:x} kind={} human={}",
                x.kind,
                x.ai != 0
            );
        } else if x.child != id {
            release(n);
            return false;
        }
    } else if x.child != INVALID || x.ticks > 300 {
        release(n);
        return false;
    }
    // The puppet arrives from the boss's light/dark, not from a visible Ditto.
    VisibilityModule::set_whole(item, false);
    if let Some(b) = child {
        // Ditto children never tick SUMMON_LIFE natively, so count it down here.
        let left = PUPPET_LIFE.saturating_sub(x.ticks - x.born);
        WorkModule::set_int(b, left as i32, *FIGHTER_INSTANCE_WORK_ID_INT_SUMMON_LIFE);
        if left == 0 && x.ticks - x.born == PUPPET_LIFE {
            crate::boss_log!("[PB][RosterSummon] suicide_bomb entry={n} st={}", StatusModule::status_kind(b));
            StatusModule::change_status_request_from_script(b, *FIGHTER_STATUS_KIND_SUICIDE_BOMB, false);
        } else {
            WorkModule::set_int(b, left.min(READY_FRAMES) as i32, *FIGHTER_INSTANCE_WORK_ID_INT_SUICIDE_BOMB_READY_FRAME);
            if left == READY_FRAMES {
                // Same call the native countdown makes (13.0.5 trace): warning glow on the puppet.
                let zero = smash::phx::Vector3f { x: 0., y: 0., z: 0. };
                let h = EffectModule::req_follow(
                    b,
                    smash::phx::Hash40::new("sys_explosion_sign"),
                    smash::phx::Hash40::new_raw(0xde223373b),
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
unsafe extern "C" fn pick(ctx: &mut InlineCtx) {
    let item = ctx.registers[19].x() as *mut Boma;
    for x in LEASES.lock().iter().flatten() {
        if obj(x.item) == Some(item) {
            ctx.registers[22].set_w(x.kind as u32);
            return;
        }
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
    let (Some(host), Some(child), Some(item)) = (obj(x.host), obj(x.child), obj(x.item)) else {
        return;
    };
    if obj(x.body).is_none()
        || app::utility::get_kind(&mut *item) != *ITEM_KIND_METAMON
        || StatusModule::status_kind(item) == *ITEM_STATUS_KIND_LOST
        || app::utility::get_kind(&mut *child) != x.kind
        || TeamModule::team_owner_id(item) as u32 != x.child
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
