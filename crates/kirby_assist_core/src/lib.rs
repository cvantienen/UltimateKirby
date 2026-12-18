//! Platform-independent assistance policy for Kirby Assist.
//!
//! The types in this crate are deliberately *logical*, not reverse-engineered
//! Switch controller structs. The implemented Switch adapter in `src/live.rs`
//! converts requests using `native_input`; the host validator checks configuration.
//!
//! Canonical module paths expose responsibility directly; no legacy root aliases.
//!
//! Assistance tools use focused state machines driven by copied observations.
//! The live adapter supplies detection and controller translation, with explicit
//! transition, cancellation, and native-delivery checks.
//! This crate can be tested on a computer without Skyline or a connected Switch.

pub mod config;
pub mod central_config;
/// Fighter reference facts, profiles, native state tables and fighter-specific policies.
pub mod fighters;
#[path = "shared/input/live_input.rs"]
pub mod live_input;
#[path = "shared/input/manual_controls.rs"]
pub mod manual_controls;
/// Independent assistance policies and their decision helpers.
pub mod policies;
pub mod runtime;
pub mod sequence_config;
pub mod settings_menu;
/// Contracts and survival responses shared by every policy.
pub mod shared;

/// Wire identifiers shared with the offline recording decoder.
pub mod recording_schema {
    include!(concat!(env!("OUT_DIR"), "/recording_schema.rs"));

    impl Query {
        pub fn value_type(self) -> u8 {
            TYPES[self as usize]
        }
    }

    pub fn query_value_type(id: u16) -> Option<u8> {
        TYPES.get(usize::from(id)).copied().filter(|&kind| kind != 0)
    }
}
