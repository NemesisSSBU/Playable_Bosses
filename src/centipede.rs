//! A human Dharkon steers its centipede's head with the stick. The game only
//! homes it at a target; the body segments follow the head's trail on their own.
use smash::{
    app::{lua_bind::*, sv_battle_object as bo, BattleObjectModuleAccessor as Boma},
    lib::lua_const::*,
    phx::Vector3f,
};
use std::sync::Mutex;

const SPEED: f32 = 2.0; // the native head's attack-phase speed, units/frame
const TURN: f32 = 6.0; // degrees/frame; native homing turns ~4
// The native head attacks for ~400 frames, then dashes off-screen to end the
// move. Control stops there so the game can still finish it.
const CONTROL_FRAMES: f32 = 400.0;

#[derive(Clone, Copy)]
struct Steer {
    head: u32,
    x: f32,
    y: f32,
    ang: f32,
}

const IDLE: Steer = Steer { head: 0, x: 0., y: 0., ang: 0. };
static STEER: Mutex<[Steer; 8]> = Mutex::new([IDLE; 8]);

/// Turn `ang` toward `target` (degrees) by at most `max`, keeping `ang` unwrapped
/// so a handback to the game does not snap the head around.
pub(crate) fn turn_toward(ang: f32, target: f32, max: f32) -> f32 {
    let diff = (target - ang + 180.0).rem_euclid(360.0) - 180.0;
    ang + diff.clamp(-max, max)
}

pub unsafe fn tick(entry: usize, body: *mut Boma, human: bool, sx: f32, sy: f32) {
    let n = entry & 7;
    if body.is_null() {
        return;
    }
    let st = StatusModule::status_kind(body);
    let live = st == *ITEM_DARZ_STATUS_KIND_CENTIPEDE_START || st == *ITEM_DARZ_STATUS_KIND_CENTIPEDE_LOOP;
    let manager = crate::boss_helpers::item_manager();
    if !human || !live || manager.is_null() {
        STEER.lock().unwrap()[n] = IDLE;
        return;
    }
    // Segments, then their owner chain: body -> first segment -> ... -> head.
    let mut seg: [(u32, u32, *mut Boma); 16] = [(0, 0, core::ptr::null_mut()); 16];
    let mut count = 0;
    for i in 0..ItemManager::get_num_of_active_item_all(manager).min(256) {
        let item = ItemManager::get_active_item(manager, i) as *mut smash::app::Item;
        if item.is_null() || count == seg.len() {
            continue;
        }
        let id = Item::get_battle_object_id(item) as u32;
        if id == 0 || !bo::is_active(id) {
            continue;
        }
        let b = bo::module_accessor(id);
        if b.is_null() || smash::app::utility::get_kind(&mut *b) != *ITEM_KIND_DARZCENTIPEDE {
            continue;
        }
        seg[count] = (id, Item::owner_id(item) as u32, b);
        count += 1;
    }
    let seg = &seg[..count];
    let mine = |mut id: u32| {
        for _ in 0..=seg.len() {
            match seg.iter().find(|s| s.0 == id) {
                Some(s) if s.1 == (*body).battle_object_id => return true,
                Some(s) => id = s.1,
                None => return false,
            }
        }
        false
    };
    let held = sx * sx + sy * sy > 0.25;
    for &(id, _, b) in seg {
        if StatusModule::status_kind(b) != *ITEM_DARZCENTIPEDE_STATUS_KIND_HEAD_RUN
            || MotionModule::frame(b) >= CONTROL_FRAMES
            || !mine(id)
        {
            continue;
        }
        let mut all = STEER.lock().unwrap();
        let s = &mut all[n];
        let pos = *PostureModule::pos(b);
        if s.head != id {
            // Leave the game's homing alone until the player first steers.
            if !held {
                continue;
            }
            *s = Steer { head: id, x: pos.x, y: pos.y, ang: PostureModule::rot_z(b, 0) };
        }
        if held {
            s.ang = turn_toward(s.ang, sy.atan2(sx).to_degrees(), TURN);
        }
        let (sin, cos) = s.ang.to_radians().sin_cos();
        s.x += SPEED * cos;
        s.y += SPEED * sin;
        PostureModule::set_pos(b, &Vector3f { x: s.x, y: s.y, z: pos.z });
        let rot = Vector3f { x: PostureModule::rot_x(b, 0), y: PostureModule::rot_y(b, 0), z: s.ang };
        PostureModule::set_rot(b, &rot, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::turn_toward;

    #[test]
    fn turns_the_short_way_and_caps_the_rate() {
        assert_eq!(turn_toward(0.0, 90.0, 6.0), 6.0);
        assert_eq!(turn_toward(0.0, -90.0, 6.0), -6.0);
        assert_eq!(turn_toward(0.0, 3.0, 6.0), 3.0);
        // -170 is 20 degrees clockwise from 170, not 340 the other way.
        assert_eq!(turn_toward(170.0, -170.0, 6.0), 176.0);
        // An unwrapped native angle (-421 = -61) still turns the short way.
        assert!((turn_toward(-421.0, -58.0, 6.0) + 418.0).abs() < 1e-3);
    }
}
