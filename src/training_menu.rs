use skyline::hooks::{getRegionAddress, Region};
use std::{ffi::c_void, sync::OnceLock};

static CPU_ACTION: OnceLock<usize> = OnceLock::new();

#[skyline::hook(offset = *CPU_ACTION.get().unwrap())]
unsafe fn set_cpu_action(controller: *mut c_void, action: i32) {
    // Training visits reserved Galeem/Dharkon puppet entries before they have a controller.
    if controller.is_null() && smash::app::smashball::is_training_mode() {
        return;
    }
    original!()(controller, action);
}

fn cpu_action_site(words: &[u32]) -> Option<usize> {
    let sites = words.windows(17).position(matches_setter)?;
    if words[sites + 1..].windows(17).any(matches_setter) {
        return None;
    }
    Some(sites)
}

fn matches_setter(w: &[u32]) -> bool {
    // Ignore relocations for the two global loads, not the null branch or structure offsets.
    let global =
        |i: usize| w[i] & 0x9f00_001f == 0x9000_0008 && w[i + 1] & 0xffc0_03ff == 0xf940_0108;
    global(0)
        && w[2..5] == [0xb4000188, 0xf9402c00, 0x39302001]
        && global(5)
        && w[7..]
            == [
                0xf9400108, 0x13001c29, 0x71009d3f, 0x540000ac, 0xf9404508, 0x8b219108, 0x14000003,
                0xd65f03c0, 0xf9404508, 0x7918241f,
            ]
}

pub(super) unsafe fn install() {
    let text = getRegionAddress(Region::Text) as usize;
    let end = getRegionAddress(Region::Rodata) as usize;
    let start = 0x6a8000;
    let limit = end.saturating_sub(text).min(0x6d0000);
    if limit > start {
        let words = std::slice::from_raw_parts((text + start) as *const u32, (limit - start) / 4);
        if let Some(index) = cpu_action_site(words) {
            if CPU_ACTION.set(start + index * 4).is_ok() {
                skyline::install_hook!(set_cpu_action);
            }
            return;
        }
    }
    println!("[PB][Training] Unknown CPU action routine; leaving it unchanged");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_only_a_unique_verified_setter() {
        let mut body = [
            0xd0025fe8, 0xf947ed08, 0xb4000188, 0xf9402c00, 0x39302001, 0xf0025fe8, 0xf9407508,
            0xf9400108, 0x13001c29, 0x71009d3f, 0x540000ac, 0xf9404508, 0x8b219108, 0x14000003,
            0xd65f03c0, 0xf9404508, 0x7918241f,
        ];
        assert_eq!(cpu_action_site(&body), Some(0));
        assert_eq!(cpu_action_site(&body.repeat(2)), None);
        body[3] ^= 0x400;
        assert_eq!(cpu_action_site(&body), None);
    }
}
