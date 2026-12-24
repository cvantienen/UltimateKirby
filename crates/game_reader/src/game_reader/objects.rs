//! Independent attack-observed weapon identities and indexed active items.
use super::{native as game, reader::read, sampling::ObjectSample};
use std::cell::{Cell, RefCell};

pub(super) const SOURCE_LIMIT: usize = 1024;
const COMMAND_LIMIT: usize = 256;
thread_local! {
    static SOURCES: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static COMMANDS: RefCell<Vec<Command>> = const { RefCell::new(Vec::new()) };
    static DROPPED: Cell<u32> = const { Cell::new(0) };
}

fn remember_source(id: u32) {
    SOURCES.with(|slot| {
        let mut ids = slot.borrow_mut();
        if ids.contains(&id) { return; }
        if ids.len() < SOURCE_LIMIT {
            ids.push(id);
        } else {
            DROPPED.set(DROPPED.get().saturating_add(1));
        }
    });
}

pub(super) fn take_dropped() -> u32 { DROPPED.take() }

/// Caller has already checked activity for this ID.
unsafe fn checked_accessor(id: u32) -> Option<*mut game::Object> {
    let object = game::module_accessor(id);
    (game::object_pointer_aligned(object) && game::battle_object_id(object) == id).then_some(object)
}

pub(super) unsafe fn accessor(id: u32) -> Option<*mut game::Object> {
    if !game::is_active(id) { return None; }
    checked_accessor(id)
}

pub(super) unsafe fn still_current(id: u32, object: *mut game::Object) -> bool {
    game::is_active(id) && game::module_accessor(id) == object && game::battle_object_id(object) == id
}

pub(super) unsafe fn attack_mask(object: *mut game::Object) -> u16 {
    (0..super::sampling::ATTACK_CAPACITY).fold(0, |mask, slot| {
        mask | (u16::from(read!(attack_active, object, slot, false)) << slot)
    })
}

pub(super) unsafe fn velocity(object: *mut game::Object) -> [f32; 2] {
    [
        read!(speed_x, object, game::ALL_KINETIC_ENERGY_RESERVES),
        read!(speed_y, object, game::ALL_KINETIC_ENERGY_RESERVES),
    ]
}

#[cfg(not(test))]
pub(super) unsafe fn remember_id(id: u32) {
    if game::is_active(id) { remember(game::module_accessor(id)); }
}

pub unsafe fn remember(object: *mut game::Object) {
    if !game::object_pointer_aligned(object) { return; }
    let id = game::battle_object_id(object);
    if matches!(id >> 28, 1 | 4) && game::is_active(id) && game::module_accessor(id) == object {
        remember_source(id);
    }
}

pub fn clear() {
    SOURCES.with(|slot| slot.borrow_mut().clear());
    DROPPED.set(0);
    COMMANDS.with(|slot| slot.borrow_mut().clear());
}

pub unsafe fn collect(objects: &mut Vec<ObjectSample>) {
    objects.clear();
    // Release the borrow before native calls, which can re-enter ATTACK.
    let count = SOURCES.with(|slot| slot.borrow().len());
    objects.extend((0..count).filter_map(|index| {
        let id = SOURCES.with(|slot| slot.borrow().get(index).copied())?;
        if !game::is_active(id) {
            SOURCES.with(|slot| {
                if let Some(entry) = slot.borrow_mut().get_mut(index).filter(|key| **key == id) {
                    *entry = u32::MAX;
                }
            });
            return None;
        }
        let object = checked_accessor(id)?;
        let sample = ObjectSample {
            id, kind: read!(fighter_kind, id), owner: read!(team_owner_id, object),
            status: read!(status_kind, object),
            position: [read!(pos_x, object), read!(pos_y, object), read!(pos_z, object)],
            velocity: velocity(object),
            active_attacks: attack_mask(object),
        };
        if !still_current(id, object)
            || game::status_kind(object) != sample.status
            || game::fighter_kind(id) != sample.kind
            || game::team_owner_id(object) != sample.owner
            || !sample.position.iter().chain(sample.velocity.iter()).all(|v| v.is_finite()) {
            return None;
        }
        Some(sample)
    }));
    SOURCES.with(|slot| slot.borrow_mut().retain(|&id| id != u32::MAX));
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

#[cfg(not(test))]
pub(crate) unsafe fn remember_attack(object: *mut game::Object, lua_state: u64) {
    if !game::object_pointer_aligned(object) { return; }
    let id = game::battle_object_id(object);
    if !matches!(id >> 28, 0 | 1 | 4) || !game::is_active(id) || game::module_accessor(id) != object {
        return;
    }
    let Some(fence @ (generation, _)) = super::battle_capture::packet_fence() else { return };
    if id >> 28 != 0 { remember_source(id); }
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
    if super::battle_capture::packet_fence() != Some(fence) { return; }
    push_command(Command { generation, id, tick, time, dead_range });
}

pub(crate) fn push_command(command: Command) {
    COMMANDS.with(|slot| {
        let mut commands = slot.borrow_mut();
        if commands.first().is_some_and(|first| first.generation != command.generation) {
            commands.clear();
        }
        if commands.len() < COMMAND_LIMIT {
            commands.push(command);
        } else {
            DROPPED.set(DROPPED.get().saturating_add(1));
        }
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
