//! Classic Mode's boss HP bar across the top of a regular battle (BOSS_HP_BAR).
//! How to raise the game's own bar outside a boss battle, and the 13.0.4
//! offsets, come from PropaSmike/ssbu_dionysus (GPL-3.0, src/boss_gauge.rs);
//! the 13.0.5 ones are shifted with that project's relocation table.
use crate::{config::CONFIG, MAX_FIGHTERS};
use skyline::hooks::{getRegionAddress, A64InlineHook, InlineCtx, Region};
use smash::app::{lua_bind::{DamageModule, FighterManager, WorkModule}, BattleObjectModuleAccessor as Boma, FighterUtil};
use smash::lib::lua_const::*;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering::*};
use std::sync::Mutex;

/// Data and late-text addresses, which moved between versions.
struct Addrs {
    manager: usize,
    hud_owner: usize,
    entry_vtable: usize,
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
// Return address of the battle HUD's own layout show call.
const HUD_SHOW_RETURN: usize = 0x139e27c;
const SIGNATURE: [(usize, u32); 6] = [
    (GROW_ENTRIES, 0xd10183ff),
    (HUD_SETUP, 0xd10583ff),
    (HUD_UPDATE, 0xd10283ff),
    (MANAGER_GATE, 0x34006368),
    (ICON_KIND - 4, 0xb9412909),
    (ICON_KIND, 0x51058129),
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
// The battle HUD's layout, which holds every player's damage card (p1..p8).
static HUD_LAYOUT: AtomicUsize = AtomicUsize::new(0);
// Players in this battle, read at the first boss frame (before any summon adds one); -1 until then.
static PLAYERS: AtomicI32 = AtomicI32::new(-1);
// From this many players on, the battle keeps the normal HUD: no bar, every damage card.
const MAX_PLAYERS: i32 = 4;

struct Row {
    entry: usize,
    object: u32,
    /// Our entry in the boss manager's list.
    e: usize,
    name: &'static str,
}
struct Bar {
    rows: Vec<Row>,
    shown: usize,
    /// A boss came back for another stock: the game must set the bar up again.
    restart: bool,
    /// The bosses' fighter entries when `cards` was built.
    bosses: Vec<usize>,
    /// Every damage card: (pane, the game's own x, boss card, x to draw it at).
    cards: Vec<(usize, f32, bool, f32)>,
}
static BAR: Mutex<Bar> = Mutex::new(Bar { rows: Vec::new(), shown: 0, restart: false, bosses: Vec::new(), cards: Vec::new() });
// The boss item each host's HP cap was read from this frame (fighter thread only).
static mut SEEN: [Option<(u32, usize, i32)>; MAX_FIGHTERS] = [None; MAX_FIGHTERS];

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
    if entry < MAX_FIGHTERS && ARMED.load(Relaxed) {
        unsafe { SEEN[entry] = Some((object, item as usize, kind)) };
    }
}

pub(crate) fn armed() -> bool {
    ARMED.load(Relaxed)
}

/// Fighter thread, each frame of a boss host, after its HP cap was looked up.
pub(crate) unsafe fn observe(host: *mut Boma, entry: usize, cap: Option<f32>) {
    let Some((object, item, kind)) = (*&raw mut SEEN).get_mut(entry).and_then(Option::take) else { return };
    let Some(cap) = cap.filter(|c| c.is_finite() && *c > 0.0) else { return };
    if !ACTIVE.load(Relaxed) || FighterUtil::is_hp_mode(host) {
        return;
    }
    if PLAYERS.load(Relaxed) < 0 {
        let manager = crate::boss_helpers::fighter_manager();
        if manager.is_null() {
            return;
        }
        let n = FighterManager::entry_count(manager) as i32;
        crate::boss_log!("[PB][BossBar] {n} player(s); bar {}", if n < MAX_PLAYERS { "on" } else { "off" });
        PLAYERS.store(n, Relaxed);
    }
    if PLAYERS.load(Relaxed) >= MAX_PLAYERS {
        return;
    }
    let item = item as *mut Boma;
    let now = WorkModule::get_float(item, *ITEM_INSTANCE_WORK_FLOAT_HP);
    let max = max_hp(now, cap, DamageModule::damage(host, 0));
    WorkModule::set_float(item, max, *ITEM_INSTANCE_WORK_FLOAT_HP_MAX);
    add(entry, object, item as usize - BOMA_IN_ITEM, kind);
}

/// The bar shows the item's HP over its max HP. Item HP stays at 999 as the
/// damage sensor, so the max HP carries the boss's real fraction of `cap`.
fn max_hp(item_hp: f32, cap: f32, damage: f32) -> f32 {
    item_hp * cap / (cap - damage).clamp(cap * 1e-4, cap)
}

unsafe fn add(entry: usize, object: u32, item: usize, kind: i32) {
    let Ok(mut bar) = BAR.lock() else { return };
    let manager: usize = rd(at(addrs().manager));
    let data: usize = if manager != 0 { rd(manager + 8) } else { 0 };
    if data == 0 {
        return;
    }
    let (begin, end): (usize, usize) = (rd(data + 0x110), rd(data + 0x118));
    let listed = |e: usize| (begin..end).step_by(0x10).any(|p| rd::<usize>(p) == e);
    let row = bar.rows.iter().position(|r| r.entry == entry);
    match row {
        Some(i) if listed(bar.rows[i].e) => {
            let r = &mut bar.rows[i];
            if r.object != object {
                // A new boss item (next stock): point our entry at it.
                crate::boss_log!("[PB][BossBar] row {i} -> item {object:#x} kind={kind}");
                wr(r.e + 8, item);
                wr(r.e + 0x10, object);
                wr(r.e + 0x14, kind);
                wr(r.e + 0x18, 0u8);
                r.object = object;
                if i == 0 {
                    ICON.store(kind, Relaxed);
                }
                bar.restart |= bar.shown > 0;
            }
        }
        // The game drops an entry before GO, and when its boss item goes at a KO.
        Some(i) if bar.shown > 0 && bar.rows[i].object == object => {}
        _ => {
            if row.is_none() && bar.rows.len() >= ROWS {
                return;
            }
            let Some(e) = push(data, item, object, kind) else { return };
            crate::boss_log!("[PB][BossBar] entry {entry} listed for item {object:#x} kind={kind}");
            let new = Row { entry, object, e, name: name(kind) };
            if row.unwrap_or(bar.rows.len()) == 0 {
                ICON.store(kind, Relaxed);
            }
            match row {
                Some(i) => {
                    // Back into its own slot, so each name stays over its own bar.
                    let (begin, end): (usize, usize) = (rd(data + 0x110), rd(data + 0x118));
                    let (a, b) = (begin + i * 0x10, end - 0x10);
                    if a < b {
                        let (x, y): ([usize; 2], [usize; 2]) = (rd(a), rd(b));
                        wr(a, y);
                        wr(b, x);
                    }
                    bar.rows[i] = new;
                    bar.restart |= bar.shown > 0;
                }
                None => {
                    // A boss that arrives after the bar is up (Dharkon's entrance) needs it set up again.
                    bar.rows.push(new);
                    bar.restart |= bar.shown > 0;
                }
            }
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
    ]
    .iter()
    .find(|(k, _)| *k == kind)
    .map_or("\0", |(_, n)| n)
}

unsafe fn push(data: usize, item: usize, object: u32, kind: i32) -> Option<usize> {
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
    wr(e, at(a.entry_vtable));
    wr(e + 8, item);
    wr(e + 0x10, object);
    wr(e + 0x14, kind);
    wr(e + 0x18, 0u8);
    let end: usize = rd(data + 0x118);
    if end != rd::<usize>(data + 0x120) {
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
        *bar = Bar { rows: Vec::new(), shown: 0, restart: false, bosses: Vec::new(), cards: Vec::new() };
    }
    ICON.store(-1, Relaxed);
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
    for (slot, off) in [0xd0usize, 0xe0].into_iter().enumerate() {
        let e: usize = rd(first + slot * 0x10);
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
            // Fighter entry: its card number at +0x41e4, whether it has one at +0x41e8.
            let info: usize = rd(manager + 0x20 + entry * 8);
            if info == 0 || rd::<u8>(info + 0x41e8) == 0 {
                continue;
            }
            let pane = find_pane(layout, format!("p{}\0", rd::<u32>(info + 0x41e4) + 1).as_bytes());
            if pane != 0 {
                let x = old.iter().find(|c| c.0 == pane).map_or(rd::<f32>(pane + 0x30), |c| c.1);
                bar.cards.push((pane, x, bosses.contains(&entry), x));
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

unsafe extern "C" fn layout_show(ctx: &mut InlineCtx) {
    if ctx.registers[30].x() as usize == at(HUD_SHOW_RETURN) {
        HUD_LAYOUT.store(ctx.registers[0].x() as usize, Relaxed);
    }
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
        A64InlineHook((text + HUD_SETUP) as _, hud_setup as _);
        A64InlineHook((text + HUD_UPDATE) as _, hud_update as _);
        A64InlineHook((text + ICON_KIND) as _, icon_kind as _);
        A64InlineHook((text + a.layout_show) as _, layout_show as _);
        ARMED.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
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
