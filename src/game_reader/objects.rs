//! Independent, bounded attack-observed weapon/item identities; not full enumeration.
use super::{native as game, sampling::{ObjectSample, OBJECT_CAPACITY}};
macro_rules! read {
    ($name:ident, $($args:expr),* $(,)?) => {{
        super::reader::count(stringify!($name), false);
        game::$name($($args),*)
    }};
}

use kirby_assist_core::shared::observations::projectiles::Sources;

static SOURCES: Sources = Sources::new();

pub unsafe fn remember(object: *mut game::Object) {
    if !game::object_pointer_aligned(object) { return; }
    let id = game::battle_object_id(object);
    if matches!(id >> 28,
        kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_WEAPON
            | kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_ITEM)
        && game::is_active(id)
        && game::module_accessor(id) == object {
        SOURCES.remember(id);
    }
}

pub fn clear() {
    SOURCES.clear();
}

pub unsafe fn collect() -> [Option<ObjectSample>; OBJECT_CAPACITY] {
    SOURCES.snapshot().map(|key| {
        let id = key?.id;
        if !game::is_active(id) { SOURCES.forget(id); return None; }
        let object = game::module_accessor(id);
        if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id { return None; }
        let sample = ObjectSample {
            id, kind: read!(fighter_kind, id), owner: read!(team_owner_id, object),
            status: read!(status_kind, object),
            position: [read!(pos_x, object), read!(pos_y, object), read!(pos_z, object)],
            velocity: [read!(speed_x, object, game::ALL_KINETIC_ENERGY_RESERVES),
                read!(speed_y, object, game::ALL_KINETIC_ENERGY_RESERVES)],
            active_attacks: (0..super::sampling::ATTACK_CAPACITY).fold(0u16, |mask, slot| {
                mask | (u16::from(read!(attack_active, object, slot, false)) << slot)
            }),
        };
        if !game::is_active(id) || game::module_accessor(id) != object
            || game::battle_object_id(object) != id
            || game::status_kind(object) != sample.status
            || game::fighter_kind(id) != sample.kind
            || game::team_owner_id(object) != sample.owner
            || !sample.position.iter().chain(sample.velocity.iter()).all(|v| v.is_finite()) {
            return None;
        }
        Some(sample)
    })
}
