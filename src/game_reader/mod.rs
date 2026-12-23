//! Central latest-state sampling and native-read boundary. Fighter facts and
//! auxiliary queries are shared within one validated game-thread callback lease.
mod articles;
mod battle_capture;
pub(crate) mod controller;
pub(crate) mod controller_capture;
mod frame_clock;
pub(crate) mod grabs;
mod hid;
pub(crate) mod hurtboxes;
#[cfg(not(test))]
pub(crate) mod items;
mod memory;
mod native;
#[cfg(not(test))]
mod native_volumes;
mod objects;
pub(crate) mod queries;
mod reader;
mod recorder;
pub mod recording;
pub mod sampling;
pub(crate) mod scene;
mod volume_layout;

#[cfg(test)]
pub use reader::counts;
pub use reader::latest;
pub use recorder::{status as recording_status, Status as RecordingStatus};

#[cfg(not(test))]
pub(crate) use frame_clock::init_counter;
pub(crate) use hid::selected_hid_buttons;
pub(crate) use kirby_assist_core::shared::native_input::controller_index;
#[cfg(not(test))]
pub(crate) use objects::remember_attack;

// Explicit imports below shadow raw getters with lease-aware reads. Roster
// discovery precedes the lease and needs the two native aliases instead.
pub(crate) use native::*;
pub(crate) use native::{fighter_kind as roster_fighter_kind, work_int as roster_work_int};
pub(crate) use queries::{
    attack_active, attack_infliction_now, cancel_enabled, cancel_frame, check_button_on,
    check_dead_area, clatter_time, cliff_position, copied_attack_geometry, fighter_attack_active,
    is_flag, joint_position, normal_hit_frame, param_float, passable_ground, ray_check,
    search_active_part_count, target_vulnerability, team_owner_id, transition_enabled,
};
pub(crate) use reader::{
    complete, current_fighter, damage_percent, facing, fighter_kind, hitstop_remaining, is_damage_stop,
    is_link, is_stop, motion_end_frame, motion_frame, motion_kind, motion_rate, pos_x, pos_y, pos_z,
    previous_status, sample_mapper, scale, situation_kind, speed_x, speed_y, status_kind, team,
    with_current, work_float, work_int, Reader, SampleLease,
};

pub(crate) use battle_capture::{packet_fence as recording_packet_fence, pulse as recording_pulse};
pub(crate) use recorder::{
    configure_stream as configure_recording, enabled as recording_enabled, install as install_recorder,
    local_packet, local_packet_dropped,
};
pub(crate) use recording::LocalPacket;

/// Copies the manager pointer at the already validated singleton slot.
/// # Safety
/// `slot` must be aligned and readable for one native pointer.
pub(crate) unsafe fn manager_pointer(slot: *const *mut Object) -> *mut Object {
    slot.read()
}

/// Borrows executable bytes for the existing startup signature check.
/// # Safety
/// `start..end` must describe readable executable memory with `end > start`.
pub(crate) unsafe fn executable_bytes<'a>(start: usize, end: usize) -> &'a [u8] {
    std::slice::from_raw_parts(start as *const u8, end - start)
}

#[cfg(not(test))]
pub(crate) fn init_collision_readers() {
    hurtboxes::init();
    grabs::init();
    native_volumes::init();
    items::init();
}

#[cfg(not(test))]
pub(crate) fn auto_reflect_available() -> bool {
    // Both module guards require the supported executable. Every candidate
    // must additionally provide a readable, validated attack property copy.
    native_volumes::bucket_verified()
}

/// Scene-presence status is acquisition, not an assistance snapshot lookup.
pub(crate) unsafe fn scene_status(object: *mut Object) -> i32 {
    native::status_kind(object)
}
