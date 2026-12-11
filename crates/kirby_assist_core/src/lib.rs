//! Platform-independent assistance policy for Kirby Assist.
//!
//! The types in this crate are deliberately *logical*, not reverse-engineered
//! Switch controller structs. The implemented Switch adapter in `src/live.rs`
//! converts requests using `native_input`; the host validator checks configuration.
//!
//! Canonical module paths expose responsibility directly; no legacy root aliases.
//!
//! Generic scenario tools use Scenario/ScenarioRule; the live ledge and
//! combat tools have dedicated state machines. Both need live detection and
//! input translation, plus checks for transitions and cancellation.
//! This crate can be tested on a computer without Skyline or a connected Switch.

// See docs/DEVELOPER_GUIDE.md for the architecture, execution flow, and module map.
//
// Follow canonical config, fighters, policies, runtime and shared module paths.

pub mod config;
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
