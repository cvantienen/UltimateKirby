//! Central latest-state sampling and native-read boundary. Fighter facts and
//! auxiliary queries are shared within one validated game-thread callback lease.
mod articles;
mod battle_capture;
pub(crate) mod controller;
pub(crate) mod controller_capture;
mod frame_clock;
pub(crate) use game_reader_api::hid;
pub(crate) mod screens;
pub(crate) mod grabs;
pub(crate) mod hurtboxes;
#[cfg(not(test))]
pub(crate) mod items;
mod memory;
#[cfg(not(test))]
mod metadata;
mod native;
#[cfg(not(test))]
mod native_volumes;
mod objects;
pub(crate) mod queries;
mod reader;
mod recorder;
pub(crate) mod transport;
pub mod recording;
pub mod sampling;
pub(crate) mod scene;
mod volume_layout;

#[cfg(test)]
pub use reader::{counts, latest};

#[cfg(not(test))]
pub(crate) use frame_clock::init_counter;

pub(crate) fn verified_tick(tick: u32) -> bool {
    frame_clock::counter() == Some(tick)
}
pub(crate) fn verified_layout() -> bool {
    frame_clock::counter().is_some()
}
#[cfg(not(test))]
pub(crate) use memory::readable;

#[cfg(not(test))]
pub(crate) unsafe fn controller_index(accessor: *const u8) -> Option<i32> {
    if !verified_layout() { return None; }
    game_reader_api::input::controller_index(accessor as usize, memory::snapshot_reader())
}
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
    search_active_part_count, target_vulnerability, transition_enabled,
};
pub(crate) use reader::{
    complete, mapper_scene_current, current_fighter, damage_percent, facing, fighter_kind, hitstop_remaining, is_damage_stop,
    is_link, is_stop, motion_end_frame, motion_frame, motion_kind, motion_rate, pos_x, pos_y, pos_z,
    previous_status, sample_mapper, scale, situation_kind, speed_x, speed_y, status_kind, team,
    with_current, work_float, work_int, Reader, SampleLease,
};

pub(crate) use battle_capture::{packet_fence as recording_packet_fence, pulse as recording_pulse};
pub(crate) use recorder::{enabled as recording_enabled, local_packet, local_packet_dropped};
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

/// Scene-presence status is acquisition, not a leased snapshot lookup.
pub(crate) unsafe fn scene_status(object: *mut Object) -> i32 {
    native::status_kind(object)
}
