//! Input-policy overrides only. Never writes native fighter parameters.
//! `schema` owns the stable menu/file fields; `Tuning` converts them into
//! policy values with the shared `DEFAULTS` fallbacks.
use crate::config::settings::AssistSettings;

/// Default close/approach automatic-grab ranges: the standing range, and that
/// range scaled by the fighter's dash-grab/standing-grab reach ratio.
///
/// The approach range is never shorter than the close range. A dash grab whose
/// reach rounds to the standing reach would otherwise produce an approach range
/// a float ulp below it, which disagrees with [`Tuning::auto_grab_ranges`].
fn default_auto_grab_ranges(kind: i32, standing: f32) -> (f32, f32) {
    if !standing.is_finite() || standing <= 0. {
        return (0., 0.);
    }
    let Some((base, dash)) =
        crate::fighters::fighter_data::ordinary_grab(kind, crate::fighters::native_states::CATCH)
            .zip(crate::fighters::fighter_data::ordinary_grab(
                kind,
                crate::fighters::native_states::CATCH_DASH,
            ))
            .and_then(|(base, dash)| Some((base.reach?, dash.reach?)))
            .filter(|(base, dash)| *base > 0. && *dash > 0.)
    else {
        return (0., 0.);
    };
    (standing, (standing * dash / base).max(standing))
}

/// Whether this fighter should turn down tilt toward the opponent by default.
fn tilt_turn_down_default(kind: i32) -> bool {
    matches!(
        kind,
        crate::fighters::fighter_kinds::KIRBY
            | crate::fighters::fighter_kinds::YOSHI
            | crate::fighters::fighter_kinds::LUCINA
    )
}

mod schema;

/// Minimum gamewatch reflect startup frames accepted by the input policy.
pub const MIN_GAMEWATCH_REFLECT_STARTUP_FRAMES: f32 = 6.0;
/// Minimum grab dodge lookahead frames accepted by the input policy.
pub const MIN_GRAB_DODGE_LOOKAHEAD_FRAMES: f32 = 1.0;
/// Maximum grab dodge lookahead frames accepted by the input policy.
pub const MAX_GRAB_DODGE_LOOKAHEAD_FRAMES: f32 = 8.0;
/// Default grab dodge padding accepted by the input policy.
pub const DEFAULT_GRAB_DODGE_PADDING: f32 = 2.0;
/// Maximum grab dodge padding accepted by the input policy.
pub const MAX_GRAB_DODGE_PADDING: f32 = 30.0;
/// Default grab dodge height accepted by the input policy.
pub const DEFAULT_GRAB_DODGE_HEIGHT: f32 = 8.0;
/// Maximum grab dodge height accepted by the input policy.
pub const MAX_GRAB_DODGE_HEIGHT: f32 = 60.0;
/// Default reflect margin frames accepted by the input policy.
const DEFAULT_REFLECT_MARGIN_FRAMES: f32 = 2.0;
/// Default reflect max hold frames accepted by the input policy.
const DEFAULT_REFLECT_MAX_HOLD_FRAMES: f32 = 45.0;
/// Default reflect half width accepted by the input policy.
const DEFAULT_REFLECT_HALF_WIDTH: f32 = 5.0;
/// Default reflect height accepted by the input policy.
const DEFAULT_REFLECT_HEIGHT: f32 = 16.0;
/// Default reflect half depth accepted by the input policy.
const DEFAULT_REFLECT_HALF_DEPTH: f32 = 5.0;

pub use schema::*;

/// Fixed fallback for every override that has one, shared by the runtime reads
/// (`Tuning::get`) and the menu display (`Tuning::values`) so they cannot drift.
/// Rows derived from settings or the fighter kind are filled in by `values`.
const DEFAULTS: [f32; COUNT] = {
    let mut d = [0.; COUNT];
    d[GRAB_DODGE_DEFAULT] = 1.;
    d[OUT_OF_SHIELD_DEFAULT] = 1.;
    d[GRAB_DODGE_LOOKAHEAD] = crate::policies::spot_dodge::LOOKAHEAD;
    d[SHIELD_WARNING_X] = 24.;
    d[SHIELD_WARNING_Y] = 28.;
    d[SHIELD_BODY_HALF_WIDTH] = 6.;
    d[SHIELD_BODY_HEIGHT] = 18.;
    d[SHIELD_BODY_HALF_DEPTH] = 6.;
    d[SHIELD_FORECAST] = 5.;
    d[SHIELD_HOLD] = 4.;
    d[GRAB_DODGE_PADDING] = DEFAULT_GRAB_DODGE_PADDING;
    d[GRAB_DODGE_HEIGHT] = DEFAULT_GRAB_DODGE_HEIGHT;
    d[TECH_HALF_WIDTH] = 2.5;
    d[TECH_FLOOR_ORIGIN] = 1.;
    d[TECH_WALL_LOW] = 1.;
    d[TECH_WALL_MID] = 3.5;
    d[TECH_WALL_HIGH] = 6.;
    d[TECH_CEILING_ORIGIN] = 5.;
    d[TECH_FLOOR_PADDING] = 1.5;
    d[TECH_CEILING_PADDING] = 2.;
    d[PUNISH_HEIGHT] = 8.;
    d[ROLL_SMASH_HEIGHT] = 6.;
    d[ROLL_SMASH_WATCH] = 64.;
    d[ROLL_GRAB_HEIGHT] = 4.;
    d[CROUCH_RANGE] = 45.;
    d[CROUCH_HEIGHT] = 20.;
    d[SHIELD_SCAN_X] = 96.;
    d[SHIELD_SCAN_Y] = 96.;
    d[REFLECT_STARTUP] = MIN_GAMEWATCH_REFLECT_STARTUP_FRAMES;
    d[REFLECT_MARGIN] = DEFAULT_REFLECT_MARGIN_FRAMES;
    d[REFLECT_MAX_HOLD] = DEFAULT_REFLECT_MAX_HOLD_FRAMES;
    d[REFLECT_HALF_WIDTH] = DEFAULT_REFLECT_HALF_WIDTH;
    d[REFLECT_HEIGHT] = DEFAULT_REFLECT_HEIGHT;
    d[REFLECT_HALF_DEPTH] = DEFAULT_REFLECT_HALF_DEPTH;
    d[COUNTER_STARTUP] = 6.;
    d[COUNTER_MARGIN] = 2.;
    d[COUNTER_HALF_WIDTH] = 5.;
    d[COUNTER_HEIGHT] = 16.;
    d[COUNTER_HALF_DEPTH] = 5.;
    d[AUTO_SPACING_MINIMUM_DISTANCE] = 15.;
    d[AUTO_SPACING_GROUND_SPEED] = 0.49;
    d[AUTO_SPACING_GROUND_RETREAT_STICK] = 1.;
    d[AUTO_SPACING_AIR_RETREAT_STICK] = 1.;
    d[AUTO_SPACING_ENGAGEMENT_HEIGHT] = 12.;
    d[AUTO_SPACING_GROUND_BRAKING] = 1.;
    d[AUTO_SPACING_AIR_BRAKING] = 1.;
    d[AUTO_SPACING_BRAKING_DISTANCE] = 10.;
    d[AUTO_SPACING_ENGAGEMENT_RANGE] = 20.;
    d[AUTO_SPACING_MAXIMUM_DRIFT] = 1.;
    d[AUTO_SPACING_MINIMUM_DRIFT] = 0.1;
    d[AUTO_SPACING_GROUND_STARTUP] = 8.;
    d[AUTO_SPACING_GROUND_ACTIVE_FRAMES] = 5.;
    d[AUTO_SPACING_GROUND_REACH] = 20.;
    d[AUTO_SPACING_GROUND_HEIGHT] = 9.;
    d[AUTO_SPACING_GROUND_COMMITMENT] = 33.;
    d[AUTO_SPACING_AERIAL_STARTUP] = 6.;
    d[AUTO_SPACING_AERIAL_ACTIVE_FRAMES] = 3.;
    d[AUTO_SPACING_AERIAL_REACH] = 20.;
    d[AUTO_SPACING_AERIAL_HEIGHT] = 12.;
    d[AUTO_SPACING_AERIAL_COMMITMENT] = 30.;
    d
};

/// Optional per-fighter overrides for input-assistance policy values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning(
    /// Per-field optional tuning overrides in schema order.
    pub [Option<f32>; COUNT],
);
/// Resolved numeric tuning values after defaults and fighter overrides are applied.
#[derive(Clone, Copy)]
pub struct Values(
    /// Fully resolved tuning values in schema order.
    pub [f32; COUNT],
);
impl Default for Values {
    /// Initializes the resolved tuning array before defaults are populated.
    fn default() -> Self {
        Self([0.; COUNT])
    }
}
impl std::ops::Deref for Values {
    /// Resolved tuning array exposed through `Deref`.
    type Target = [f32; COUNT];
    /// Exposes the wrapped value through the `Deref` implementation.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for Values {
    /// Returns mutable access to the deref value.
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl Default for Tuning {
    /// Starts with no per-fighter overrides; shared policy defaults remain active.
    fn default() -> Self {
        Self([None; COUNT])
    }
}
impl Tuning {
    /// Returns one override, falling back when that fighter has no saved value.
    pub fn value(&self, i: usize, fallback: f32) -> f32 {
        self.0[i].unwrap_or(fallback)
    }
    /// The override, or this row's shared fixed default.
    pub fn get(&self, i: usize) -> f32 {
        self.value(i, DEFAULTS[i])
    }
    /// Whether this tuning row is displayed and parsed as a frame count.
    pub fn frames(i: usize) -> bool {
        matches!(
            i,
            GRAB_DODGE_LOOKAHEAD
                | SHIELD_FORECAST
                | SHIELD_HOLD
                | REFLECT_STARTUP
                | REFLECT_MARGIN
                | REFLECT_MAX_HOLD
                | COUNTER_STARTUP
                | COUNTER_MARGIN
                | AUTO_SPACING_GROUND_STARTUP
                | AUTO_SPACING_GROUND_ACTIVE_FRAMES
                | AUTO_SPACING_GROUND_COMMITMENT
                | AUTO_SPACING_AERIAL_STARTUP
                | AUTO_SPACING_AERIAL_ACTIVE_FRAMES
                | AUTO_SPACING_AERIAL_COMMITMENT
        )
    }
    /// Menu rows shown for this fighter: reflect rows need a supported reflector,
    /// the legacy punish/roll rows are hidden, and crouch rows are Kirby-only.
    pub fn visible(kind: i32, i: usize) -> bool {
        match i {
            REFLECT_DEFAULT..=REFLECT_HALF_DEPTH => crate::fighters::game_and_watch::supports(kind),
            COUNTER_DEFAULT..=COUNTER_HALF_DEPTH => crate::fighters::auto_counter::supports(kind),
            COUNTER_AIM_AFTER_ACTIVATION => kind == crate::fighters::fighter_kinds::LUCINA,
            PUNISH_DOWN_REACH..=ROLL_GRAB_WATCH => false,
            AUTO_SPACING_GROUND_SPEED..=AUTO_SPACING_BRAKING_DISTANCE
            | AUTO_SPACING_GROUND_MOVE..=AUTO_SPACING_GROUND_COMMITMENT
            | AUTO_SPACING_AERIAL_MOVE..=AUTO_SPACING_AERIAL_COMMITMENT => false,
            AUTO_SPACING_MINIMUM_DISTANCE | AUTO_SPACING_ENGAGEMENT_RANGE => true,
            CROUCH_RANGE..=CROUCH_HEIGHT => kind == crate::fighters::fighter_kinds::KIRBY,
            TILT_TURN_DOWN..=TILT_TURN_UP => matches!(
                kind,
                crate::fighters::fighter_kinds::KIRBY
                    | crate::fighters::fighter_kinds::YOSHI
                    | crate::fighters::fighter_kinds::LUCINA
            ),
            _ => i < COUNT,
        }
    }
    /// Whether the menu row stores an on/off value instead of a scalar.
    pub fn is_bool(i: usize) -> bool {
        (MANUAL_SPACING..=OUT_OF_SHIELD_DEFAULT).contains(&i)
            || i == REFLECT_DEFAULT
            || i == COUNTER_DEFAULT
            || i == COUNTER_AIM_AFTER_ACTIVATION
            || i == AUTO_DI_DEFAULT
            || i == AUTO_SDI_DEFAULT
            || i == AUTO_SPACING_GROUND_BRAKING
            || i == AUTO_SPACING_AIR_BRAKING
            || (TILT_TURN_DOWN..=TILT_TURN_UP).contains(&i)
    }
    /// Resolves which physical C-stick tilts should face the opponent.
    pub fn tilt_turn(self, kind: i32) -> crate::policies::posture::TiltSettings {
        crate::policies::posture::TiltSettings {
            down: self.value(TILT_TURN_DOWN, f32::from(tilt_turn_down_default(kind))) == 1.0,
            forward: self.get(TILT_TURN_FORWARD) == 1.0,
            up: self.get(TILT_TURN_UP) == 1.0,
        }
    }
    /// Resolves attack range, retreat distance, and conservative escape speed.
    pub fn auto_spacing(self, kind: i32) -> crate::policies::auto_spacing::Config {
        use crate::policies::auto_spacing::Config;
        Config {
            minimum_distance: self.get(AUTO_SPACING_MINIMUM_DISTANCE),
            engagement_range: self.get(AUTO_SPACING_ENGAGEMENT_RANGE),
            engagement_height: self.get(AUTO_SPACING_ENGAGEMENT_HEIGHT),
            ground_retreat_stick: self.get(AUTO_SPACING_GROUND_RETREAT_STICK),
            air_retreat_stick: self.get(AUTO_SPACING_AIR_RETREAT_STICK),
            fighter_kind: kind,
            ground_speed: self.get(AUTO_SPACING_GROUND_SPEED),
            air_speed: self.get(AUTO_SPACING_MAXIMUM_DRIFT),
            ..Config::default()
        }
    }
    /// Returns the default grab-dodge setting.
    pub fn grab_dodge_default(self, base: bool) -> bool {
        self.0[GRAB_DODGE_DEFAULT].map_or(base, |x| x == 1.0)
    }
    /// Returns the default out-of-shield setting.
    pub fn oos_default(self) -> bool {
        self.get(OUT_OF_SHIELD_DEFAULT) == 1.0
    }
    /// Frames ahead used to predict an ordinary grab before spot-dodging.
    pub fn dodge_lookahead(self) -> f32 {
        self.get(GRAB_DODGE_LOOKAHEAD)
    }
    /// Close-range limit for an automatic standing grab.
    pub fn auto_grab_range(&self, kind: i32, standing: f32) -> f32 {
        self.auto_grab_ranges(kind, standing).0
    }
    /// Returns the per-fighter automatic-grab ranges.
    pub fn auto_grab_ranges(&self, kind: i32, standing: f32) -> (f32, f32) {
        let (close, far) = match (self.0[AUTO_GRAB_CLOSE], self.0[AUTO_GRAB_FAR]) {
            (Some(close), Some(far)) => (close, far),
            (close, far) => {
                let defaults = default_auto_grab_ranges(kind, standing);
                (close.unwrap_or(defaults.0), far.unwrap_or(defaults.1))
            }
        };
        (close, far.max(close))
    }
    /// Returns the shield observation used by the response.
    pub fn shield(&self) -> crate::policies::autopilot_guard::Envelope {
        crate::policies::autopilot_guard::Envelope {
            scan_x: self.get(SHIELD_SCAN_X),
            scan_y: self.get(SHIELD_SCAN_Y),
            warning_x: self.get(SHIELD_WARNING_X),
            warning_y: self.get(SHIELD_WARNING_Y),
            half_width: self.get(SHIELD_BODY_HALF_WIDTH),
            height: self.get(SHIELD_BODY_HEIGHT),
            half_depth: self.get(SHIELD_BODY_HALF_DEPTH),
            forecast: self.get(SHIELD_FORECAST),
        }
    }
    /// Returns the body area used for tech prediction.
    pub fn tech_body(&self) -> crate::shared::survival::tech_prediction::Body {
        crate::shared::survival::tech_prediction::Body {
            half_width: self.get(TECH_HALF_WIDTH),
            floor_origin: self.get(TECH_FLOOR_ORIGIN),
            wall: [
                self.get(TECH_WALL_LOW),
                self.get(TECH_WALL_MID),
                self.get(TECH_WALL_HIGH),
            ],
            ceiling_origin: self.get(TECH_CEILING_ORIGIN),
            floor_padding: self.get(TECH_FLOOR_PADDING),
            ceiling_padding: self.get(TECH_CEILING_PADDING),
        }
    }
    /// Returns the geometric bounds for the observed object.
    pub fn bounds(i: usize) -> (f32, f32, f32) {
        if Self::is_bool(i) {
            return (0., 1., 1.);
        }
        match i {
            AUTO_SPACING_GROUND_MOVE | AUTO_SPACING_AERIAL_MOVE => (0., 5., 1.),
            AUTO_SPACING_GROUND_SPEED
            | AUTO_SPACING_MAXIMUM_DRIFT
            | AUTO_SPACING_MINIMUM_DRIFT
            | AUTO_SPACING_GROUND_RETREAT_STICK
            | AUTO_SPACING_AIR_RETREAT_STICK => (0., 1., 0.01),
            AUTO_SPACING_MINIMUM_DISTANCE
            | AUTO_SPACING_BRAKING_DISTANCE
            | AUTO_SPACING_ENGAGEMENT_RANGE
            | AUTO_SPACING_GROUND_REACH
            | AUTO_SPACING_AERIAL_REACH => (0., 150., 0.5),
            AUTO_SPACING_GROUND_HEIGHT
            | AUTO_SPACING_AERIAL_HEIGHT
            | AUTO_SPACING_ENGAGEMENT_HEIGHT => (0., 100., 0.5),
            AUTO_SPACING_GROUND_STARTUP
            | AUTO_SPACING_GROUND_ACTIVE_FRAMES
            | AUTO_SPACING_GROUND_COMMITMENT
            | AUTO_SPACING_AERIAL_STARTUP
            | AUTO_SPACING_AERIAL_ACTIVE_FRAMES
            | AUTO_SPACING_AERIAL_COMMITMENT => (1., 300., 1.),
            REFLECT_STARTUP => (6., 30., 1.),
            REFLECT_MARGIN => (0., 8., 1.),
            REFLECT_MAX_HOLD => (6., 120., 1.),
            COUNTER_STARTUP => (1., 30., 1.),
            COUNTER_MARGIN => (0., 10., 1.),
            COUNTER_HALF_WIDTH | COUNTER_HALF_DEPTH => (1., 30., 0.5),
            COUNTER_HEIGHT => (1., 60., 0.5),
            GRAB_DODGE_LOOKAHEAD => (
                MIN_GRAB_DODGE_LOOKAHEAD_FRAMES,
                MAX_GRAB_DODGE_LOOKAHEAD_FRAMES,
                0.5,
            ),
            WALK_STRENGTH => (0.1, 0.5, 0.01),
            MOVE_STRENGTH => (0.1, 1.0, 0.01),
            SHIELD_SCAN_X | SHIELD_SCAN_Y => (1.0, 300.0, 1.0),
            GRAB_RANGE => (1.0, 60.0, 0.5),
            REFLECT_HALF_WIDTH | REFLECT_HALF_DEPTH => (1., 30., 0.5),
            REFLECT_HEIGHT => (1., 60., 0.5),
            SHIELD_FORECAST => (0.0, 10.0, 0.5),
            TECH_FLOOR_PADDING | TECH_CEILING_PADDING => (0.0, 15.0, 0.5),
            SHIELD_HOLD => (0.0, 20.0, 0.5),
            GRAB_DODGE_PADDING | TECH_HALF_WIDTH => (0.0, 30.0, 0.5),
            SHIELD_BODY_HALF_WIDTH
            | SHIELD_BODY_HALF_DEPTH
            | TECH_FLOOR_ORIGIN
            | TECH_WALL_LOW
            | TECH_WALL_MID => (0.0, 40.0, 0.5),
            SHIELD_BODY_HEIGHT | GRAB_DODGE_HEIGHT | TECH_WALL_HIGH | TECH_CEILING_ORIGIN
            | PUNISH_HEIGHT | ROLL_SMASH_HEIGHT | ROLL_GRAB_HEIGHT => (0.0, 60.0, 0.5),
            SHIELD_WARNING_X | SHIELD_WARNING_Y | PUNISH_DOWN_REACH | PUNISH_FORWARD_REACH
            | CROUCH_HEIGHT => (0.0, 100.0, 0.5),
            AUTO_GRAB_CLOSE | AUTO_GRAB_FAR | ROLL_SMASH_WATCH | ROLL_GRAB_WATCH | CROUCH_RANGE => {
                (0.0, 150.0, 0.5)
            }
            _ => (1.0, 150.0, 0.5),
        }
    }
    /// Parses and saves one named per-fighter tuning override.
    pub fn set(&mut self, key: &str, text: &str) -> Result<(), String> {
        let i = KEYS
            .iter()
            .enumerate()
            .find(|(_, name)| **name == key)
            .map(|(i, _)| i)
            .ok_or_else(|| format!("unknown fighter setting {key}"))?;
        if self.0[i].is_some() {
            return Err(format!("duplicate fighter setting {key}"));
        }
        let value = if Self::is_bool(i) {
            match text {
                "true" => 1.0,
                "false" => 0.0,
                _ => return Err(format!("{key}: expected true or false")),
            }
        } else {
            text.parse::<f32>()
                .map_err(|_| format!("{key}: expected a number"))?
        };
        let (lo, hi, _) = Self::bounds(i);
        if !value.is_finite() || !(lo..=hi).contains(&value) {
            return Err(format!("{key}: must be {lo}..{hi}"));
        }
        self.0[i] = Some(value);
        Ok(())
    }
    /// Returns the resolved tuning values.
    pub fn values(s: AssistSettings) -> Values {
        let mut values = DEFAULTS;
        values[WALK_STRENGTH] = s.walk_strength;
        values[GRAB_RANGE] = s.fighter.grab.standing_range;
        values[HORIZONTAL_RANGE] = s.horizontal_range;
        values[VERTICAL_RANGE] = s.vertical_range;
        values[FOLLOW_RANGE] = s.follow_range;
        values[FOLLOW_VERTICAL_RANGE] = s.follow_vertical_range;
        values[STAND_DISTANCE] = s.stand_distance;
        values[MOVE_STRENGTH] = s.move_strength;
        values[MANUAL_SPACING] = f32::from(s.manual_spacing);
        values[AUTO_POSITION] = f32::from(s.auto_position);
        values[USE_RANGE_LIMITS] = f32::from(!s.distance_agnostic);
        let kirby = s.fighter_kind == crate::fighters::fighter_kinds::KIRBY;
        let yoshi = s.fighter_kind == crate::fighters::fighter_kinds::YOSHI;
        values[PUNISH_DOWN_REACH] = if kirby {
            14.0
        } else if yoshi {
            13.0
        } else {
            12.0
        };
        values[PUNISH_FORWARD_REACH] = if kirby { 22.0 } else { 21.0 };
        values[ROLL_GRAB_WATCH] = if kirby { 32.0 } else { 36.0 };
        (values[AUTO_GRAB_CLOSE], values[AUTO_GRAB_FAR]) =
            default_auto_grab_ranges(s.fighter_kind, s.fighter.grab.standing_range);
        values[TILT_TURN_DOWN] = f32::from(tilt_turn_down_default(s.fighter_kind));
        values[AUTO_SPACING_MAXIMUM_DRIFT] = 1.;
        Values(values)
    }
    /// Applies saved per-fighter overrides to the runtime assistance settings.
    pub fn apply(self, mut s: AssistSettings) -> AssistSettings {
        let v = self.0;
        let set = |slot: usize, target: &mut f32| {
            if let Some(x) = v[slot] {
                *target = x;
            }
        };
        set(WALK_STRENGTH, &mut s.walk_strength);
        set(GRAB_RANGE, &mut s.fighter.grab.standing_range);
        set(HORIZONTAL_RANGE, &mut s.horizontal_range);
        set(VERTICAL_RANGE, &mut s.vertical_range);
        set(FOLLOW_RANGE, &mut s.follow_range);
        set(FOLLOW_VERTICAL_RANGE, &mut s.follow_vertical_range);
        set(STAND_DISTANCE, &mut s.stand_distance);
        set(MOVE_STRENGTH, &mut s.move_strength);
        if let Some(x) = v[MANUAL_SPACING] {
            s.manual_spacing = x == 1.0;
        }
        if let Some(x) = v[AUTO_POSITION] {
            s.auto_position = x == 1.0;
        }
        if let Some(x) = v[USE_RANGE_LIMITS] {
            s.distance_agnostic = x != 1.0;
        }
        s
    }
}

#[cfg(test)]
#[path = "../../tests/unit/fighter_tuning_overrides.rs"]
mod tests;
