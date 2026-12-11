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
