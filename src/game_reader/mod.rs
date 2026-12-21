//! Central latest-state sampling and native-read boundary. Fighter facts and
//! auxiliary queries are shared within one validated game-thread callback lease.
pub(crate) mod controller;
mod hid;
mod native;
mod memory;
mod volume_layout;
#[cfg(not(test))]
mod native_volumes;
pub(crate) mod queries;

pub(crate) use hid::selected_hid_buttons;
pub(crate) use kirby_assist_core::shared::native_input::controller_index;
pub(crate) use native::*;
pub(crate) use native::{fighter_kind as roster_fighter_kind, work_int as roster_work_int};
pub(crate) use queries::{fighter_attack_active, target_vulnerability,
    attack_active, copied_attack_geometry, attack_infliction_now, cancel_enabled, cancel_frame, check_button_on,
    check_dead_area, clatter_time, cliff_position, is_flag, joint_position,
    normal_hit_frame, param_float, passable_ground, ray_check, team_owner_id,
    search_active_part_count, transition_enabled,
};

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

mod reader;
pub(crate) use reader::Reader;
pub(crate) mod hurtboxes;
pub(crate) mod grabs;
#[cfg(not(test))]
pub(crate) fn init_collision_readers() {
    hurtboxes::init();
    grabs::init();
    native_volumes::init();
    items::init();
}
pub(crate) mod scene;
mod frame_clock;
#[cfg(not(test))]
pub(crate) fn auto_reflect_available() -> bool {
    // Both module guards require the supported executable. Every candidate
    // must additionally provide a readable, validated attack property copy.
    native_volumes::bucket_verified()
}
#[cfg(not(test))]
pub(crate) use frame_clock::init_counter;
#[cfg(not(test))]
pub(crate) mod items;
mod articles;
mod objects;
#[cfg(not(test))]
pub(crate) use objects::remember_attack;
pub mod recording;
mod recorder;
mod battle_capture;
pub(crate) mod controller_capture;
pub mod sampling;
#[cfg(test)]
pub use reader::counts;
pub use reader::latest;
pub use recorder::{status as recording_status, Status as RecordingStatus};
pub(crate) use reader::{complete, current_fighter, with_current, SampleLease};
pub(crate) use reader::{
    damage_percent, facing, hitstop_remaining, is_damage_stop, is_stop, motion_frame, motion_kind,
    motion_rate, motion_end_frame, pos_x, pos_y, pos_z, scale, previous_status, situation_kind, speed_x, speed_y, status_kind,
    team, work_float, work_int,
};
pub(crate) use reader::sample_mapper;
pub(crate) use recorder::{enabled as recording_enabled, local_packet, local_packet_dropped};
pub(crate) use recording::LocalPacket;
pub(crate) use recorder::install as install_recorder;

pub(crate) use recorder::configure_stream as configure_recording;

pub(crate) use battle_capture::{packet_fence as recording_packet_fence, pulse as recording_pulse};

pub(crate) use reader::{fighter_kind, is_link};

/// Scene-presence status is acquisition, not an assistance snapshot lookup.
pub(crate) unsafe fn scene_status(object: *mut Object) -> i32 {
    native::status_kind(object)
}
