//! Game files other mods replace too: both CSS layouts, the CSS icon arrangement and the
//! announcer bank (its tones, audio and sound labels). Shipping whole copies of them made
//! ARCropolis report conflicts with custom CSS, extra-slot and announcer mods, so each is
//! patched as it loads, on top of whichever version is loaded: another mod's or the game's.
//!
//! The assets are the parts the 3.2.0 copies added: icon arrangement rows 91-254 and the
//! boss announcer tones and tracks (bank 4502 tones 112-122 there).

use arcropolis_api::{arc_callback, hash40, load_original_file};
use prc::{ParamList, ParamStruct};
use std::sync::OnceLock;

/// The game's CSS has 91 slots; the 91+ fix most extra-slot mods use extends it to 255.
const CSS_SLOTS: usize = 255;
const PANE_SETS: [&str; 2] = ["set_parts_chr_s_", "set_parts_chr_bg_s_"];
/// Off-screen spot the 91+ fix parks its extra panes at.
const PARKED: (f32, f32) = (-6000.0, 6000.0);

/// (file, layout inside it, 13.0.5 size)
const CSS_LAYOUTS: [(&str, &str, usize); 2] = [
    ("ui/layout/menu/chara_select/chara_select/layout.arc", "blyt/chara_select.bflyt", 4_303_120),
    (
        "ui/layout/menu/compe_chara_select/compe_chara_select/layout.arc",
        "blyt/compe_chara_select.bflyt",
        1_935_008,
    ),
];
const ICON_ARRANGEMENT: &str = "ui/param/menu/chara_icon_arrangement.prc";
const LABELS: &str = "sound/param/soundlabelinfo.sli";
const BANK: &str = "sound/bank/narration/vc_narration_characall.nus3bank";
const AUDIO: &str = "sound/bank/narration/vc_narration_characall.nus3audio";
/// Any label of the announcer bank, to read the bank's id from.
const BANK_ID_LABEL: &str = "vc_narration_characall_mario";

static ARRANGEMENT_ROWS: &[u8] = include_bytes!("../assets/chara_icon_arrangement.prc");

struct Callout {
    name: &'static str,
    tone: &'static [u8],
    track: &'static [u8],
}

macro_rules! callouts {
    ($(($name:literal, $track:literal)),* $(,)?) => {
        [$(Callout {
            name: concat!("vc_narration_characall_", $name),
            tone: include_bytes!(concat!("../assets/narration/", $name, ".tone")),
            track: include_bytes!(concat!("../assets/narration/", $track, ".idsp")),
        }),*]
    };
}

static CALLOUTS: [Callout; 11] = callouts![
    ("crazyhand", "crazyhand"),
    ("darz", "darz"),
    ("dracula", "dracula"),
    ("kiila", "kiila"),
    ("galleom", "galleom"),
    ("ganonboss", "ganonboss"),
    ("marx", "marx"),
    ("masterhand", "masterhand"),
    ("rathalos", "rathalos"),
    ("masterhandwol", "masterhand"),
    ("masterhandwol2", "masterhandwol2"),
];

static BANK_RESERVE: OnceLock<usize> = OnceLock::new();

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn put_u32(b: &mut [u8], at: usize, value: u32) {
    b[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn c_str(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]
}

/// Replaces one member of a little-endian SARC. Later members move by a multiple of
/// 0x2000, the largest alignment these archives use, so every member keeps its alignment.
fn replace_sarc_member(
    sarc: &[u8],
    name: &str,
    patch: impl FnOnce(&[u8]) -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    if sarc.get(..4)? != b"SARC" || u16_at(sarc, 6)? != 0xFEFF || sarc.get(0x14..0x18)? != b"SFAT" {
        return None;
    }
    let data = u32_at(sarc, 0x0C)? as usize;
    let count = u16_at(sarc, 0x1A)? as usize;
    let key = u32_at(sarc, 0x1C)?;
    let hash = name.bytes().fold(0u32, |h, c| h.wrapping_mul(key).wrapping_add(c as u32));
    let nodes = || (0..count).map(|i| 0x20 + 0x10 * i);
    let node = nodes().find(|&n| u32_at(sarc, n) == Some(hash))?;
    let start = data + u32_at(sarc, node + 8)? as usize;
    let end = data + u32_at(sarc, node + 12)? as usize;
    let new = patch(sarc.get(start..end)?)?;
    let shift = (start + new.len()).saturating_sub(end).next_multiple_of(0x2000);

    let mut out = Vec::with_capacity(sarc.len() + shift);
    out.extend_from_slice(&sarc[..start]);
    out.extend_from_slice(&new);
    out.resize(end + shift, 0);
    out.extend_from_slice(&sarc[end..]);
    for n in nodes() {
        let (s, e) = (u32_at(&out, n + 8)?, u32_at(&out, n + 12)?);
        if n == node {
            put_u32(&mut out, n + 12, s + new.len() as u32);
        } else if data + s as usize >= end {
            put_u32(&mut out, n + 8, s + shift as u32);
            put_u32(&mut out, n + 12, e + shift as u32);
        }
    }
    let len = out.len() as u32;
    put_u32(&mut out, 0x08, len);
    Some(out)
}

/// Gives each CSS pane set all 255 slots the way the 91+ fix does: copies of the set's last
/// pane, parked off screen, right after it. A layout that already has them is left alone.
fn extend_css_panes(flyt: &[u8]) -> Option<Vec<u8>> {
    if flyt.get(..4)? != b"FLYT" || u16_at(flyt, 4)? != 0xFEFF {
        return None;
    }
    let header = u16_at(flyt, 6)? as usize;
    let count = u16_at(flyt, 0x10)? as usize;
    let mut sections = Vec::with_capacity(count);
    let mut at = header;
    for _ in 0..count {
        let len = u32_at(flyt, at + 4)? as usize;
        sections.push(flyt.get(at..at + len)?);
        at += len;
    }
    let slot = |section: &[u8], set: &str| -> Option<usize> {
        if section.get(..4)? != b"prt1" || section.len() < 0x34 {
            return None;
        }
        std::str::from_utf8(c_str(&section[0x0C..0x24])).ok()?.strip_prefix(set)?.parse().ok()
    };
    let last: Vec<Option<usize>> = PANE_SETS
        .iter()
        .map(|set| sections.iter().filter_map(|s| slot(s, set)).max())
        .collect();

    let mut out = flyt[..header].to_vec();
    let mut added = 0;
    for section in &sections {
        out.extend_from_slice(section);
        for (set, last) in PANE_SETS.iter().zip(&last) {
            let Some(last) = *last else { continue };
            if slot(section, set) != Some(last) {
                continue;
            }
            for i in last + 1..CSS_SLOTS {
                let mut pane = section.to_vec();
                let name = format!("{set}{i}");
                pane[0x0C..0x24].fill(0);
                pane[0x0C..0x0C + name.len()].copy_from_slice(name.as_bytes());
                pane[0x2C..0x30].copy_from_slice(&PARKED.0.to_le_bytes());
                pane[0x30..0x34].copy_from_slice(&PARKED.1.to_le_bytes());
                out.extend_from_slice(&pane);
                added += 1;
            }
        }
    }
    if added == 0 {
        return None;
    }
    out[0x10..0x12].copy_from_slice(&((count + added) as u16).to_le_bytes());
    let len = out.len() as u32;
    put_u32(&mut out, 0x0C, len);
    Some(out)
}

/// Fills each arrangement list up to 255 rows with the 91+ fix's rows.
fn extend_icon_arrangement(base: &[u8]) -> Option<Vec<u8>> {
    let mut root = prc::read_stream(&mut std::io::Cursor::new(base)).ok()?;
    let template: ParamStruct = prc::read_stream(&mut std::io::Cursor::new(ARRANGEMENT_ROWS)).ok()?;
    let mut changed = false;
    for (key, value) in root.0.iter_mut() {
        let Ok(list) = value.try_into_mut::<ParamList>() else { continue };
        let Some(rows) = template
            .0
            .iter()
            .find(|(k, _)| *k == *key)
            .and_then(|(_, v)| v.try_into_ref::<ParamList>().ok())
        else {
            continue;
        };
        if list.0.len() < rows.0.len() {
            list.0.extend_from_slice(&rows.0[list.0.len()..]);
            changed = true;
        }
    }
    if !changed {
        return None;
    }
    let mut out = std::io::Cursor::new(Vec::new());
    prc::write_stream(&mut out, &root).ok()?;
    Some(out.into_inner())
}

/// nus3bank sections as (table of contents entry, section start, payload length).
fn bank_sections(bank: &[u8]) -> Option<Vec<(usize, usize, usize)>> {
    if bank.get(..4)? != b"NUS3" || bank.get(8..16)? != b"BANKTOC " {
        return None;
    }
    let toc_len = u32_at(bank, 16)? as usize;
    let count = u32_at(bank, 20)? as usize;
    let mut at = 20 + toc_len;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let toc = 24 + 8 * i;
        let len = u32_at(bank, toc + 4)? as usize;
        if bank.get(toc..toc + 4)? != bank.get(at..at + 4)? || u32_at(bank, at + 4)? as usize != len {
            return None;
        }
        out.push((toc, at, len));
        at += 8 + len;
    }
    Some(out)
}

fn tone_section(bank: &[u8]) -> Option<(usize, usize, usize)> {
    bank_sections(bank)?.into_iter().find(|&(_, at, _)| &bank[at..at + 4] == b"TONE")
}

/// TONE payload: count, then (offset, length) per tone from the payload start, then the tones.
fn tones(payload: &[u8]) -> Option<Vec<&[u8]>> {
    let count = u32_at(payload, 0)? as usize;
    (0..count)
        .map(|i| {
            let at = u32_at(payload, 4 + 8 * i)? as usize;
            payload.get(at..at + u32_at(payload, 8 + 8 * i)? as usize)
        })
        .collect()
}

fn tone_name(tone: &[u8]) -> &[u8] {
    let len = tone.get(12).copied().unwrap_or(0) as usize;
    tone.get(13..12 + len).unwrap_or(&[])
}

fn tone_names(bank: &[u8]) -> Option<Vec<&[u8]>> {
    let (_, at, len) = tone_section(bank)?;
    Some(tones(bank.get(at + 8..at + 8 + len)?)?.into_iter().map(tone_name).collect())
}

/// Appends the boss tones the bank lacks. A tone's place in the bank picks its track in the
/// nus3audio, so tones and tracks are both appended in `CALLOUTS` order.
fn append_tones(bank: &[u8]) -> Option<Vec<u8>> {
    let (toc, at, len) = tone_section(bank)?;
    let mut all = tones(bank.get(at + 8..at + 8 + len)?)?;
    let before = all.len();
    for callout in &CALLOUTS {
        if !all[..before].iter().any(|t| tone_name(t) == callout.name.as_bytes()) {
            all.push(callout.tone);
        }
    }
    if all.len() == before {
        return None;
    }
    let mut payload = (all.len() as u32).to_le_bytes().to_vec();
    let mut offset = 4 + 8 * all.len();
    for tone in &all {
        payload.extend_from_slice(&(offset as u32).to_le_bytes());
        payload.extend_from_slice(&(tone.len() as u32).to_le_bytes());
        offset += tone.len().next_multiple_of(4);
    }
    for tone in &all {
        payload.extend_from_slice(tone);
        payload.resize(payload.len().next_multiple_of(4), 0);
    }

    let mut out = bank[..at + 4].to_vec();
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&bank[at + 8 + len..]);
    put_u32(&mut out, toc + 4, payload.len() as u32);
    let total = out.len() as u32 - 8;
    put_u32(&mut out, 4, total);
    Some(out)
}

struct Track<'a> {
    id: u32,
    name: &'a [u8],
    data: &'a [u8],
}

fn audio_sections(audio: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    if audio.get(..4)? != b"NUS3" || audio.get(8..16)? != b"AUDIINDX" {
        return None;
    }
    let mut out = Vec::new();
    let mut at = 8;
    while at + 8 <= audio.len() {
        let magic_len = if &audio[at..at + 4] == b"AUDI" { 8 } else { 4 };
        let len = u32_at(audio, at + magic_len)? as usize;
        let start = at + magic_len + 4;
        out.push((&audio[at..at + magic_len], audio.get(start..start + len)?));
        if &audio[at..at + 4] == b"PACK" {
            break;
        }
        at = start + len;
    }
    Some(out)
}

fn audio_tracks(audio: &[u8]) -> Option<Vec<Track<'_>>> {
    let sections = audio_sections(audio)?;
    let section = |magic: &[u8]| sections.iter().find(|(m, _)| *m == magic).map(|(_, p)| *p);
    let count = u32_at(section(b"AUDIINDX")?, 0)? as usize;
    let (ids, names, offsets) = (section(b"TNID")?, section(b"NMOF")?, section(b"ADOF")?);
    (0..count)
        .map(|i| {
            let name = u32_at(names, 4 * i)? as usize;
            let at = u32_at(offsets, 8 * i)? as usize;
            Some(Track {
                id: u32_at(ids, 4 * i)?,
                name: c_str(audio.get(name..)?),
                data: audio.get(at..at + u32_at(offsets, 8 * i + 4)? as usize)?,
            })
        })
        .collect()
}

/// Lays a nus3audio out the way the game's are: packed names, then tracks aligned to 16.
/// Tracks that pointed at the same audio keep sharing it, as two of the game's do.
fn write_audio(tracks: &[Track]) -> Vec<u8> {
    let n = tracks.len();
    let mut data_at = Vec::with_capacity(n);
    let mut pack_len = 0;
    for (i, t) in tracks.iter().enumerate() {
        match tracks[..i].iter().position(|earlier| std::ptr::eq(earlier.data, t.data)) {
            Some(same) => data_at.push(data_at[same]),
            None => {
                data_at.push(pack_len);
                pack_len += t.data.len().next_multiple_of(16);
            }
        }
    }
    // NUS3, AUDIINDX, TNID, NMOF and ADOF, then the TNNM header.
    let names_at = 8 + 16 + (8 + 4 * n) + (8 + 4 * n) + (8 + 8 * n) + 8;
    let names_len: usize = tracks.iter().map(|t| t.name.len() + 1).sum::<usize>().next_multiple_of(4);
    let junk_at = names_at + names_len;
    let junk_len = (16 - (junk_at + 16) % 16) % 16;
    let pack_at = junk_at + 8 + junk_len + 8;

    fn section(out: &mut Vec<u8>, magic: &[u8], len: usize) {
        out.extend_from_slice(magic);
        out.extend_from_slice(&(len as u32).to_le_bytes());
    }
    let mut out = Vec::with_capacity(pack_at + pack_len);
    out.extend_from_slice(b"NUS3");
    out.extend_from_slice(&((pack_at + pack_len - 8) as u32).to_le_bytes());
    section(&mut out, b"AUDIINDX", 4);
    out.extend_from_slice(&(n as u32).to_le_bytes());
    section(&mut out, b"TNID", 4 * n);
    tracks.iter().for_each(|t| out.extend_from_slice(&t.id.to_le_bytes()));
    section(&mut out, b"NMOF", 4 * n);
    let mut at = names_at;
    for t in tracks {
        out.extend_from_slice(&(at as u32).to_le_bytes());
        at += t.name.len() + 1;
    }
    section(&mut out, b"ADOF", 8 * n);
    for (t, at) in tracks.iter().zip(&data_at) {
        out.extend_from_slice(&((pack_at + at) as u32).to_le_bytes());
        out.extend_from_slice(&(t.data.len() as u32).to_le_bytes());
    }
    section(&mut out, b"TNNM", names_len);
    for t in tracks {
        out.extend_from_slice(t.name);
        out.push(0);
    }
    out.resize(junk_at, 0);
    section(&mut out, b"JUNK", junk_len);
    out.resize(junk_at + 8 + junk_len, 0);
    section(&mut out, b"PACK", pack_len);
    for (i, t) in tracks.iter().enumerate() {
        if data_at[..i].contains(&data_at[i]) {
            continue;
        }
        out.extend_from_slice(t.data);
        out.resize(out.len().next_multiple_of(16), 0);
    }
    out
}

/// Appends the boss tracks the audio lacks, matching `append_tones` on the same bank.
fn append_tracks(audio: &[u8]) -> Option<Vec<u8>> {
    let mut all = audio_tracks(audio)?;
    let before = all.len();
    for callout in &CALLOUTS {
        if !all[..before].iter().any(|t| t.name == callout.name.as_bytes()) {
            all.push(Track { id: all.len() as u32, name: callout.name.as_bytes(), data: callout.track });
        }
    }
    (all.len() > before).then(|| write_audio(&all))
}

/// Points each boss label at its tone in the final bank. Labels stay sorted by hash.
fn patch_labels(sli: &[u8], bank: &[u8]) -> Option<Vec<u8>> {
    if sli.get(..4)? != b"SLI\0" {
        return None;
    }
    let count = u32_at(sli, 8)? as usize;
    let mut rows = (0..count)
        .map(|i| {
            let at = 12 + 16 * i;
            Some((u64_at(sli, at)?, u32_at(sli, at + 8)?, u32_at(sli, at + 12)?))
        })
        .collect::<Option<Vec<_>>>()?;
    rows.sort_by_key(|r| r.0);
    let bank_id = rows.iter().find(|r| r.0 == hash40(BANK_ID_LABEL).as_u64())?.1;
    let tones = tone_names(bank)?;
    let mut changed = false;
    for callout in &CALLOUTS {
        let Some(tone) = tones.iter().position(|t| *t == callout.name.as_bytes()) else { continue };
        let row = (hash40(callout.name).as_u64(), bank_id, tone as u32);
        match rows.binary_search_by_key(&row.0, |r| r.0) {
            Ok(i) if rows[i] == row => {}
            Ok(i) => {
                rows[i] = row;
                changed = true;
            }
            Err(i) => {
                rows.insert(i, row);
                changed = true;
            }
        }
    }
    if !changed {
        return None;
    }
    let mut out = sli[..8].to_vec();
    out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    for (label, bank, tone) in rows {
        out.extend_from_slice(&label.to_le_bytes());
        out.extend_from_slice(&bank.to_le_bytes());
        out.extend_from_slice(&tone.to_le_bytes());
    }
    Some(out)
}

/// Serves the patched file in place of the loaded one, or the loaded one unchanged.
fn serve(hash: u64, data: &mut [u8], len: usize, patched: Option<Vec<u8>>) -> Option<usize> {
    match patched {
        Some(out) if out.len() <= data.len() => {
            data[..out.len()].copy_from_slice(&out);
            Some(out.len())
        }
        Some(out) => {
            crate::boss_log!(
                "[PB][MergedFiles] hash=0x{:x} kept_loaded_file patched_size={} reserved={}",
                hash,
                out.len(),
                data.len()
            );
            Some(len)
        }
        None => Some(len),
    }
}

#[arc_callback]
fn css_layout(hash: u64, data: &mut [u8]) -> Option<usize> {
    let len = load_original_file(hash, &mut *data)?;
    let (_, layout, _) = CSS_LAYOUTS.iter().find(|(path, ..)| hash40(path).as_u64() == hash)?;
    let patched = replace_sarc_member(&data[..len], layout, extend_css_panes);
    serve(hash, data, len, patched)
}

#[arc_callback]
fn icon_arrangement(hash: u64, data: &mut [u8]) -> Option<usize> {
    let len = load_original_file(hash, &mut *data)?;
    let patched = extend_icon_arrangement(&data[..len]);
    serve(hash, data, len, patched)
}

#[arc_callback]
fn announcer_bank(hash: u64, data: &mut [u8]) -> Option<usize> {
    let len = load_original_file(hash, &mut *data)?;
    let patched = append_tones(&data[..len]);
    serve(hash, data, len, patched)
}

#[arc_callback]
fn announcer_audio(hash: u64, data: &mut [u8]) -> Option<usize> {
    let len = load_original_file(hash, &mut *data)?;
    let patched = append_tracks(&data[..len]);
    serve(hash, data, len, patched)
}

#[arc_callback]
fn announcer_labels(hash: u64, data: &mut [u8]) -> Option<usize> {
    let len = load_original_file(hash, &mut *data)?;
    // Loads through `announcer_bank`, so the boss tones are already in it.
    let mut bank = vec![0; *BANK_RESERVE.get()?];
    let patched = load_original_file(hash40(BANK), &mut bank[..])
        .and_then(|bank_len| patch_labels(&data[..len], &bank[..bank_len]));
    serve(hash, data, len, patched)
}

/// Size of the largest copy of each file in any mod folder, so a bigger replacement still fits.
fn largest_mod_copies<const N: usize>(paths: [&str; N]) -> [usize; N] {
    let mut sizes = [0; N];
    if let Ok(mods) = std::fs::read_dir("sd:/ultimate/mods") {
        for dir in mods.flatten() {
            for (size, path) in sizes.iter_mut().zip(paths) {
                if let Ok(meta) = std::fs::metadata(dir.path().join(path)) {
                    *size = (*size).max(meta.len() as usize);
                }
            }
        }
    }
    sizes
}

pub fn install() {
    let [select, compe, arrangement, labels, bank, audio] = largest_mod_copies([
        CSS_LAYOUTS[0].0,
        CSS_LAYOUTS[1].0,
        ICON_ARRANGEMENT,
        LABELS,
        BANK,
        AUDIO,
    ]);
    // The extra panes take about 40 KB per layout.
    css_layout::install(CSS_LAYOUTS[0].0, select.max(CSS_LAYOUTS[0].2) + 0x20000);
    css_layout::install(CSS_LAYOUTS[1].0, compe.max(CSS_LAYOUTS[1].2) + 0x20000);
    icon_arrangement::install(ICON_ARRANGEMENT, arrangement.max(9_407) + 0x10000);
    let bank = *BANK_RESERVE.get_or_init(|| bank.max(63_384) + 0x2000);
    announcer_bank::install(BANK, bank);
    let tracks: usize = CALLOUTS.iter().map(|c| c.track.len() + c.name.len() + 32).sum();
    announcer_audio::install(AUDIO, audio.max(4_301_472) + tracks + 0x1000);
    announcer_labels::install(LABELS, labels.max(332_764) + 0x1000);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flyt(sections: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"FLYT\xFF\xFE\x14\x00\x00\x00\x00\x09".to_vec();
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(sections.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        sections.iter().for_each(|s| out.extend_from_slice(s));
        let len = out.len() as u32;
        put_u32(&mut out, 0x0C, len);
        out
    }

    fn pane(name: &str, x: f32) -> Vec<u8> {
        let mut s = vec![0u8; 0x40];
        s[..4].copy_from_slice(b"prt1");
        put_u32(&mut s, 4, 0x40);
        s[0x0C..0x0C + name.len()].copy_from_slice(name.as_bytes());
        s[0x2C..0x30].copy_from_slice(&x.to_le_bytes());
        s[0x3C] = 7;
        s
    }

    fn other(magic: &[u8; 4]) -> Vec<u8> {
        let mut s = magic.to_vec();
        s.extend_from_slice(&12u32.to_le_bytes());
        s.extend_from_slice(&[1, 2, 3, 4]);
        s
    }

    #[test]
    fn panes_fill_up_to_255_right_after_the_last_one_parked_off_screen() {
        let base = flyt(&[
            other(b"pas1"),
            pane("set_parts_chr_s_0", 1.0),
            pane("set_parts_chr_s_1", 2.0),
            other(b"pae1"),
        ]);
        let out = extend_css_panes(&base).unwrap();
        assert_eq!(u16_at(&out, 0x10), Some(4 + 253));
        assert_eq!(u32_at(&out, 0x0C), Some(out.len() as u32));
        let clone = &out[0x14 + 12 + 0x40 * 2..][..0x40];
        assert_eq!(c_str(&clone[0x0C..0x24]), b"set_parts_chr_s_2");
        assert_eq!(&clone[0x2C..0x34], [PARKED.0.to_le_bytes(), PARKED.1.to_le_bytes()].concat());
        assert_eq!(clone[0x3C], 7);
        assert_eq!(&out[out.len() - 12..out.len() - 8], &b"pae1"[..]);
        assert!(extend_css_panes(&out).is_none(), "a full layout is left alone");
    }

    #[test]
    fn layout_without_css_panes_is_left_alone() {
        assert!(extend_css_panes(&flyt(&[pane("other_pane_1", 0.0)])).is_none());
    }

    fn sarc(members: &[(&str, &[u8], usize)]) -> Vec<u8> {
        let data_at = 0x100;
        let mut nodes = Vec::new();
        let mut body = Vec::new();
        for (name, bytes, align) in members {
            body.resize(body.len().next_multiple_of(*align), 0);
            let hash = name.bytes().fold(0u32, |h, c| h.wrapping_mul(0x65).wrapping_add(c as u32));
            nodes.push((hash, body.len() as u32, (body.len() + bytes.len()) as u32));
            body.extend_from_slice(bytes);
        }
        nodes.sort();
        let mut out = b"SARC\x14\x00\xFF\xFE".to_vec();
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data_at as u32).to_le_bytes());
        out.extend_from_slice(&[0, 1, 0, 0]);
        out.extend_from_slice(b"SFAT\x0C\x00");
        out.extend_from_slice(&(nodes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0x65u32.to_le_bytes());
        for (hash, s, e) in nodes {
            [hash, 0, s, e].iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
        }
        out.resize(data_at, 0);
        out.extend_from_slice(&body);
        let len = out.len() as u32;
        put_u32(&mut out, 8, len);
        out
    }

    fn member<'a>(sarc: &'a [u8], name: &str) -> &'a [u8] {
        let hash = name.bytes().fold(0u32, |h, c| h.wrapping_mul(0x65).wrapping_add(c as u32));
        let count = u16_at(sarc, 0x1A).unwrap() as usize;
        let n = (0..count).map(|i| 0x20 + 0x10 * i).find(|&n| u32_at(sarc, n) == Some(hash)).unwrap();
        let data = u32_at(sarc, 0x0C).unwrap() as usize;
        &sarc[data + u32_at(sarc, n + 8).unwrap() as usize..data + u32_at(sarc, n + 12).unwrap() as usize]
    }

    #[test]
    fn grown_sarc_member_keeps_later_members_aligned_and_intact() {
        let texture = [9u8; 0x30];
        let base = sarc(&[("a.bflyt", &[1; 0x30], 4), ("b.bflyt", &[2; 0x10], 4), ("timg/t.bntx", &texture, 0x2000)]);
        let out = replace_sarc_member(&base, "a.bflyt", |old| Some([old, &[3; 0x50]].concat())).unwrap();
        assert_eq!(member(&out, "a.bflyt"), [&[1u8; 0x30][..], &[3; 0x50]].concat());
        assert_eq!(member(&out, "b.bflyt"), [2; 0x10]);
        assert_eq!(member(&out, "timg/t.bntx"), texture);
        let data = u32_at(&out, 0x0C).unwrap() as usize;
        let tex_at = member(&out, "timg/t.bntx").as_ptr() as usize - out.as_ptr() as usize - data;
        assert_eq!(tex_at % 0x2000, 0);
        assert_eq!(u32_at(&out, 8), Some(out.len() as u32));
        assert!(replace_sarc_member(&base, "missing.bflyt", |_| Some(vec![])).is_none());
    }

    fn bank(tones: &[Vec<u8>]) -> Vec<u8> {
        let mut payload = (tones.len() as u32).to_le_bytes().to_vec();
        let mut at = 4 + 8 * tones.len();
        for t in tones {
            payload.extend_from_slice(&(at as u32).to_le_bytes());
            payload.extend_from_slice(&(t.len() as u32).to_le_bytes());
            at += t.len();
        }
        tones.iter().for_each(|t| payload.extend_from_slice(t));
        let sections: [(&[u8; 4], Vec<u8>); 3] = [(b"PROP", vec![5; 8]), (b"TONE", payload), (b"PACK", vec![6; 16])];
        let mut out = b"NUS3\0\0\0\0BANKTOC ".to_vec();
        out.extend_from_slice(&((4 + 8 * sections.len()) as u32).to_le_bytes());
        out.extend_from_slice(&(sections.len() as u32).to_le_bytes());
        for (m, p) in &sections {
            out.extend_from_slice(*m);
            out.extend_from_slice(&(p.len() as u32).to_le_bytes());
        }
        for (m, p) in &sections {
            out.extend_from_slice(*m);
            out.extend_from_slice(&(p.len() as u32).to_le_bytes());
            out.extend_from_slice(p);
        }
        let total = out.len() as u32 - 8;
        put_u32(&mut out, 4, total);
        out
    }

    fn tone(name: &str) -> Vec<u8> {
        let mut t = vec![0, 0, 0, 0, 0xFF, 0xFF, 0xE7, 0x87, 0x1F, 0x98, 0x0C, 0];
        t.push(name.len() as u8 + 1);
        t.extend_from_slice(name.as_bytes());
        t.push(0);
        t.resize(t.len().next_multiple_of(4) + 8, 0);
        t
    }

    #[test]
    fn missing_boss_tones_are_appended_once() {
        let base = bank(&[tone("vc_narration_characall_mario"), tone("vc_narration_characall_marx")]);
        let out = append_tones(&base).unwrap();
        let names = tone_names(&out).unwrap();
        assert_eq!(names.len(), 2 + CALLOUTS.len() - 1);
        assert_eq!(names[1], b"vc_narration_characall_marx");
        assert_eq!(names[2], CALLOUTS[0].name.as_bytes());
        assert!(!names[2..].contains(&&b"vc_narration_characall_marx"[..]));
        assert_eq!(u32_at(&out, 4), Some(out.len() as u32 - 8));
        assert_eq!(&out[out.len() - 16..], [6; 16]);
        assert!(append_tones(&out).is_none());
    }

    #[test]
    fn audio_round_trips_and_gets_the_boss_tracks_in_tone_order() {
        let base = write_audio(&[
            Track { id: 0, name: b"vc_narration_characall_mario", data: &[1; 40] },
            Track { id: 1, name: b"vc_narration_characall_marx", data: &[2; 16] },
        ]);
        assert_eq!(write_audio(&audio_tracks(&base).unwrap()), base);
        let out = append_tracks(&base).unwrap();
        let tracks = audio_tracks(&out).unwrap();
        let final_bank = append_tones(&bank(&[tone("vc_narration_characall_mario"), tone("vc_narration_characall_marx")])).unwrap();
        let tones = tone_names(&final_bank).unwrap();
        assert_eq!(tracks.iter().map(|t| t.name).collect::<Vec<_>>(), tones);
        assert!(tracks.iter().enumerate().all(|(i, t)| t.id == i as u32));
        assert_eq!(tracks[1].data, [2; 16]);
        assert_eq!(tracks[2].data, CALLOUTS[0].track);
        let pack = audio_sections(&out).unwrap().into_iter().find(|(m, _)| *m == b"PACK").unwrap().1;
        assert_eq!((pack.as_ptr() as usize - out.as_ptr() as usize) % 16, 0);
        assert!(append_tracks(&out).is_none());
    }

    #[test]
    fn boss_labels_point_at_their_tones_and_stay_sorted() {
        let final_bank = append_tones(&bank(&[tone("vc_narration_characall_mario")])).unwrap();
        let mut sli = b"SLI\0\x01\0\0\0".to_vec();
        let mut rows = vec![(hash40(BANK_ID_LABEL).as_u64(), 4502u32, 0u32), (1, 7, 7), (u64::MAX, 8, 8)];
        rows.sort();
        sli.extend_from_slice(&(rows.len() as u32).to_le_bytes());
        for (a, b, c) in &rows {
            sli.extend_from_slice(&a.to_le_bytes());
            sli.extend_from_slice(&b.to_le_bytes());
            sli.extend_from_slice(&c.to_le_bytes());
        }
        let out = patch_labels(&sli, &final_bank).unwrap();
        let count = u32_at(&out, 8).unwrap() as usize;
        assert_eq!(count, 3 + CALLOUTS.len());
        let labels: Vec<_> = (0..count).map(|i| u64_at(&out, 12 + 16 * i).unwrap()).collect();
        assert!(labels.windows(2).all(|w| w[0] < w[1]));
        let i = labels.iter().position(|&l| l == hash40("vc_narration_characall_masterhand").as_u64()).unwrap();
        assert_eq!((u32_at(&out, 12 + 16 * i + 8), u32_at(&out, 12 + 16 * i + 12)), (Some(4502), Some(8)));
        assert!(patch_labels(&out, &final_bank).is_none());
    }

    #[test]
    fn arrangement_lists_fill_to_the_template_and_full_ones_stay() {
        let template: ParamStruct = prc::read_stream(&mut std::io::Cursor::new(ARRANGEMENT_ROWS)).unwrap();
        let mut short = template.clone();
        for (_, v) in short.0.iter_mut() {
            if let Ok(list) = v.try_into_mut::<ParamList>() {
                list.0.truncate(91);
            }
        }
        let mut bytes = std::io::Cursor::new(Vec::new());
        prc::write_stream(&mut bytes, &short).unwrap();
        let out = extend_icon_arrangement(&bytes.into_inner()).unwrap();
        assert_eq!(prc::read_stream(&mut std::io::Cursor::new(out)).unwrap(), template);
        assert!(extend_icon_arrangement(ARRANGEMENT_ROWS).is_none());
    }

    /// Checks the patches against the game's own files and the 3.2.0 copies they replace.
    /// PB_VANILLA_DIR holds the dumped game files under their arc file names.
    #[test]
    #[ignore]
    fn vanilla_files_patch_into_the_320_copies() {
        let dir = std::env::var("PB_VANILLA_DIR").unwrap();
        let old = std::env::var("PB_320_DIR").unwrap();
        let read = |d: &str, p: &str| std::fs::read(format!("{d}/{p}")).unwrap();
        for (path, layout, _) in CSS_LAYOUTS {
            let out = replace_sarc_member(&read(&dir, path), layout, extend_css_panes).unwrap();
            assert_eq!(member(&out, layout), member(&read(&old, path), layout), "{path}");
        }
        let params = |b: Vec<u8>| prc::read_stream(&mut std::io::Cursor::new(b)).unwrap();
        assert_eq!(params(extend_icon_arrangement(&read(&dir, ICON_ARRANGEMENT)).unwrap()), params(read(&old, ICON_ARRANGEMENT)));
        let bank = append_tones(&read(&dir, BANK)).unwrap();
        assert_eq!(bank, read(&old, BANK));
        assert_eq!(patch_labels(&read(&dir, LABELS), &bank).unwrap(), read(&old, LABELS));
        let audio = read(&dir, AUDIO);
        let rebuilt = write_audio(&audio_tracks(&audio).unwrap());
        let first_difference = rebuilt.iter().zip(&audio).position(|(a, b)| a != b);
        assert_eq!((rebuilt.len(), first_difference), (audio.len(), None));
        let tracks = audio_tracks(&append_tracks(&audio).unwrap()).unwrap().into_iter().map(|t| (t.name.to_vec(), t.data.to_vec())).collect::<Vec<_>>();
        let tones = tone_names(&bank).unwrap();
        assert_eq!(tracks.iter().map(|t| &t.0[..]).collect::<Vec<_>>(), tones);
        let old_audio = read(&old, AUDIO);
        let shipped = audio_tracks(&old_audio).unwrap();
        assert!(tracks.iter().zip(&shipped).all(|(t, s)| t.1 == s.data));
    }
}
