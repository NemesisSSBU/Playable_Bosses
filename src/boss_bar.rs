//! Classic Mode's boss HP bar across the top of a regular battle (BOSS_HP_BAR).
//! How to raise the game's own bar outside a boss battle, and the 13.0.4
//! offsets, come from PropaSmike/ssbu_dionysus (GPL-3.0, src/boss_gauge.rs);
//! the 13.0.5 ones are shifted with that project's relocation table.
use crate::{config::CONFIG, MAX_FIGHTERS};
use skyline::hooks::{getRegionAddress, A64InlineHook, InlineCtx, Region};
use smash::app::{lua_bind::{DamageModule, FighterManager, StatusModule, TeamModule, WorkModule}, BattleObjectModuleAccessor as Boma, FighterUtil};
use smash::lib::lua_const::*;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering::*};
use std::sync::Mutex;

/// Data and late-text addresses, which moved between versions.
struct Addrs {
    manager: usize,
    hud_owner: usize,
    entry_vtable: usize,
    /// The game's fighter-boss entry (Classic's Giga Bowser).
    fighter_vtable: usize,
    block_vtable: usize,
    alloc: usize,
    free: usize,
    anim_frame: usize,
    find_pane: usize,
    set_text: usize,
    layout_show: usize,
}
const V13_0_4: Addrs = Addrs {
    manager: 0x52b7ef8,
    hud_owner: 0x52c2420,
    entry_vtable: 0x4f73ad0,
    fighter_vtable: 0x4f73a40,
    block_vtable: 0x4f739d0,
    alloc: 0x392dce0,
    free: 0x392e590,
    anim_frame: 0x377aa60,
    find_pane: 0x3776360,
    set_text: 0x37a22f0,
    layout_show: 0x3775810,
};
const V13_0_5: Addrs = Addrs {
    manager: 0x52b8ef8,
    hud_owner: 0x52c3420,
    entry_vtable: 0x4f74ad0,
    fighter_vtable: 0x4f74a40,
    block_vtable: 0x4f749d0,
    alloc: 0x392e290,
    free: 0x392eb40,
    anim_frame: 0x377b010,
    find_pane: 0x3776910,
    set_text: 0x37a28a0,
    layout_show: 0x3775dc0,
};
// The same on both versions.
const GROW_ENTRIES: usize = 0x4e9b60;
const HUD_SETUP: usize = 0x13b3b80;
const HUD_UPDATE: usize = 0x13b8600;
// `cbz w8` that skips making the boss manager outside a boss battle.
const MANAGER_GATE: usize = 0x134b15c;
// The bar's setup reads the battle's boss kind into w9 here; it picks the icon.
const ICON_KIND: usize = 0x138fcc4;
// Just after it reads the battle's variation into w8: Master Hand or Crazy Hand with 1,
// and Galeem or Dharkon with 3, get the icon of the pair.
const ICON_VARIATION: usize = 0x138fcdc;
// Return address of the battle HUD's own layout show call.
const HUD_SHOW_RETURN: usize = 0x139e27c;
// The game calls this when Dracula's second form arrives (see `second_form`). 13.0.5's address,
// checked on its own: where the code differs only this hook stays out.
const SECOND_FORM: usize = 0x1652a90;
const SECOND_FORM_SIGNATURE: [(usize, u32); 3] =
    [(SECOND_FORM, 0xd10143ff), (SECOND_FORM + 0x8c, 0x32000be1), (SECOND_FORM + 0x90, 0x9413f204)];
const SIGNATURE: [(usize, u32); 8] = [
    (GROW_ENTRIES, 0xd10183ff),
    (HUD_SETUP, 0xd10583ff),
    (HUD_UPDATE, 0xd10283ff),
    (MANAGER_GATE, 0x34006368),
    (ICON_KIND - 4, 0xb9412909),
    (ICON_KIND, 0x51058129),
    (ICON_VARIATION - 4, 0xb9412d08),
    (ICON_VARIATION, 0xb8a97949),
];
const NOP: u32 = 0xd503201f;

// Boss manager: data at +8, its entry list (shared_ptr pairs) at +0x110/+0x118/+0x120.
// An entry lives at +0x18 in its shared_ptr block and holds the item, its id and kind.
const BLOCK_SIZE: usize = 0x38;
const ENTRY_IN_BLOCK: usize = 0x18;
const BOMA_IN_ITEM: usize = 0x98;
// Battle HUD: owner -> scene (+8) -> HUD (+0xc28); boss bar on at +0x540, its data at +0x580.
const CONFIG_BOSS_BATTLE: usize = 0x2c;
const STATE_READY: u32 = 2;
const ROWS: usize = 2;

static BASE: AtomicUsize = AtomicUsize::new(0);
static V5: AtomicBool = AtomicBool::new(false);
static ARMED: AtomicBool = AtomicBool::new(false);
// This battle's HUD got its bar from us, not from a boss battle of the game's own.
static ACTIVE: AtomicBool = AtomicBool::new(false);
// Item kind of the first row, for the bar's icon.
static ICON: AtomicI32 = AtomicI32::new(-1);
// The game's variation for the two rows when they are a pair on one team (see `pair_variation`).
static PAIR: AtomicU32 = AtomicU32::new(0);
const HANDS_TOGETHER: u32 = 1;
const LIGHT_AND_DARK: u32 = 3;
// The battle HUD's layout, which holds every player's damage card (p1..p8).
static HUD_LAYOUT: AtomicUsize = AtomicUsize::new(0);
// Players in this battle, read at the first boss frame (before any summon adds one); -1 until then.
static PLAYERS: AtomicI32 = AtomicI32::new(-1);
// From this many players on, the battle keeps the normal HUD: no bar, every damage card.
const MAX_PLAYERS: i32 = 4;

struct Row {
    entry: usize,
    object: u32,
    kind: i32,
    team: u64,
    /// Our entry in the boss manager's list.
    e: usize,
    name: &'static str,
}
struct Bar {
    /// Top bar first.
    rows: Vec<Row>,
    /// Every boss of this battle, in order of arrival: (entry, kind, team).
    all: Vec<(usize, i32, u64)>,
    shown: usize,
    /// A boss came back for another stock: the game must set the bar up again.
    restart: bool,
    /// The bosses' fighter entries when `cards` was built.
    bosses: Vec<usize>,
    /// Every damage card: (pane, the game's own x, boss card, x to draw it at).
    cards: Vec<(usize, f32, bool, f32)>,
}
static BAR: Mutex<Bar> = Mutex::new(Bar { rows: Vec::new(), all: Vec::new(), shown: 0, restart: false, bosses: Vec::new(), cards: Vec::new() });
// The boss item each host's HP cap was read from this frame (fighter thread only).
static mut SEEN: [Option<(u32, usize, i32)>; MAX_FIGHTERS] = [None; MAX_FIGHTERS];
// The boss item each entry lost to damage (0: none). The host's damage is wiped when it
// loses the stock, but that item's bar and HP number stay empty until another item takes over.
static mut EMPTIED: [u32; MAX_FIGHTERS] = [0; MAX_FIGHTERS];
// A fighter boss (Giga Bowser) gets the game's fighter-boss entry, which holds its fighter entry
// at +8. Its slots 8 and 9 (max and current HP) read Stamina, so ours give the boss HP instead,
// and the slots that set the fighter up for a boss battle (5, 12 to 15) do nothing.
static mut FIGHTER_VTABLE: [usize; 16] = [0; 16];
const FIGHTER_SETUP_SLOTS: [usize; 5] = [5, 12, 13, 14, 15];
static FIGHTER_MAX_HP: [AtomicU32; MAX_FIGHTERS] = [const { AtomicU32::new(0) }; MAX_FIGHTERS];
static FIGHTER_HP: [AtomicU32; MAX_FIGHTERS] = [const { AtomicU32::new(0) }; MAX_FIGHTERS];

unsafe fn rd<T: Copy>(a: usize) -> T {
    (a as *const T).read_volatile()
}
unsafe fn wr<T: Copy>(a: usize, v: T) {
    (a as *mut T).write_volatile(v)
}
fn addrs() -> &'static Addrs {
    if V5.load(Relaxed) { &V13_0_5 } else { &V13_0_4 }
}
fn at(off: usize) -> usize {
    BASE.load(Relaxed) + off
}

pub(crate) fn seen(entry: usize, object: u32, item: *mut Boma, kind: i32) {
    if entry < MAX_FIGHTERS {
        unsafe { SEEN[entry] = Some((object, item as usize, kind)) };
    }
}

/// A new round may reuse an object id.
pub(crate) unsafe fn reset(entry: usize) {
    if entry < MAX_FIGHTERS {
        EMPTIED[entry] = 0;
    }
}

fn lasting_damage(emptied: &mut u32, object: u32, damage: f32, cap: f32) -> f32 {
    if damage >= cap {
        *emptied = object;
    }
    if *emptied == object { cap } else { damage }
}

pub(crate) fn armed() -> bool {
    ARMED.load(Relaxed)
}

/// Fighter thread, each frame of a boss host, after its HP cap was looked up. Returns the
/// damage its boss has taken, which outlasts the host's when that is wiped (see `EMPTIED`).
pub(crate) unsafe fn observe(host: *mut Boma, entry: usize, cap: Option<f32>) -> f32 {
    let damage = DamageModule::damage(host, 0);
    let Some((object, item, kind)) = (*&raw mut SEEN).get_mut(entry).and_then(Option::take) else { return damage };
    let Some(cap) = cap.filter(|c| c.is_finite() && *c > 0.0) else { return damage };
    let damage = lasting_damage(&mut *(&raw mut EMPTIED[entry]), object, damage, cap);
    if !bar_wanted(host) {
        return damage;
    }
    let item = item as *mut Boma;
    let now = WorkModule::get_float(item, *ITEM_INSTANCE_WORK_FLOAT_HP);
    let max = max_hp(now, cap, damage);
    WorkModule::set_float(item, max, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    add(entry, object, item as usize - BOMA_IN_ITEM, kind, TeamModule::team_no(host));
    damage
}

/// This battle shows the bar: not Stamina, and fewer than `MAX_PLAYERS` players.
unsafe fn bar_wanted(host: *mut Boma) -> bool {
    if !ACTIVE.load(Relaxed) || FighterUtil::is_hp_mode(host) {
        return false;
    }
    if PLAYERS.load(Relaxed) < 0 {
        let manager = crate::boss_helpers::fighter_manager();
        if manager.is_null() {
            return false;
        }
        let n = FighterManager::entry_count(manager) as i32;
        crate::boss_log!("[PB][BossBar] {n} player(s); bar {}", if n < MAX_PLAYERS { "on" } else { "off" });
        PLAYERS.store(n, Relaxed);
    }
    PLAYERS.load(Relaxed) < MAX_PLAYERS
}

/// Fighter thread, each frame of a fighter boss (Giga Bowser), with its boss HP and damage.
pub(crate) unsafe fn observe_fighter(host: *mut Boma, entry: usize, cap: f32, damage: f32) {
    if entry >= MAX_FIGHTERS || (*&raw const FIGHTER_VTABLE)[0] == 0 || !(cap.is_finite() && cap > 0.0) || !bar_wanted(host) {
        return;
    }
    FIGHTER_MAX_HP[entry].store(cap.to_bits(), Relaxed);
    FIGHTER_HP[entry].store((cap - damage).clamp(0.0, cap).to_bits(), Relaxed);
    add(entry, (*host).battle_object_id, 0, *ITEM_KIND_KOOPAG, TeamModule::team_no(host));
}

unsafe extern "C" fn fighter_max_hp(e: usize) -> f32 {
    fighter_value(e, &FIGHTER_MAX_HP)
}
unsafe extern "C" fn fighter_hp(e: usize) -> f32 {
    fighter_value(e, &FIGHTER_HP)
}
unsafe fn fighter_value(e: usize, values: &[AtomicU32; MAX_FIGHTERS]) -> f32 {
    values.get(rd::<i32>(e + 8) as usize).map_or(0.0, |v| f32::from_bits(v.load(Relaxed)))
}
extern "C" fn nothing() {}

/// Our entry's fields: a boss item's, or the fighter-boss entry's for a fighter boss (`item` 0).
/// A row can change from one to the other when a boss takes another's bar.
unsafe fn write_entry(e: usize, entry: usize, item: usize, object: u32, kind: i32) {
    if item != 0 {
        wr(e, at(addrs().entry_vtable));
        wr(e + 8, item);
        wr(e + 0x10, object);
        wr(e + 0x14, kind);
        wr(e + 0x18, 0u8);
    } else {
        wr(e, (&raw const FIGHTER_VTABLE) as usize);
        wr(e + 8, entry as i32);
        wr(e + 0xc, kind);
        wr(e + 0x10, 0u8);
        wr(e + 0x14, 0u32);
        wr(e + 0x18, 0u32);
        wr(e + 0x1c, 0u8);
    }
}

/// Two bosses on one team that the game also pits against you together show its icon of
/// both: Master Hand and Crazy Hand, Galeem and Dharkon. Anything else keeps the first's icon.
fn pair_variation(rows: &[(i32, u64)], hands: [i32; 2], light_dark: [i32; 2]) -> u32 {
    let [(a, team_a), (b, team_b)] = rows else { return 0 };
    let is = |p: [i32; 2]| [*a, *b] == p || [*b, *a] == p;
    match () {
        _ if team_a != team_b => 0,
        _ if is(hands) => HANDS_TOGETHER,
        _ if is(light_dark) => LIGHT_AND_DARK,
        _ => 0,
    }
}

/// The bar shows the item's HP over its max HP. Item HP stays at 999 as the
/// damage sensor, so the max HP carries the boss's real fraction of `cap`.
fn max_hp(item_hp: f32, cap: f32, damage: f32) -> f32 {
    item_hp * cap / (cap - damage).clamp(cap * 1e-4, cap)
}

unsafe fn add(entry: usize, object: u32, item: usize, kind: i32, team: u64) {
    let Ok(mut bar) = BAR.lock() else { return };
    match bar.all.iter_mut().find(|b| b.0 == entry) {
        Some(b) => *b = (entry, kind, team),
        None => bar.all.push((entry, kind, team)),
    }
    let chosen = choose(&bar.all);
    if !chosen.contains(&entry) {
        return;
    }
    if bar.rows.len() >= ROWS && !bar.rows.iter().any(|r| r.entry == entry) {
        // Both bars are taken, one by a boss that comes second to this one: take it over.
        let Some(r) = bar.rows.iter_mut().find(|r| !chosen.contains(&r.entry)) else { return };
        crate::boss_log!("[PB][BossBar] entry {entry} takes entry {}'s bar", r.entry);
        *r = Row { entry, object: 0, kind, team, e: r.e, name: name(kind) };
    }
    list(&mut bar, entry, object, item, kind, team);
    let rows: Vec<(i32, u64)> = bar.rows.iter().map(|r| (r.kind, r.team)).collect();
    let pair = pair_variation(&rows, [*ITEM_KIND_MASTERHAND, *ITEM_KIND_CRAZYHAND], [*ITEM_KIND_KIILA, *ITEM_KIND_DARZ]);
    if PAIR.swap(pair, Relaxed) != pair {
        crate::boss_log!("[PB][BossBar] pair icon variation {pair}");
    }
    arrange(&mut bar, pair);
}

/// The entries of the two bosses that get a bar. Teammates come first, then the pairs the game
/// itself pits against you (Galeem and Dharkon, the two hands), then whoever arrived first.
fn choose(all: &[(usize, i32, u64)]) -> Vec<usize> {
    let pair = |a: i32, b: i32| {
        [[*ITEM_KIND_KIILA, *ITEM_KIND_DARZ], [*ITEM_KIND_MASTERHAND, *ITEM_KIND_CRAZYHAND]]
            .iter()
            .any(|p| [a, b] == *p || [b, a] == *p)
    };
    let pairs = all.iter().enumerate().flat_map(|(i, a)| all[i + 1..].iter().map(move |b| (a, b)));
    match pairs.min_by_key(|(a, b)| (a.2 != b.2, !pair(a.1, b.1))) {
        Some((a, b)) => vec![a.0, b.0],
        None => all.iter().map(|b| b.0).collect(),
    }
}

/// Lower is higher on the screen; equal ranks keep their order of arrival.
fn rank(kind: i32) -> i32 {
    match kind {
        k if k == *ITEM_KIND_KIILA => 0,
        k if k == *ITEM_KIND_MASTERHAND => 1,
        k if k == *ITEM_KIND_CRAZYHAND => 3,
        k if k == *ITEM_KIND_DARZ => 4,
        _ => 2,
    }
}

/// Puts the rows, and the game's own boss list, in the order they are drawn.
unsafe fn arrange(bar: &mut Bar, pair: u32) {
    bar.rows.sort_by_key(|r| rank(r.kind));
    if let Some(top) = bar.rows.first() {
        ICON.store(top.kind, Relaxed);
    }
    let [top, bottom] = &bar.rows[..] else { return };
    // With the hands' pair icon, and only that one, the game draws its list bottom to top.
    let want = if pair == HANDS_TOGETHER { [bottom.e, top.e] } else { [top.e, bottom.e] };
    let manager: usize = rd(at(addrs().manager));
    let data: usize = if manager != 0 { rd(manager + 8) } else { 0 };
    if data == 0 {
        return;
    }
    let (begin, end): (usize, usize) = (rd(data + 0x110), rd(data + 0x118));
    // Both listed, the wrong way round: swap the two.
    if end != begin + 0x20 || [rd::<usize>(begin + 0x10), rd::<usize>(begin)] != want {
        return;
    }
    let (x, y): ([usize; 2], [usize; 2]) = (rd(begin), rd(begin + 0x10));
    wr(begin, y);
    wr(begin + 0x10, x);
    // The game may have read the list already: make it read it again before it shows the bar.
    crate::boss_log!("[PB][BossBar] bars put in order: {} over {}", top.name.trim_end_matches('\0'), bottom.name.trim_end_matches('\0'));
    bar.restart = true;
}

unsafe fn list(bar: &mut Bar, entry: usize, object: u32, item: usize, kind: i32, team: u64) {
    let manager: usize = rd(at(addrs().manager));
    let data: usize = if manager != 0 { rd(manager + 8) } else { 0 };
    if data == 0 {
        return;
    }
    let (begin, end): (usize, usize) = (rd(data + 0x110), rd(data + 0x118));
    let listed = |e: usize| (begin..end).step_by(0x10).any(|p| rd::<usize>(p) == e);
    let row = bar.rows.iter().position(|r| r.entry == entry);
    let live = smash::app::sv_information::is_ready_go();
    let alive = item == 0 || {
        let status = StatusModule::status_kind((item + BOMA_IN_ITEM) as *mut Boma);
        status != *ITEM_STATUS_KIND_DEAD && status != *ITEM_STATUS_KIND_STANDBY
    };
    // A death empties the slots of every boss of that kind: one still fighting goes back in its own.
    let hole = row
        .filter(|_| alive)
        .and_then(|i| std::iter::once(begin + i * 0x10).chain((begin..end).step_by(0x10)).find(|&p| p < end && rd::<usize>(p) == 0));
    match row {
        Some(i) if listed(bar.rows[i].e) => {
            let r = &mut bar.rows[i];
            if r.object != object {
                // A new boss item (next stock): point our entry at it.
                crate::boss_log!("[PB][BossBar] row {i} -> item {object:#x} kind={kind}");
                write_entry(r.e, entry, item, object, kind);
                r.object = object;
                r.kind = kind;
                bar.restart |= bar.shown > 0;
            }
        }
        // The game drops an entry before GO, and when its boss item goes at a KO. Before GO
        // it is listed again, even when the bar is already up.
        Some(i) if hole.is_none() && bar.shown > 0 && bar.rows[i].object == object && live => {}
        _ => {
            let same = live && hole.is_some() && row.is_some_and(|i| bar.rows[i].object == object);
            let Some(e) = push(data, hole, entry, item, object, kind) else { return };
            crate::boss_log!("[PB][BossBar] entry {entry} listed for item {object:#x} kind={kind}");
            // The game frees the entries it drops, so the new one can take another row's old address:
            // that row is no longer listed either.
            for r in bar.rows.iter_mut().filter(|r| r.entry != entry && r.e == e) {
                r.e = 0;
            }
            let new = Row { entry, object, kind, team, e, name: name(kind) };
            match row {
                Some(i) => bar.rows[i] = new,
                None => bar.rows.push(new),
            }
            // A boss that arrives after the bar is up (Dharkon's entrance) needs it set up again.
            bar.restart |= bar.shown > 0 && !same;
        }
    }
}

fn name(kind: i32) -> &'static str {
    [
        (*ITEM_KIND_MASTERHAND, "MASTER HAND\0"),
        (*ITEM_KIND_CRAZYHAND, "CRAZY HAND\0"),
        (*ITEM_KIND_GALLEOM, "GALLEOM\0"),
        (*ITEM_KIND_MARX, "MARX\0"),
        (*ITEM_KIND_GANONBOSS, "GANON\0"),
        (*ITEM_KIND_DRACULA, "DRACULA\0"),
        (*ITEM_KIND_DRACULA2, "DRACULA\0"),
        (*ITEM_KIND_LIOLEUSBOSS, "RATHALOS\0"),
        (*ITEM_KIND_KIILA, "GALEEM\0"),
        (*ITEM_KIND_DARZ, "DHARKON\0"),
        (*ITEM_KIND_KOOPAG, "GIGA BOWSER\0"),
    ]
    .iter()
    .find(|(k, _)| *k == kind)
    .map_or("\0", |(_, n)| n)
}

unsafe fn push(data: usize, hole: Option<usize>, entry: usize, item: usize, object: u32, kind: i32) -> Option<usize> {
    let a = addrs();
    let alloc: unsafe extern "C" fn(usize, usize) -> usize = std::mem::transmute(at(a.alloc));
    let block = alloc(0x10, BLOCK_SIZE);
    if block == 0 {
        return None;
    }
    let e = block + ENTRY_IN_BLOCK;
    wr(block, at(a.block_vtable));
    wr(block + 8, 0usize);
    wr(block + 0x10, 0usize);
    write_entry(e, entry, item, object, kind);
    let end: usize = rd(data + 0x118);
    if let Some(slot) = hole {
        wr(slot + 8, block);
        wr(slot, e);
    } else if end != rd::<usize>(data + 0x120) {
        wr(end, e);
        wr(end + 8, block);
        wr(data + 0x118, end + 0x10);
    } else {
        let grow: unsafe extern "C" fn(usize, *const [usize; 2]) = std::mem::transmute(at(GROW_ENTRIES));
        grow(data + 0x110, &[e, block]);
        // The copy took a reference; the list is the only owner.
        wr(block + 8, 0usize);
    }
    Some(e)
}

unsafe fn hud_data() -> Option<usize> {
    let owner: usize = rd(at(addrs().hud_owner));
    let scene: usize = if owner != 0 { rd(owner + 8) } else { 0 };
    let scene: usize = if scene != 0 { rd(scene) } else { 0 };
    let hud: usize = if scene != 0 { rd(scene + 0xc28) } else { 0 };
    let hud: usize = if hud != 0 { rd(hud) } else { 0 };
    if hud == 0 || rd::<u8>(hud + 0x540) == 0 {
        return None;
    }
    let data: usize = rd(hud + 0x580);
    (data != 0 && rd::<usize>(data + 0x10) != 0).then_some(data)
}

// Battle HUD built: give it the boss bar, which stays hidden until a boss row is shown.
unsafe extern "C" fn hud_setup(ctx: &mut InlineCtx) {
    let config = ctx.registers[1].x() as usize;
    let ours = config != 0 && rd::<u32>(config + CONFIG_BOSS_BATTLE) == 0;
    if ours {
        wr(config + CONFIG_BOSS_BATTLE, 1u32);
    }
    ACTIVE.store(ours, Relaxed);
    if let Ok(mut bar) = BAR.lock() {
        *bar = Bar { rows: Vec::new(), all: Vec::new(), shown: 0, restart: false, bosses: Vec::new(), cards: Vec::new() };
    }
    ICON.store(-1, Relaxed);
    PAIR.store(0, Relaxed);
    HUD_LAYOUT.store(0, Relaxed);
    PLAYERS.store(-1, Relaxed);
    crate::boss_log!("[PB][BossBar] battle HUD setup, manager={:#x}", rd::<usize>(at(addrs().manager)));
}

// Every HUD frame (UI thread): show the bar once its layout is ready.
unsafe extern "C" fn hud_update(_: &mut InlineCtx) {
    let Ok(mut bar) = BAR.try_lock() else { return };
    hide_cards(&mut bar);
    if bar.rows.len() == bar.shown && !bar.restart {
        return;
    }
    let Some(data) = hud_data() else { return };
    let index: u32 = rd(data + 0xec);
    let state = if index < 0x13 { rd::<u32>(data + 0xa0 + index as usize * 4) } else { u32::MAX };
    static LAST: AtomicUsize = AtomicUsize::new(usize::MAX);
    if LAST.swap(((index as usize) << 32) | state as usize, Relaxed) != ((index as usize) << 32) | state as usize {
        crate::boss_log!("[PB][BossBar] hud state index={index} state={state:#x} start={}", rd::<u8>(data + 0x14c));
    }
    // At READY too: the game may already have re-read the list (state 1) before our new row
    // went in, and showing again without the start flag leaves the bar hidden.
    if bar.restart && state >= STATE_READY {
        // Back to the state that reads every row from the list, then show it again.
        wr(data + 0xa0 + index as usize * 4, 1u32);
        bar.restart = false;
        bar.shown = 0;
        return;
    }
    if state != STATE_READY {
        return;
    }
    let a = addrs();
    let parts: usize = rd(rd::<usize>(data + 0x10) + 0x80);
    if bar.rows.len() > 1 {
        let frame: unsafe extern "C" fn(usize, f32) -> u64 = std::mem::transmute(at(a.anim_frame));
        frame(parts + 0x48, 1.0);
    }
    // Each row's name text box; the game only fills them in its own boss battles.
    let set_text: unsafe extern "C" fn(usize, *const u8) -> u64 = std::mem::transmute(at(a.set_text));
    let manager: usize = rd(at(a.manager));
    let list: usize = if manager != 0 { rd(manager + 8) } else { 0 };
    if list == 0 {
        return;
    }
    let first: usize = rd(list + 0x110);
    // With the hands' pair icon the game draws the rows bottom to top.
    let flip = PAIR.load(Relaxed) == HANDS_TOGETHER && bar.rows.len() == 2;
    for (slot, off) in [0xd0usize, 0xe0].into_iter().enumerate() {
        let e: usize = rd(first + if flip { 1 - slot } else { slot } * 0x10);
        let Some(row) = bar.rows.iter().find(|r| r.e == e) else { continue };
        let found: usize = rd(parts + off);
        let text: usize = if found != 0 { rd(found + 0x10) } else { 0 };
        if text != 0 {
            set_text(text, row.name.as_ptr());
        }
    }
    if bar.shown == 0 {
        wr(data + 0x14c, 1u8);
    }
    bar.shown = bar.rows.len();
    crate::boss_log!("[PB][BossBar] showing {} row(s)", bar.shown);
}

unsafe fn find_pane(layout: usize, name: &[u8]) -> usize {
    let a = addrs();
    #[repr(C)]
    struct Found([usize; 4]);
    let find: unsafe extern "C" fn(usize, *const u8) -> Found = std::mem::transmute(at(a.find_pane));
    let free: unsafe extern "C" fn(usize) = std::mem::transmute(at(a.free));
    let found = find(layout + 8, name.as_ptr()).0[1];
    if found == 0 {
        return 0;
    }
    let pane: usize = rd(found);
    free(found);
    pane
}

// A boss has no damage card in the game's own boss battles: hide the bosses' cards
// and spread the others around the middle, as the game would with fewer players.
unsafe fn hide_cards(bar: &mut Bar) {
    let layout = HUD_LAYOUT.load(Relaxed);
    let holder = crate::boss_helpers::fighter_manager() as usize;
    let manager: usize = if holder != 0 { rd(holder) } else { 0 };
    if layout != 0 && manager != 0 && !bar.bosses.iter().copied().eq(bar.rows.iter().map(|r| r.entry)) {
        let bosses: Vec<usize> = bar.rows.iter().map(|r| r.entry).collect();
        let old = std::mem::take(&mut bar.cards);
        for entry in 0..8 {
            // Fighter entry: whether it has a card at +0x41e8. Its card is its place among the
            // fighters present, as the game numbers them: an empty slot before it takes none.
            let info: usize = rd(manager + 0x20 + entry * 8);
            if info == 0 || rd::<u8>(info + 0x41e8) == 0 {
                continue;
            }
            let card = FighterManager::get_entry_no(holder as *mut _, smash::app::FighterEntryID(entry as i32));
            let pane = find_pane(layout, format!("p{}\0", card + 1).as_bytes());
            if pane != 0 {
                let before = old.iter().find(|c| c.0 == pane);
                let boss = bosses.contains(&entry);
                if before.is_some_and(|c| c.2) && !boss {
                    // This boss lost its bar to another one: its card comes back.
                    wr(pane + 0x58, rd::<u8>(pane + 0x58) | 1);
                }
                bar.cards.push((pane, before.map_or(rd::<f32>(pane + 0x30), |c| c.1), boss, 0.0));
            }
        }
        let xs: Vec<f32> = bar.cards.iter().map(|c| c.1).collect();
        let keep: Vec<bool> = bar.cards.iter().map(|c| !c.2).collect();
        for (card, x) in bar.cards.iter_mut().zip(centred(&xs, &keep)) {
            card.3 = x;
        }
        // Look again next frame until every boss's card is there.
        if bar.cards.iter().filter(|c| c.2).count() == bosses.len() {
            crate::boss_log!("[PB][BossBar] cards (x, boss, new x): {:?}", bar.cards.iter().map(|c| (c.1, c.2, c.3)).collect::<Vec<_>>());
            bar.bosses = bosses;
        }
    }
    for (i, &(pane, x0, boss, x)) in bar.cards.iter().enumerate() {
        let flags: u8 = rd(pane + 0x58);
        if boss {
            wr(pane + 0x58, flags & !1);
        } else if x != x0 {
            // The game's animations reset every card's translate each frame, so the card
            // gets its own local matrix instead (pane +0xa0, flag bit 5): our x, its y and scale.
            let m = &mut (*&raw mut CARD_MTX)[i];
            *m = [rd(pane + 0x48), 0.0, 0.0, x, 0.0, rd(pane + 0x4c), 0.0, rd(pane + 0x34), 0.0, 0.0, 1.0, rd(pane + 0x38)];
            wr(pane + 0xa0, m.as_ptr() as usize);
            wr(pane + 0x58, flags | 1 << 5 | 1 << 4); // user matrix, global matrix dirty
        } else if flags & 1 << 5 != 0 {
            wr(pane + 0x58, flags & !(1 << 5) | 1 << 4); // moved before, back in its own place now
        }
    }
}

static mut CARD_MTX: [[f32; 12]; 8] = [[0.0; 12]; 8];

/// The stock battle HUD's own card x for 1 to 3 players (13.0.5 logs; 1 is the middle).
const STOCK_CARDS: [&[f32]; 3] = [&[-20.0], &[-390.0, 350.0], &[-644.0, -20.0, 604.0]];

/// New x for every card: the kept ones where the game puts that many players' cards,
/// the rest unchanged. A layout we don't know (HUD mods): evenly spread
/// over the cards' whole width, centred where the game centred all of them.
fn centred(xs: &[f32], keep: &[bool]) -> Vec<f32> {
    let n = xs.len();
    let m = keep.iter().filter(|&&k| k).count();
    if n < 2 || m == 0 || m == n {
        return xs.to_vec();
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let sorted: Vec<f32> = order.iter().map(|&i| xs[i]).collect();
    let stock = STOCK_CARDS.get(n - 1).filter(|s| s[..] == sorted[..]).map(|_| STOCK_CARDS[m - 1]);
    let (lo, hi) = (sorted[0], sorted[n - 1]);
    let step = (hi - lo) * n as f32 / (n - 1) as f32 / m as f32;
    let mut out = xs.to_vec();
    for (j, &i) in order.iter().filter(|&&i| keep[i]).enumerate() {
        out[i] = stock.map_or((lo + hi) / 2.0 + (j as f32 - (m - 1) as f32 / 2.0) * step, |s| s[j]);
    }
    out
}

// Before the bar's setup picks a layout by the battle's boss kind (none outside boss battles).
unsafe extern "C" fn icon_kind(ctx: &mut InlineCtx) {
    let kind = ICON.load(Relaxed);
    if ACTIVE.load(Relaxed) && kind >= 0 {
        ctx.registers[9].set_x(kind as u64);
    }
}

unsafe extern "C" fn icon_variation(ctx: &mut InlineCtx) {
    let pair = PAIR.load(Relaxed);
    if ACTIVE.load(Relaxed) && ICON.load(Relaxed) >= 0 && pair != 0 {
        ctx.registers[8].set_x(pair as u64);
    }
}

unsafe extern "C" fn layout_show(ctx: &mut InlineCtx) {
    if ctx.registers[30].x() as usize == at(HUD_SHOW_RETURN) {
        HUD_LAYOUT.store(ctx.registers[0].x() as usize, Relaxed);
    }
}

/// Lays the bar out for Dracula's second form alone, as in the game's own fight: his icon, one
/// row. With another boss on the bar that hid the other's, and `hud_update` has both rows up.
#[skyline::hook(offset = SECOND_FORM)]
unsafe fn second_form() {
    if ACTIVE.load(Relaxed) && BAR.lock().is_ok_and(|bar| bar.rows.len() > 1) {
        return;
    }
    original!()()
}

/// Makes the game build its boss manager in every battle, not only in boss battles.
pub(crate) unsafe fn open_manager(text: usize) -> bool {
    match rd::<u32>(text + MANAGER_GATE) {
        NOP => true,
        0x34006368 => skyline::patching::Patch::in_text(MANAGER_GATE).data(NOP).is_ok(),
        _ => false,
    }
}

pub(super) fn install() {
    if !CONFIG.options.boss_hp_bar.unwrap_or(true) {
        return;
    }
    let v5 = match *crate::selection::TITLE_VERSION {
        (13, 0, 4) => false,
        (13, 0, 5) => true,
        _ => return,
    };
    unsafe {
        let text = getRegionAddress(Region::Text) as usize;
        let rodata = getRegionAddress(Region::Rodata) as usize;
        BASE.store(text, Relaxed);
        V5.store(v5, Relaxed);
        let a = addrs();
        let in_text = |p: usize| (text..rodata).contains(&p);
        if !SIGNATURE.iter().all(|&(off, word)| rd::<u32>(text + off) == word)
            || rd::<u32>(text + a.layout_show) != 0xd10143ff
            || !in_text(rd(text + a.entry_vtable))
            || !in_text(rd(text + a.block_vtable))
        {
            println!("[PB][BossBar] native boss bar code differs; bar stays off");
            return;
        }
        if !open_manager(text) {
            println!("[PB][BossBar] could not open the boss manager");
            return;
        }
        // Slots 2, 8 and 9 start by reading the fighter entry at +8 (`ldrsw x8, [x0, #8]`).
        let fighter = |i: usize| rd::<usize>(text + a.fighter_vtable + i * 8);
        if (0..16).all(|i| in_text(fighter(i))) && [2, 8].iter().all(|&i| rd::<u32>(fighter(i)) == 0xb9800808) {
            let vtable = &mut *&raw mut FIGHTER_VTABLE;
            for (i, slot) in vtable.iter_mut().enumerate() {
                *slot = fighter(i);
            }
            for i in FIGHTER_SETUP_SLOTS {
                vtable[i] = nothing as extern "C" fn() as usize;
            }
            vtable[8] = fighter_max_hp as unsafe extern "C" fn(usize) -> f32 as usize;
            vtable[9] = fighter_hp as unsafe extern "C" fn(usize) -> f32 as usize;
        } else {
            println!("[PB][BossBar] native fighter boss entry differs; Giga Bowser keeps his damage card");
        }
        A64InlineHook((text + HUD_SETUP) as _, hud_setup as _);
        A64InlineHook((text + HUD_UPDATE) as _, hud_update as _);
        A64InlineHook((text + ICON_KIND) as _, icon_kind as _);
        A64InlineHook((text + ICON_VARIATION) as _, icon_variation as _);
        A64InlineHook((text + a.layout_show) as _, layout_show as _);
        if SECOND_FORM_SIGNATURE.iter().all(|&(off, word)| rd::<u32>(text + off) == word) {
            skyline::install_hook!(second_form);
        } else {
            println!("[PB][BossBar] Dracula's second form code differs; it hides the other boss's bar");
        }
        ARMED.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pair_on_one_team_gets_its_own_icon() {
        let pair = |rows: &[(i32, u64)]| super::pair_variation(rows, [10, 11], [20, 21]);
        assert_eq!(pair(&[(10, 0), (11, 0)]), super::HANDS_TOGETHER);
        assert_eq!(pair(&[(11, 1), (10, 1)]), super::HANDS_TOGETHER);
        assert_eq!(pair(&[(21, 0), (20, 0)]), super::LIGHT_AND_DARK);
        // Opponents, a lone boss, two of one hand, or a mixed pair keep their own icons.
        assert_eq!(pair(&[(10, 0), (11, 1)]), 0);
        assert_eq!(pair(&[(10, 0)]), 0);
        assert_eq!(pair(&[(10, 0), (10, 0)]), 0);
        assert_eq!(pair(&[(10, 0), (20, 0)]), 0);
    }

    #[test]
    fn teammates_then_natural_pairs_get_the_bars() {
        let (galeem, dharkon) = (*super::ITEM_KIND_KIILA, *super::ITEM_KIND_DARZ);
        let (master, crazy) = (*super::ITEM_KIND_MASTERHAND, *super::ITEM_KIND_CRAZYHAND);
        let (marx, ganon) = (*super::ITEM_KIND_MARX, *super::ITEM_KIND_GANONBOSS);
        // (entry, kind, team) in order of arrival. Marx first, Galeem and Dharkon on a team.
        assert_eq!(super::choose(&[(2, marx, 1), (0, galeem, 0), (1, dharkon, 0)]), [0, 1]);
        assert_eq!(super::choose(&[(2, marx, 1), (0, galeem, 0)]), [2, 0]);
        // Any two teammates, over Galeem and Dharkon as opponents.
        assert_eq!(super::choose(&[(0, galeem, 0), (1, dharkon, 1), (2, marx, 1)]), [1, 2]);
        assert_eq!(super::choose(&[(0, marx, 0), (1, crazy, 1), (2, ganon, 1)]), [1, 2]);
        // All on one team, or nobody: the natural pair, else the first two.
        assert_eq!(super::choose(&[(0, marx, 0), (1, crazy, 0), (2, master, 0)]), [1, 2]);
        assert_eq!(super::choose(&[(0, marx, 0), (1, galeem, 1), (2, dharkon, 2)]), [1, 2]);
        assert_eq!(super::choose(&[(0, marx, 0), (1, ganon, 1), (2, galeem, 2)]), [0, 1]);
        assert_eq!(super::choose(&[(2, marx, 1)]), [2]);
    }

    #[test]
    fn galeem_is_on_top_and_dharkon_at_the_bottom() {
        let order = |mut kinds: Vec<i32>| {
            kinds.sort_by_key(|&k| super::rank(k));
            kinds
        };
        let (galeem, dharkon) = (*super::ITEM_KIND_KIILA, *super::ITEM_KIND_DARZ);
        let (master, crazy) = (*super::ITEM_KIND_MASTERHAND, *super::ITEM_KIND_CRAZYHAND);
        let (marx, ganon) = (*super::ITEM_KIND_MARX, *super::ITEM_KIND_GANONBOSS);
        assert_eq!(order(vec![dharkon, galeem]), [galeem, dharkon]);
        assert_eq!(order(vec![dharkon, marx]), [marx, dharkon]);
        assert_eq!(order(vec![marx, galeem]), [galeem, marx]);
        assert_eq!(order(vec![crazy, master]), [master, crazy]);
        // Everyone else in order of arrival.
        assert_eq!(order(vec![marx, ganon]), [marx, ganon]);
        assert_eq!(order(vec![ganon, marx]), [ganon, marx]);
    }

    #[test]
    fn a_lost_boss_keeps_an_empty_bar() {
        let mut emptied = 0;
        let mut d = |object, damage| super::lasting_damage(&mut emptied, object, damage, 400.0);
        assert_eq!(d(7, 100.0), 100.0);
        assert_eq!(d(7, 410.0), 400.0);
        assert_eq!(d(7, 0.0), 400.0); // the stock is gone, the same item is still on screen
        assert_eq!(d(8, 0.0), 0.0); // the next stock's item
    }

    #[test]
    fn bar_fraction_is_remaining_hp_over_cap() {
        let frac = |cap: f32, damage: f32| 999.0 / super::max_hp(999.0, cap, damage);
        assert!((frac(400.0, 100.0) - 0.75).abs() < 1e-6);
        assert_eq!(frac(400.0, 0.0), 1.0);
        assert_eq!(frac(400.0, -5.0), 1.0);
        assert!(frac(400.0, 400.0) <= 1e-4 && frac(60.0, 80.0) <= 1e-4);
        assert!(super::max_hp(999.0, 60.0, 60.0).is_finite());
    }

    #[test]
    fn remaining_cards_are_centred() {
        // Unknown layouts. Boss + one player: the player goes to the middle.
        assert_eq!(super::centred(&[-300.0, 300.0], &[false, true]), vec![-300.0, 0.0]);
        // Boss + three players over 4 slots of 200: three slots of 800/3 around 0.
        let out = super::centred(&[-300.0, -100.0, 100.0, 300.0], &[false, true, true, true]);
        let w = 800.0 / 3.0;
        for (got, want) in out[1..].iter().zip([-w, 0.0, w]) {
            assert!((got - want).abs() < 1e-3, "{out:?}");
        }
        // The stock layouts: what the game draws for one fewer player.
        assert_eq!(super::centred(&[-390.0, 350.0], &[false, true]), vec![-390.0, -20.0]);
        assert_eq!(super::centred(&[-644.0, -20.0, 604.0], &[true, false, true]), vec![-390.0, -20.0, 350.0]);
        // Nothing hidden, or nobody left: unchanged.
        assert_eq!(super::centred(&[-300.0, 300.0], &[true, true]), vec![-300.0, 300.0]);
        assert_eq!(super::centred(&[0.0], &[false]), vec![0.0]);
    }
}
