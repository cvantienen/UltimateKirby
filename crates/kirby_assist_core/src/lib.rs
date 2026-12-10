//! Platform-independent assistance policy for Kirby Assist.
//!
//! The types in this crate are deliberately *logical*, not reverse-engineered
//! Switch controller structs. The implemented Switch adapter in `src/live.rs`
//! converts requests using `native_input`; examples use a pretend adapter.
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
pub mod fighters {
    pub mod auto_counter;
    pub mod fighter_data;
    pub mod fighter_kinds;
    pub mod fighter_profiles;
    pub mod fighter_tuning;
    pub mod game_and_watch;
    pub mod kirby;
    pub mod native_states;

    /// Read-only grounded Flame Choke release and contact timing.
    pub mod ganondorf;

    /// Native facing is ±1; anything else is an unreadable observation.
    pub(crate) fn valid_facing(facing: f32) -> bool {
        facing.is_finite() && facing.abs() >= 0.5
    }
}
#[path = "shared/input/live_input.rs"]
pub mod live_input;
#[path = "shared/input/manual_controls.rs"]
pub mod manual_controls;
/// Independent assistance policies and their decision helpers.
pub mod policies {
    #[path = "generic/assist.rs"]
    pub mod assist;
    #[path = "movement/auto_spacing.rs"]
    pub mod auto_spacing;
    #[path = "defense/autopilot_guard.rs"]
    pub mod autopilot_guard;
    #[path = "defense/defense_response.rs"]
    pub mod defense_response;
    #[path = "execution/grab_handoff.rs"]
    pub mod grab_handoff;
    #[path = "ledge/ledge_position.rs"]
    pub mod ledge_position;
    #[path = "ledge/ledge_trap.rs"]
    pub mod ledge_trap;
    #[path = "ledge/ledge_trump.rs"]
    pub mod ledge_trump;
    #[path = "execution/move_input.rs"]
    pub mod move_input;
    #[path = "defense/out_of_shield.rs"]
    pub mod out_of_shield;
    #[path = "movement/posture.rs"]
    pub mod posture;
    #[path = "reactions/reaction_rules.rs"]
    pub mod reaction_rules;
    #[path = "defense/spot_dodge.rs"]
    pub mod spot_dodge;
    #[path = "generic/tools.rs"]
    pub mod tools;
}
pub mod runtime;
pub mod sequence_config;
pub mod settings_menu;
/// Contracts and survival responses shared by every policy.
pub mod shared {
    pub mod controller;
    #[path = "input/native_input.rs"]
    pub mod native_input;
    pub mod observations;
    pub mod survival;
    pub mod timing;
}
