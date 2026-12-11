//! Independent, bounded attack-observed weapon/item identities; not full enumeration.
use super::{native as game, sampling::ObjectSample};
use kirby_assist_core::fighters::game_and_watch::Sources;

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

pub fn clear() { SOURCES.clear(); }

pub unsafe fn collect() -> [Option<ObjectSample>; 32] {
    SOURCES.snapshot().map(|key| {
        let id = key?.id;
        if !game::is_active(id) { SOURCES.forget(id); return None; }
        let object = game::module_accessor(id);
        if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id { return None; }
        let sample = ObjectSample {
            id, kind: game::fighter_kind(id), owner: game::team_owner_id(object),
            status: game::status_kind(object),
            position: [game::pos_x(object), game::pos_y(object), game::pos_z(object)],
            velocity: [game::speed_x(object, game::ALL_KINETIC_ENERGY_RESERVES),
                game::speed_y(object, game::ALL_KINETIC_ENERGY_RESERVES)],
            active_attacks: (0..16).fold(0u16, |mask, slot| {
                mask | (u16::from(game::attack_active(object, slot, false)) << slot)
            }),
        };
        if !game::is_active(id) || game::module_accessor(id) != object
            || game::battle_object_id(object) != id
            || !sample.position.iter().chain(sample.velocity.iter()).all(|v| v.is_finite()) {
            return None;
        }
        Some(sample)
    })
}
