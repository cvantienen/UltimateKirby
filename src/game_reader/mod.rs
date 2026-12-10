//! Central baseline scheduling and native-read boundary. Baseline fields are shared
//! only within the current mapper callback; feature-specific queries stay live.
pub(crate) mod controller;
mod hid;
mod native;

pub(crate) use hid::selected_hid_buttons;
pub(crate) use kirby_assist_core::shared::native_input::controller_index;
pub(crate) use native::*;

/// Copies the manager pointer at the already validated singleton slot.
/// # Safety
/// `slot` must be aligned and readable for one native pointer.
pub(crate) unsafe fn manager_pointer(slot: *const *mut Object) -> *mut Object {
    slot.read()
}

/// Copies attack data before any further native call can invalidate its address.
/// # Safety
/// `data` must point to a live, aligned native attack record.
pub(crate) unsafe fn copy_attack_geometry(data: *const AttackGeometry) -> AttackGeometry {
    data.read()
}

/// Borrows executable bytes for the existing startup signature check.
/// # Safety
/// `start..end` must describe readable executable memory with `end > start`.
pub(crate) unsafe fn executable_bytes<'a>(start: usize, end: usize) -> &'a [u8] {
    std::slice::from_raw_parts(start as *const u8, end - start)
}

mod baseline;
mod cached;
mod coordinator;
pub(crate) mod sampling;
pub(crate) use cached::{complete, counts, current, SampleLease};
pub(crate) use cached::{
    damage_percent, facing, hitstop_remaining, is_damage_stop, is_stop, motion_frame, motion_kind,
    motion_rate, pos_x, pos_y, previous_status, situation_kind, speed_x, speed_y, status_kind,
    team, work_float, work_int,
};
pub(crate) use coordinator::{latest, metrics, sample_mapper};

pub(crate) use cached::{fighter_kind, is_link};

/// Scene-presence status is acquisition, not an assistance snapshot lookup.
pub(crate) unsafe fn scene_status(object: *mut Object) -> i32 {
    native::status_kind(object)
}
