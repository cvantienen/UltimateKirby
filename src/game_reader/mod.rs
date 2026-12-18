//! Central latest-state sampling and native-read boundary. Fighter facts and
//! auxiliary queries are shared within one validated game-thread callback lease.
pub(crate) mod controller;
mod hid;
mod native;
pub(crate) mod queries;

pub(crate) use hid::selected_hid_buttons;
pub(crate) use kirby_assist_core::shared::native_input::controller_index;
pub(crate) use native::*;
pub(crate) use native::{fighter_kind as roster_fighter_kind, work_int as roster_work_int};
pub(crate) use queries::{fighter_attack_active, target_vulnerability,
    attack_active, copied_attack_geometry, attack_infliction_now, cancel_enabled, cancel_frame, check_button_on,
    check_dead_area, clatter_time, cliff_position, is_flag, joint_position,
    normal_hit_frame, param_float, passable_ground, ray_check, team_owner_id,
    transition_enabled,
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
mod frame_clock;
#[cfg(not(test))]
pub(crate) use frame_clock::init_counter;
mod objects;
pub(crate) use objects::remember as remember_battle_object;
pub mod recording;
mod recorder;
mod battle_capture;
pub(crate) mod controller_capture;
mod local_packets;
pub mod sampling;
#[cfg(test)]
pub use reader::counts;
pub use reader::latest;
pub use recorder::{status as recording_status, Status as RecordingStatus};
pub(crate) use reader::{complete, current, current_fighter, with_current, SampleLease};
pub(crate) use reader::{
    damage_percent, facing, hitstop_remaining, is_damage_stop, is_stop, motion_frame, motion_kind,
    motion_rate, motion_end_frame, pos_x, pos_y, pos_z, scale, previous_status, situation_kind, speed_x, speed_y, status_kind,
    team, work_float, work_int,
};
pub(crate) use reader::sample_mapper;
pub(crate) use recorder::{enabled as recording_enabled, local_packet, local_packet_dropped};
pub(crate) use local_packets::Packet as LocalPacket;
pub(crate) use recorder::install as install_recorder;

pub(crate) fn detail_stride() -> u64 {
    u64::from(crate::live::CONFIG.get().map_or(
        kirby_assist_core::live_input::DEFAULT_RECORDING_DETAIL_STRIDE,
        |config| config.battle_log_detail_stride,
    ))
}

pub(crate) use battle_capture::{packet_fence as recording_packet_fence, pulse as recording_pulse};

pub(crate) use reader::{fighter_kind, is_link};

/// Scene-presence status is acquisition, not an assistance snapshot lookup.
pub(crate) unsafe fn scene_status(object: *mut Object) -> i32 {
    native::status_kind(object)
}
