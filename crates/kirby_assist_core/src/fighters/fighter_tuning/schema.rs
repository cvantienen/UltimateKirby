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
    "walk_strength" => ("Walking stick %",
        "Manual ledge-walking stick scale, not a physics speed change. Larger values give stronger movement; smaller values give gentler movement. The existing curve is slightly lower at partial stick and 50% at full stick. Recipes keep their own strengths; auto spacing uses its separate ground cap."),
    "grab_range" => ("Grab reach estimate",
        "Estimated grab reach in game units for recipes and chase helpers. Increase to attempt grabs farther away; decrease to require closer contact. Saved attacker estimates also affect grab warnings. Never extends native hitboxes."),
    "horizontal_range" => ("Ledge target: horizontal search limit (units)",
        "Horizontal opponent-search limit in game units with range limits ON. Increase to find farther opponents; decrease to require closer opponents."),
    "vertical_range" => ("Ledge target: vertical search limit (units)",
        "Vertical opponent-search limit in game units with range limits ON. Increase to find opponents on higher/lower platforms; decrease to require similar heights."),
    "follow_range" => ("Ledge target: horizontal tracking limit (units)",
        "Horizontal tracking limit after selecting an opponent, in game units with range limits ON. Increase to keep a farther target; decrease to release it sooner."),
    "follow_vertical_range" => ("Ledge target: vertical tracking limit (units)",
        "Vertical tracking limit after selecting an opponent, in game units with range limits ON. Increase to tolerate height separation; decrease to release the target sooner."),
    "stand_distance" => ("Ledge stand distance",
        "Ledge-mode stop distance from the tracked ledge in game units; also the automatic stance offset. Increase to stand farther inward; decrease to stand nearer the edge. Does not change auto-spacing's opponent gap."),
    "move_strength" => ("Auto-position stick %",
        "Controller stick strength for automatic ledge positioning. Increase to move faster; decrease for gentler positioning. Does not alter native speed or recipe movement."),
    "manual_spacing" => ("Manual walking cap",
        "ON limits manual walking while L is held in ledge mode. OFF leaves that movement uncapped. This is separate from auto-spacing's ground stick cap."),
    "auto_position" => ("Auto ledge stance",
        "ON positions you at the configured ledge stance when manual walking cap is OFF and acquire/follow limits are ON. OFF leaves positioning manual. Recipes keep their own movement."),
    "use_range_limits" => ("Use acquire/follow limits",
        "ON uses the four horizontal/vertical search and tracking limits above. OFF tracks without those distance cutoffs; it does not extend attack reach."),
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
    "punish_down_reach" => ("Legacy punish: down-smash reach",
        "Root-based reach for legacy spot-punish and legacy roll down-smash; recipes retain their own ranges."),
    "punish_forward_reach" => ("Legacy punish: forward-smash reach",
        "Root-based forward-smash reach for legacy automatic punish selection."),
    "punish_height" => ("Legacy punish: height tolerance",
        "Vertical root gap used by the legacy spot-dodge punish."),
    "roll_smash_height" => ("Legacy roll: smash height",
        "Height tolerance for the Kirby/Yoshi legacy roll smash reader."),
    "roll_smash_watch" => ("Legacy roll: smash watch distance",
        "Maximum root distance for watching legacy roll-smash opportunities."),
    "roll_grab_height" => ("Legacy roll: grab height",
        "Height tolerance for the Kirby/Yoshi legacy roll grab reader."),
    "roll_grab_watch" => ("Legacy roll: grab watch distance",
        "Maximum root distance for watching legacy roll-grab opportunities."),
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
    "auto_grab_dash_range" => ("Automatic grab: approach range",
        "Approach-grab distance limit in game units when not shielding. Increase for farther attempts; decrease for closer ones. Uses one full-stick approach pulse then grab against a shielding opponent, never a dash out of shield."),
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
    "counter_default" => ("Auto-counter at startup",
        "Enable the configured counter adapter for supported fighters only (currently Lucina). Default activation is hold Y; normal Y jump is suppressed during that hold. A detected incoming threat is still required."),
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
    "auto_spacing_minimum_distance" => ("Spacing: retreat below this gap (units)",
        "Attack ready targets inside the attack range, then retreat until clear before rearming. This sets the minimum horizontal retreat gap. Unsafe incoming threats retain shield and defensive-grab fallback."),
    "auto_spacing_ground_move" => ("Spacing: ground attack selection (0-4)",
        "Retired attack selector retained for saved-file compatibility; ignored and hidden. Native readiness and target direction select attacks."),
    "auto_spacing_ground_startup" => ("Ground attack: first hit frame",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_ground_active_frames" => ("Ground attack: active hit duration (frames)",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_ground_reach" => ("Ground attack: predicted horizontal reach (units)",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_ground_height" => ("Ground attack: vertical tolerance (units)",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_ground_commitment" => ("Spacing ground: commitment frames",
        "Retired attack commitment retained for saved-file compatibility; ignored and hidden."),
    "auto_spacing_aerial_move" => ("Spacing: aerial attack selection (0-5)",
        "Retired attack selector retained for saved-file compatibility; ignored and hidden. Native readiness and target direction select attacks."),
    "auto_spacing_aerial_startup" => ("Aerial attack: first hit frame",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_aerial_active_frames" => ("Aerial attack: active hit duration (frames)",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_aerial_reach" => ("Aerial attack: predicted horizontal reach (units)",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_aerial_height" => ("Aerial attack: vertical tolerance (units)",
        "Retired attack estimate retained for saved-file compatibility; ignored. Attacks use range, native readiness, and available move startup data."),
    "auto_spacing_aerial_commitment" => ("Spacing aerial: commitment frames",
        "Retired attack commitment retained for saved-file compatibility; ignored and hidden."),
    "auto_di_default" => ("Auto DI (experimental)",
        "Experimental input-only DI with observed blast bounds; not terrain-aware or guaranteed survival. Default OFF."),
    "auto_sdi_default" => ("Auto SDI (experimental)",
        "Experimental input-only SDI with observed blast bounds and attacker direction. Default OFF."),
    "auto_spacing_engagement_range" => ("Spacing: attack horizontal gap (units)",
        "Maximum projected horizontal fighter-root gap for attacks. Both horizontal and vertical limits must match; zero disables automatic attacks. Also bounds defensive threat lookahead."),
    "auto_spacing_ground_speed" => ("Spacing: ground approach stick strength (0-1)",
        "Horizontal automatic approach strength while physical inputs are idle. Independent of retreat percentage; not a world-speed estimate or native physics change."),
    "auto_spacing_maximum_drift" => ("Spacing: maximum aerial approach drift (0-1)",
        "Horizontal automatic approach strength while physical inputs are idle. Independent of aerial retreat percentage; not a world-speed estimate or native physics change."),
    "auto_spacing_minimum_drift" => ("Spacing: minimum aerial approach drift (0-1)",
        "Retired approach-taper setting: retained for file compatibility, ignored and hidden. Manual aerial drift is not tapered by spacing."),
    "auto_spacing_ground_braking" => ("Spacing: ground braking",
        "Retired approach-braking switch: retained for file compatibility, ignored and hidden. Ground movement uses its separate configured stick cap."),
    "auto_spacing_air_braking" => ("Spacing: air braking",
        "Retired aerial-braking switch: retained for file compatibility, ignored and hidden. Manual approach drift is not braked by spacing."),
    "auto_spacing_braking_distance" => ("Spacing: braking distance (game units)",
        "Retired approach-braking distance: retained for file compatibility, ignored and hidden. The retreat boundary remains configurable above."),
    "counter_aim_after_activation" => ("Counter: aim after activation",
        "Lucina only: aim toward the tracked attacker after native counter stance starts, stopping before retaliation. Controller input only; native turnaround is not guaranteed."),
    "auto_spacing_ground_retreat_stick" => ("Spacing: max ground retreat stick %",
        "Direct horizontal stick percentage away from the enemy during ground retreat. Zero is neutral; 50% is half stick; 100% is full stick and permits running. No walking curve or speed cap; native physics are unchanged."),
    "auto_spacing_air_retreat_stick" => ("Spacing: max air retreat stick %",
        "Direct horizontal stick percentage away from the enemy during air retreat. Zero is neutral; 100% is full horizontal drift. No prediction or native physics edits."),
    "auto_spacing_engagement_height" => ("Spacing: attack vertical gap (units)",
        "Maximum projected vertical fighter-root gap for attacks. Zero requires equal height. Also supplies the conservative close-contact escape check; native hitbox geometry gates defense."),
}

pub const AUTO_SPACING_ENGAGEMENT_RANGE: usize = 75;
pub const AUTO_SPACING_GROUND_SPEED: usize = 76;
pub const AUTO_SPACING_MAXIMUM_DRIFT: usize = 77;
pub const AUTO_SPACING_MINIMUM_DRIFT: usize = 78;
pub const AUTO_SPACING_GROUND_BRAKING: usize = 79;
pub const AUTO_SPACING_AIR_BRAKING: usize = 80;
pub const AUTO_SPACING_BRAKING_DISTANCE: usize = 81;
pub const COUNTER_AIM_AFTER_ACTIVATION: usize = 82;
pub const AUTO_SPACING_GROUND_RETREAT_STICK: usize = 83;
pub const AUTO_SPACING_AIR_RETREAT_STICK: usize = 84;
pub const AUTO_SPACING_ENGAGEMENT_HEIGHT: usize = 85;

/// Experimental damage-stick preferences, appended for file compatibility.
pub const AUTO_DI_DEFAULT: usize = 73;
/// Independent experimental SDI preference.
pub const AUTO_SDI_DEFAULT: usize = 74;

/// Minimum hold-mode spacing distance.
pub const AUTO_SPACING_MINIMUM_DISTANCE: usize = 60;
/// Ground move selector: disabled, jab, forward/up/down tilt, invalid back.
pub const AUTO_SPACING_GROUND_MOVE: usize = 61;
/// Ground startup estimate.
pub const AUTO_SPACING_GROUND_STARTUP: usize = 62;
/// Ground active duration estimate.
pub const AUTO_SPACING_GROUND_ACTIVE_FRAMES: usize = 63;
/// Ground reach estimate.
pub const AUTO_SPACING_GROUND_REACH: usize = 64;
/// Ground height tolerance.
pub const AUTO_SPACING_GROUND_HEIGHT: usize = 65;
/// Ground total commitment estimate.
pub const AUTO_SPACING_GROUND_COMMITMENT: usize = 66;
/// Aerial move selector: disabled, neutral/forward/up/down/back air.
pub const AUTO_SPACING_AERIAL_MOVE: usize = 67;
/// Aerial startup estimate.
pub const AUTO_SPACING_AERIAL_STARTUP: usize = 68;
/// Aerial active duration estimate.
pub const AUTO_SPACING_AERIAL_ACTIVE_FRAMES: usize = 69;
/// Aerial reach estimate.
pub const AUTO_SPACING_AERIAL_REACH: usize = 70;
/// Aerial height tolerance.
pub const AUTO_SPACING_AERIAL_HEIGHT: usize = 71;
/// Aerial total commitment estimate.
pub const AUTO_SPACING_AERIAL_COMMITMENT: usize = 72;
/// Stable tuning-array index for tilt turn down.
pub const TILT_TURN_DOWN: usize = 51;
/// Stable tuning-array index for tilt turn forward.
pub const TILT_TURN_FORWARD: usize = 52;
/// Stable tuning-array index for tilt turn up.
pub const TILT_TURN_UP: usize = 53;
/// Explicit counter setup flag.
pub const COUNTER_DEFAULT: usize = 54;
/// Counter native startup estimate.
pub const COUNTER_STARTUP: usize = 55;
/// Early activation margin.
pub const COUNTER_MARGIN: usize = 56;
/// Body half-width for melee prediction.
pub const COUNTER_HALF_WIDTH: usize = 57;
/// Body height for melee prediction.
pub const COUNTER_HEIGHT: usize = 58;
/// Body half-depth for melee prediction.
pub const COUNTER_HALF_DEPTH: usize = 59;
/// Stable tuning-array index for reflect default.
pub const REFLECT_DEFAULT: usize = 44;
/// Stable tuning-array index for reflect startup.
pub const REFLECT_STARTUP: usize = 45;
/// Stable tuning-array index for reflect margin.
pub const REFLECT_MARGIN: usize = 46;
/// Stable tuning-array index for reflect max hold.
pub const REFLECT_MAX_HOLD: usize = 47;
/// Stable tuning-array index for reflect half width.
pub const REFLECT_HALF_WIDTH: usize = 48;
/// Stable tuning-array index for reflect height.
pub const REFLECT_HEIGHT: usize = 49;
/// Stable tuning-array index for reflect half depth.
pub const REFLECT_HALF_DEPTH: usize = 50;
/// Stable tuning-array index for shield scan x.
pub const SHIELD_SCAN_X: usize = 40;
/// Stable tuning-array index for shield scan y.
pub const SHIELD_SCAN_Y: usize = 41;
/// Stable tuning-array index for auto grab close.
pub const AUTO_GRAB_CLOSE: usize = 42;
/// Stable tuning-array index for auto grab far.
pub const AUTO_GRAB_FAR: usize = 43;
/// Stable tuning-array index for shield warning x.
pub const SHIELD_WARNING_X: usize = 14;
/// Stable tuning-array index for shield warning y.
pub const SHIELD_WARNING_Y: usize = 15;
/// Stable tuning-array index for shield body half width.
pub const SHIELD_BODY_HALF_WIDTH: usize = 16;
/// Stable tuning-array index for shield body height.
pub const SHIELD_BODY_HEIGHT: usize = 17;
/// Stable tuning-array index for shield body half depth.
pub const SHIELD_BODY_HALF_DEPTH: usize = 18;
/// Stable tuning-array index for shield forecast.
pub const SHIELD_FORECAST: usize = 19;
/// Stable tuning-array index for shield hold.
pub const SHIELD_HOLD: usize = 20;
/// Stable tuning-array index for grab dodge padding.
pub const GRAB_DODGE_PADDING: usize = 21;
/// Stable tuning-array index for grab dodge height.
pub const GRAB_DODGE_HEIGHT: usize = 22;
/// Stable tuning-array index for tech half width.
pub const TECH_HALF_WIDTH: usize = 23;
/// Stable tuning-array index for tech floor origin.
pub const TECH_FLOOR_ORIGIN: usize = 24;
/// Stable tuning-array index for tech wall low.
pub const TECH_WALL_LOW: usize = 25;
/// Stable tuning-array index for tech wall mid.
pub const TECH_WALL_MID: usize = 26;
/// Stable tuning-array index for tech wall high.
pub const TECH_WALL_HIGH: usize = 27;
/// Stable tuning-array index for tech ceiling origin.
pub const TECH_CEILING_ORIGIN: usize = 28;
/// Stable tuning-array index for tech floor padding.
pub const TECH_FLOOR_PADDING: usize = 29;
/// Stable tuning-array index for tech ceiling padding.
pub const TECH_CEILING_PADDING: usize = 30;
/// Stable tuning-array index for punish down reach.
pub const PUNISH_DOWN_REACH: usize = 31;
/// Stable tuning-array index for punish forward reach.
pub const PUNISH_FORWARD_REACH: usize = 32;
/// Stable tuning-array index for punish height.
pub const PUNISH_HEIGHT: usize = 33;
/// Stable tuning-array index for roll smash height.
pub const ROLL_SMASH_HEIGHT: usize = 34;
/// Stable tuning-array index for roll smash watch.
pub const ROLL_SMASH_WATCH: usize = 35;
/// Stable tuning-array index for roll grab height.
pub const ROLL_GRAB_HEIGHT: usize = 36;
/// Stable tuning-array index for roll grab watch.
pub const ROLL_GRAB_WATCH: usize = 37;
/// Stable tuning-array index for crouch range.
pub const CROUCH_RANGE: usize = 38;
/// Stable tuning-array index for crouch height.
pub const CROUCH_HEIGHT: usize = 39;
/// Stable tuning-array index for walk strength.
pub const WALK_STRENGTH: usize = 0;
/// Stable tuning-array index for grab range.
pub const GRAB_RANGE: usize = 1;
/// Stable tuning-array index for horizontal range.
pub const HORIZONTAL_RANGE: usize = 2;
/// Stable tuning-array index for vertical range.
pub const VERTICAL_RANGE: usize = 3;
/// Stable tuning-array index for follow range.
pub const FOLLOW_RANGE: usize = 4;
/// Stable tuning-array index for follow vertical range.
pub const FOLLOW_VERTICAL_RANGE: usize = 5;
/// Stable tuning-array index for stand distance.
pub const STAND_DISTANCE: usize = 6;
/// Stable tuning-array index for move strength.
pub const MOVE_STRENGTH: usize = 7;
/// Stable tuning-array index for manual spacing.
pub const MANUAL_SPACING: usize = 8;
/// Stable tuning-array index for auto position.
pub const AUTO_POSITION: usize = 9;
/// Stable tuning-array index for use range limits.
pub const USE_RANGE_LIMITS: usize = 10;
/// Stable tuning-array index for grab dodge default.
pub const GRAB_DODGE_DEFAULT: usize = 11;
/// Stable tuning-array index for out of shield default.
pub const OUT_OF_SHIELD_DEFAULT: usize = 12;
/// Stable tuning-array index for grab dodge lookahead.
pub const GRAB_DODGE_LOOKAHEAD: usize = 13;
