//! Stable menu and file schema for per-fighter input-policy overrides.
//!
//! The index order is shared by saved configuration, menu rendering, and
//! runtime policy values. Keep each key, label, and hint at the same index.
// Keep persisted keys, menu labels and help text in the same stable order.
macro_rules! fields {
    ($($key:literal => ($label:literal, $hint:literal)),* $(,)?) => {
        pub const COUNT: usize = [$($key),*].len();
        pub const KEYS: [&str; COUNT] = [$($key),*];
        pub const LABELS: [&str; COUNT] = [$($label),*];
        pub const HINTS: [&str; COUNT] = [$($hint),*];
    };
}
fields! {
    "grab_range" => ("Grab reach estimate",
        "Estimated grab reach in game units for recipes and chase helpers. Increase to attempt grabs farther away; decrease to require closer contact. Saved attacker estimates also affect grab warnings. Never extends native hitboxes."),
    "stand_distance" => ("Auto Walk: ledge stop distance (units)",
        "Minimum clearance from the observed ledge for manual Auto Walk movement. This does not position you automatically or change recipe inputs."),
    "grab_dodge_default" => ("Grab avoidance at startup",
        "ON starts grab avoidance and its Auto react follow-up enabled when settings load; OFF starts them disabled. Configure the response under Auto react. Suppressed while auto spacing runs; does not change native dodge timing."),
    "out_of_shield_default" => ("Automatic grabs at startup",
        "ON starts automatic grabs and shield backup enabled when settings load; OFF starts them disabled. Configure their distances/actions under Auto react. Suppressed while auto spacing runs."),
    "grab_dodge_lookahead" => ("Grab dodge forecast frames",
        "Frames ahead to forecast ordinary grab contact (1-8). Default 6; larger forecasts can dodge earlier, not guarantee success."),
    "shield_warning_x" => ("Shield: horizontal warning gap (units)",
        "Horizontal opponent-gap warning limit in game units for verified incoming attacks. Increase to consider farther threats; decrease for close threats only. Does not define your attack reach."),
    "shield_warning_y" => ("Shield: vertical warning gap (units)",
        "Vertical opponent-gap warning limit in game units. Increase to consider attacks across larger height differences; decrease for similar heights only."),
    "shield_body_half_width" => ("Shield: body half-width",
        "Estimated body half-width in game units for incoming hitbox tests. Increase for more cautious shielding; decrease for tighter collision estimates. Does not change your hurtbox."),
    "shield_body_height" => ("Shield: body height",
        "Estimated standing body height above your root in game units. Increase to consider higher incoming hits; decrease for a shorter estimate. Does not change your hurtbox."),
    "shield_body_half_depth" => ("Shield: body half-depth",
        "Estimated body half-depth in game units for shield prediction. Increase to include more off-plane threats; decrease to reject them sooner. Does not change native geometry."),
    "shield_forecast" => ("Shield: forecast frames",
        "Game frames ahead to predict approach, attack startup and active hits. Increase to shield earlier; decrease to react closer to contact. Longer prediction can be less accurate."),
    "shield_hold" => ("Shield: release-tail frames",
        "Extra game frames to keep defensive shield held after a threat warning ends. Increase for a longer safety tail; decrease to release sooner. New grab threats clear the old tail."),
    "grab_dodge_padding" => ("Grab dodge: body padding",
        "Extra horizontal body allowance in game units added to the opponent's grab reach. Increase to dodge more cautiously; decrease for closer predictions. Does not extend grabs."),
    "grab_dodge_height" => ("Grab dodge: height tolerance",
        "Maximum vertical root gap in game units for predicted grabs. Increase to consider wider height differences; decrease to ignore grabs from different heights."),
    "tech_half_width" => ("Tech probes: half-width",
        "Horizontal collision-probe offset from your root in game units. Increase to check a wider body; decrease for narrower checks. Never changes native tech eligibility."),
    "tech_floor_origin" => ("Tech probes: floor origin Y",
        "Floor-probe starting height above your root in game units. Increase to start farther above the floor; decrease to start closer. Affects predicted collision timing, not native tech windows."),
    "tech_wall_low" => ("Tech probes: low wall Y",
        "Lowest wall-probe height above your root in game units. Increase to test higher wall contact; decrease to test lower contact."),
    "tech_wall_mid" => ("Tech probes: middle wall Y",
        "Middle wall-probe height above your root in game units. Increase/decrease to shift the middle wall-contact sample up/down."),
    "tech_wall_high" => ("Tech probes: high wall Y",
        "Highest wall-probe height above your root in game units. Increase to detect higher wall contact; decrease for lower contact."),
    "tech_ceiling_origin" => ("Tech probes: ceiling origin Y",
        "Ceiling-probe starting height above your root in game units. Increase to start nearer overhead surfaces; decrease to start lower."),
    "tech_floor_padding" => ("Tech probes: floor extra reach",
        "Extra downward floor-probe reach in game units. Increase to detect floor contacts farther below; decrease for tighter contact prediction. Does not allow techs outside native eligibility."),
    "tech_ceiling_padding" => ("Tech probes: ceiling extra reach",
        "Extra upward ceiling-probe reach in game units. Increase to detect ceilings farther above; decrease for tighter contact prediction. Does not extend native tech windows."),
    "crouch_range" => ("Kirby crouch: horizontal opponent gap (units)",
        "Horizontal opponent-gap limit in game units for Kirby automatic crouch. Increase to crouch around farther opponents; decrease for closer opponents only."),
    "crouch_height" => ("Kirby crouch: vertical opponent gap (units)",
        "Vertical opponent-gap limit in game units for Kirby automatic crouch. Increase to include larger height differences; decrease for similar heights."),
    "shield_scan_x" => ("Shield: horizontal scan limit (units)",
        "Horizontal gap limit in game units for estimated startup/recovery warnings. Increase to watch farther opponents; decrease for close threats. Active hitboxes are checked separately."),
    "shield_scan_y" => ("Shield: vertical scan limit (units)",
        "Vertical gap limit in game units for estimated startup/recovery warnings. Increase to watch opponents at different heights; decrease for similar heights. Active hitboxes are checked separately."),
    "auto_grab_close_range" => ("Automatic grab: shielded range",
        "Standing-grab distance limit in game units while you shield. Increase for farther grab attempts; decrease to wait until closer. Requires a vulnerable grabbable opponent in front; does not dash out of shield."),
    "reflect_default" => ("Auto-reflect at startup",
        "ON enables this fighter's supported projectile reflection/absorption helper; OFF disables it. Unsupported fighters do not receive a reflector. Suppressed while auto spacing runs."),
    "reflect_startup" => ("Reflect: startup frames",
        "Game frames until the reflector/absorber becomes active. Increase to request earlier before projectile contact; decrease only if real startup is faster. Game & Watch remains at least six native frames."),
    "reflect_margin" => ("Reflect: early margin",
        "Extra game frames of early warning beyond predicted contact and native startup. Increase to begin reflection earlier; decrease to react later. No extra waiting action is inserted."),
    "reflect_max_hold" => ("Reflect: maximum hold frames",
        "Maximum game frames to hold one confirmed reflector. Increase for a longer hold; decrease to release sooner. Missing threats, capture and interruptions can release earlier."),
    "reflect_half_width" => ("Reflect: body half-width",
        "Estimated body half-width in game units for projectile prediction. Increase for more cautious defense; decrease for tighter collision estimates. Does not change your hurtbox."),
    "reflect_height" => ("Reflect: body height",
        "Estimated body height above your root in game units for projectile prediction. Increase to include higher projectiles; decrease for a shorter estimate."),
    "reflect_half_depth" => ("Reflect: body half-depth",
        "Estimated body half-depth in game units for projectile prediction. Increase to include more off-plane projectiles; decrease to reject them sooner. Does not change native geometry."),
    "tilt_turn_down" => ("Tilt face: down",
        "ON aims recognized manual down tilts toward the tracked opponent; OFF keeps your direction. C-stick correction requires auto_turn_tilts_c_stick_tilt_mapping. Full A-stick flicks remain physical until a tilt is confirmed. No startup or physics changes."),
    "tilt_turn_forward" => ("Tilt face: forward",
        "ON aims recognized manual forward tilts toward the tracked opponent; OFF keeps your direction. C-stick correction requires auto_turn_tilts_c_stick_tilt_mapping. Ambiguous A-stick smash flicks remain physical. No reach or startup changes."),
    "tilt_turn_up" => ("Tilt face: up",
        "ON aims recognized manual up tilts toward the tracked opponent; OFF keeps your direction. C-stick correction requires auto_turn_tilts_c_stick_tilt_mapping. Ambiguous A-stick smash flicks remain physical. No reach or startup changes."),
    "counter_startup" => ("Counter: startup frames",
        "Estimated frames before the native counter becomes active. Increase to request earlier; decrease only if native startup is actually faster. This never changes the move's real startup."),
    "counter_margin" => ("Counter: early margin",
        "Extra forecast frames before predicted incoming attack/projectile contact. Increase for earlier reactions; decrease to react later. Does not enable counters without a detected threat."),
    "counter_half_width" => ("Counter: body half-width",
        "Estimated body half-width in game units for counter threat tests. Increase for more cautious counter requests; decrease for tighter collision estimates. Does not change your hurtbox."),
    "counter_height" => ("Counter: body height",
        "Estimated body height above your root in game units for counter threat tests. Increase to include higher hits; decrease for a shorter estimate."),
    "counter_half_depth" => ("Counter: body half-depth",
        "Estimated body half-depth in game units for counter threat tests. Increase to include more off-plane hits; decrease to reject them sooner. Does not change native geometry."),
    "auto_spacing_minimum_distance" => ("Spacing: minimum retreat gap (units)",
        "Retreat when the opponent is too close or closing into this gap. Ready in-range attacks may repeat after mapped release and native recovery; aerial attacks drift away immediately. Root-gap estimates cannot guarantee avoidance of enemy attacks."),
    "auto_di_default" => ("Auto DI (experimental)",
        "Experimental input-only DI with observed blast bounds; not terrain-aware or guaranteed survival. Default OFF."),
    "auto_sdi_default" => ("Auto SDI (experimental)",
        "Experimental input-only SDI with observed blast bounds and attacker direction. Default OFF."),
    "auto_spacing_engagement_range" => ("Spacing: estimated attack reach (units)",
        "Estimated projected root-gap coverage along the selected attack axis, not native hitbox reach. Larger values can cause whiffs; zero disables automatic attacks. The perpendicular coverage limit must also match. Native startup and readiness remain required."),
    "counter_aim_after_activation" => ("Counter: aim after activation",
        "Lucina only: aim toward the tracked attacker after native counter stance starts, stopping before retaliation. Controller input only; native turnaround is not guaranteed."),
    "auto_spacing_ground_retreat_stick" => ("Spacing: max ground retreat stick %",
        "Direct horizontal stick percentage away from the enemy during ground retreat. Zero is neutral; 50% is half stick; 100% is full stick and permits running. No walking curve or speed cap; native physics are unchanged."),
    "auto_spacing_air_retreat_stick" => ("Spacing: max air retreat stick %",
        "Direct horizontal drift percentage away from the enemy, including the first aerial-attack report. Zero is neutral; 100% requests full drift. Native acceleration, momentum and aerial selection remain unchanged."),
    "auto_spacing_engagement_height" => ("Spacing: estimated cross-axis coverage (units)",
        "Estimated root-gap coverage perpendicular to the attack axis: vertical for horizontal attacks, horizontal for up/down aerials and up tilt. This is not native hitbox geometry. Also limits vertical proximity for retreat forecasts."),
    "auto_walk_default" => ("Auto Walk at startup",
        "Enable the movement-only manual stick cap in held ledge and spacing modes. Attack and recipe inputs are untouched."),
    "auto_walk_ledge_percent" => ("Auto Walk: ledge stick cap %",
        "Maximum manual horizontal stick magnitude in held ledge mode. 0 is neutral; 100 preserves full physical movement."),
    "auto_walk_spacing_percent" => ("Auto Walk: spacing stick cap %",
        "Maximum manual horizontal stick magnitude in held spacing mode. 0 is neutral; 100 preserves full physical movement."),
}

pub const GRAB_RANGE: usize = 0;
pub const STAND_DISTANCE: usize = 1;
pub const GRAB_DODGE_DEFAULT: usize = 2;
pub const OUT_OF_SHIELD_DEFAULT: usize = 3;
pub const GRAB_DODGE_LOOKAHEAD: usize = 4;
pub const SHIELD_WARNING_X: usize = 5;
pub const SHIELD_WARNING_Y: usize = 6;
pub const SHIELD_BODY_HALF_WIDTH: usize = 7;
pub const SHIELD_BODY_HEIGHT: usize = 8;
pub const SHIELD_BODY_HALF_DEPTH: usize = 9;
pub const SHIELD_FORECAST: usize = 10;
pub const SHIELD_HOLD: usize = 11;
pub const GRAB_DODGE_PADDING: usize = 12;
pub const GRAB_DODGE_HEIGHT: usize = 13;
pub const TECH_HALF_WIDTH: usize = 14;
pub const TECH_FLOOR_ORIGIN: usize = 15;
pub const TECH_WALL_LOW: usize = 16;
pub const TECH_WALL_MID: usize = 17;
pub const TECH_WALL_HIGH: usize = 18;
pub const TECH_CEILING_ORIGIN: usize = 19;
pub const TECH_FLOOR_PADDING: usize = 20;
pub const TECH_CEILING_PADDING: usize = 21;
pub const CROUCH_RANGE: usize = 22;
pub const CROUCH_HEIGHT: usize = 23;
pub const SHIELD_SCAN_X: usize = 24;
pub const SHIELD_SCAN_Y: usize = 25;
pub const AUTO_GRAB_CLOSE: usize = 26;
pub const REFLECT_DEFAULT: usize = 27;
pub const REFLECT_STARTUP: usize = 28;
pub const REFLECT_MARGIN: usize = 29;
pub const REFLECT_MAX_HOLD: usize = 30;
pub const REFLECT_HALF_WIDTH: usize = 31;
pub const REFLECT_HEIGHT: usize = 32;
pub const REFLECT_HALF_DEPTH: usize = 33;
pub const TILT_TURN_DOWN: usize = 34;
pub const TILT_TURN_FORWARD: usize = 35;
pub const TILT_TURN_UP: usize = 36;
pub const COUNTER_STARTUP: usize = 37;
pub const COUNTER_MARGIN: usize = 38;
pub const COUNTER_HALF_WIDTH: usize = 39;
pub const COUNTER_HEIGHT: usize = 40;
pub const COUNTER_HALF_DEPTH: usize = 41;
pub const AUTO_SPACING_MINIMUM_DISTANCE: usize = 42;
pub const AUTO_DI_DEFAULT: usize = 43;
pub const AUTO_SDI_DEFAULT: usize = 44;
pub const AUTO_SPACING_ENGAGEMENT_RANGE: usize = 45;
pub const COUNTER_AIM_AFTER_ACTIVATION: usize = 46;
pub const AUTO_SPACING_GROUND_RETREAT_STICK: usize = 47;
pub const AUTO_SPACING_AIR_RETREAT_STICK: usize = 48;
pub const AUTO_SPACING_ENGAGEMENT_HEIGHT: usize = 49;
pub const AUTO_WALK_DEFAULT: usize = 50;
pub const AUTO_WALK_LEDGE_PERCENT: usize = 51;
pub const AUTO_WALK_SPACING_PERCENT: usize = 52;
