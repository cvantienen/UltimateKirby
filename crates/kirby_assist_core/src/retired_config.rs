//! Rejected saved configuration names; this module never dispatches gameplay.

pub(crate) fn setting(key: &str) -> bool {
    matches!(
        key,
        "kirby_auto_duck"
            | "auto_turn_tilit_active"
            | "tech_debug"
            | "combo_enabled"
            | "combo_starter"
            | "combo_max_start_percent"
            | "combo_grab_range"
            | "combo_fair_range"
            | "mash_interval_frames"
            | "alternate_mash"
            | "mash_buttons_per_frame"
            | "dpad_b_reverse"
            | "dpad_slide"
            | "r3_turbo"
            | "l3_turbo"
            | "dpad_turbo"
            | "ledge_nair_hit_lead_frames"
            | "ledge_stone_hit_lead_frames"
            | "ledge_stone_startup_frames"
            | "ledge_drop_request_timeout_frames"
            | "ledge_roll_hit_window_frames"
            | "ledge_grab_buffer_frames"
            | "ledge_getup_attack"
            | "ledge_tilt_range"
            | "ledge_grab_range"
            | "ledge_roll_dash_range"
            | "ledge_roll_smash_range"
            | "ledge_roll_distance"
            | "ledge_throw_outward"
            | "ledge_jump_response"
            | "ledge_fair_range"
            | "ledge_fair_vertical_range"
            | "ledge_fair_delay_frames"
            | "ledge_fair_lead_frames"
            | "ledge_fair_jump_squat_buffer"
            | "ledge_fair_buffer_frame"
            | "ledge_anti_air_range"
            | "ledge_anti_air_height"
            | "turbo_phase_frames"
    )
}

pub(crate) fn fighter_setting(key: &str) -> bool {
    matches!(
        key,
        "auto_defense_lead_frames"
            | "auto_spacing_ground_move"
            | "auto_spacing_ground_startup"
            | "auto_spacing_ground_active_frames"
            | "auto_spacing_ground_reach"
            | "auto_spacing_ground_height"
            | "auto_spacing_ground_commitment"
            | "auto_spacing_aerial_move"
            | "auto_spacing_aerial_startup"
            | "auto_spacing_aerial_active_frames"
            | "auto_spacing_aerial_reach"
            | "auto_spacing_aerial_height"
            | "auto_spacing_aerial_commitment"
            | "auto_spacing_ground_speed"
            | "auto_spacing_maximum_drift"
            | "auto_spacing_minimum_drift"
            | "auto_spacing_ground_braking"
            | "auto_spacing_air_braking"
            | "auto_spacing_braking_distance"
    )
}

pub(crate) fn builtin(value: &str) -> bool {
    matches!(
        value,
        "short_hop"
            | "auto_defense_hold"
            | "auto_defense_toggle"
            | "auto_spacing"
            | "auto_spacing_toggle"
    )
}

pub(crate) fn button_header(line: &str) -> bool {
    let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return false;
    };
    let mut parts = header.split('.');
    let fighter = parts.next().unwrap_or("").trim();
    let slot = parts.next().unwrap_or("").trim();
    if ["l", "r", "zl", "zr", "lz", "rz"]
        .iter()
        .any(|s| slot.eq_ignore_ascii_case(s))
    {
        return true;
    }
    fighter.eq_ignore_ascii_case("universal")
        && [
            "x", "y", "button_x", "button_y", "button-x", "button-y", "button x", "button y",
        ]
        .iter()
        .any(|s| slot.eq_ignore_ascii_case(s))
}

pub(crate) fn error(line: usize, name: &str) -> String {
    format!("line {line}: retired configuration {name}; remove it or migrate to a supported fighter-specific recipe")
}
