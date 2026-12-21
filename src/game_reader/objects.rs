//! Independent attack-observed weapon identities and indexed active items.
use super::{native as game, sampling::ObjectSample};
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
    COMMANDS.with(|slot| slot.borrow_mut().clear());
}

pub unsafe fn collect(objects: &mut Vec<ObjectSample>) {
    objects.clear();
    objects.extend(SOURCES.iter().filter_map(|key| {
        let id = key.id;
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
    }));
}

/// ATTACK is a script invocation, not a hit. Preserve order between successful
/// captures, with a separate source tick and age for each invocation.
#[derive(Clone, Copy)]
pub(crate) struct Command {
    pub generation: u64,
    pub id: u32,
    pub tick: Option<u32>,
    pub time: std::time::Instant,
    pub dead_range: Option<[f32; 4]>,
}

thread_local! {
    static COMMANDS: std::cell::RefCell<Vec<Command>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(not(test))]
pub(crate) unsafe fn remember_attack(object: *mut game::Object, lua_state: u64) {
    if !game::object_pointer_aligned(object) { return; }
    let id = game::battle_object_id(object);
    if !matches!(id >> 28, 0 | 1 | 4) || !game::is_active(id) || game::module_accessor(id) != object {
        return;
    }
    if id >> 28 != 0 { SOURCES.remember(id); }
    let Some((generation, _)) = super::battle_capture::packet_fence() else { return };
    let tick = super::frame_clock::counter();
    let time = std::time::Instant::now();
    // This callback owns a live lua_State. Never cache or synthesize one.
    let dead_range = if lua_state != 0 {
        let r = game::camera_dead_range(lua_state);
        let components = [r.x, r.y, r.z, r.w];
        (components.iter().all(|v| v.is_finite()) && components != [0.; 4]).then_some(components)
    } else {
        None
    };
    if super::battle_capture::packet_fence() != Some((generation, 0)) { return; }
    push_command(Command { generation, id, tick, time, dead_range });
}

pub(crate) fn push_command(command: Command) {
    COMMANDS.with(|slot| {
        let mut commands = slot.borrow_mut();
        if commands.first().is_some_and(|first| first.generation != command.generation) {
            commands.clear();
        }
        commands.push(command);
    });
}

// The visitor only copies scalar observations. No native call while borrowed.
pub(super) fn drain_commands(generation: u64, mut visit: impl FnMut(Command)) {
    COMMANDS.with(|slot| {
        for command in slot.borrow_mut().drain(..) {
            if command.generation == generation { visit(command); }
        }
    });
}
