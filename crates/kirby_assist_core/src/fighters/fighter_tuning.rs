//! Input-policy overrides only. Never writes native fighter parameters.
//! `schema` owns the stable menu/file fields; `Tuning` converts them into
//! policy values with the shared `DEFAULTS` fallbacks.
use crate::config::settings::AssistSettings;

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
    let shield = crate::policies::autopilot_guard::Envelope::BASE;
    let spacing = crate::policies::auto_spacing::Config::BASE;
    let tech = crate::shared::survival::tech_prediction::Body::BASE;
    d[GRAB_DODGE_DEFAULT] = 1.;
    d[OUT_OF_SHIELD_DEFAULT] = 1.;
    d[GRAB_DODGE_LOOKAHEAD] = crate::policies::spot_dodge::LOOKAHEAD;
    d[SHIELD_WARNING_X] = shield.warning_x;
    d[SHIELD_WARNING_Y] = shield.warning_y;
    d[SHIELD_BODY_HALF_WIDTH] = shield.half_width;
    d[SHIELD_BODY_HEIGHT] = shield.height;
    d[SHIELD_BODY_HALF_DEPTH] = shield.half_depth;
    d[SHIELD_FORECAST] = 5.;
    d[SHIELD_HOLD] = crate::policies::autopilot_guard::HOLD_FRAMES;
    d[GRAB_DODGE_PADDING] = DEFAULT_GRAB_DODGE_PADDING;
    d[GRAB_DODGE_HEIGHT] = DEFAULT_GRAB_DODGE_HEIGHT;
    d[TECH_HALF_WIDTH] = tech.half_width;
    d[TECH_FLOOR_ORIGIN] = tech.floor_origin;
    d[TECH_WALL_LOW] = tech.wall[0];
    d[TECH_WALL_MID] = tech.wall[1];
    d[TECH_WALL_HIGH] = tech.wall[2];
    d[TECH_CEILING_ORIGIN] = tech.ceiling_origin;
    d[TECH_FLOOR_PADDING] = tech.floor_padding;
    d[TECH_CEILING_PADDING] = tech.ceiling_padding;
    d[CROUCH_RANGE] = crate::policies::posture::AUTO_CROUCH_RANGE;
    d[CROUCH_HEIGHT] = crate::policies::posture::AUTO_CROUCH_HEIGHT;
    d[SHIELD_SCAN_Y] = shield.recovery_depth;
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
    d[AUTO_SPACING_BAIT] = spacing.bait_interval;
    d[AUTO_SPACING_ADAPT] = 1.;
    d[AUTO_SPACING_CORNER] = 1.;
    d[AUTO_SPACING_MARGIN] = spacing.margin;
    d[AUTO_SPACING_AGGRESSION] = spacing.pressure * 100.;
    d[AUTO_SPACING_MINIMUM_DISTANCE] = spacing.minimum_distance;
    d[AUTO_SPACING_AIR_RETREAT_STICK] = spacing.air_retreat_stick;
    d[AUTO_SPACING_ENGAGEMENT_HEIGHT] = spacing.engagement_height;
    d[AUTO_SPACING_ENGAGEMENT_RANGE] = spacing.engagement_range;
    d[AUTO_SPACING_RETREAT_FORECAST] = spacing.escape_frames;
    d[AUTO_WALK_DEFAULT] = 1.;
    d[AUTO_WALK_LEDGE_PERCENT] = 35.;
    d[AUTO_WALK_SPACING_PERCENT] = 49.;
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
        matches!(i, AUTO_SPACING_BAIT | GRAB_DODGE_LOOKAHEAD | SHIELD_FORECAST | SHIELD_HOLD | AUTO_SPACING_RETREAT_FORECAST
            | REFLECT_STARTUP | REFLECT_MARGIN | REFLECT_MAX_HOLD | COUNTER_STARTUP | COUNTER_MARGIN)
    }
    pub fn visible(kind: i32, i: usize) -> bool {
        match i {
            TILT_TURN_DOWN..=TILT_TURN_UP => false,
            REFLECT_DEFAULT..=REFLECT_HALF_DEPTH => crate::fighters::game_and_watch::supports(kind),
            COUNTER_STARTUP..=COUNTER_HALF_DEPTH => crate::fighters::auto_counter::supports(kind),
            COUNTER_AIM_AFTER_ACTIVATION => kind == crate::fighters::fighter_kinds::LUCINA,
            CROUCH_RANGE..=CROUCH_HEIGHT => kind == crate::fighters::fighter_kinds::KIRBY,
            _ => i < COUNT,
        }
    }
    pub fn is_bool(i: usize) -> bool {
        matches!(i, GRAB_DODGE_DEFAULT | OUT_OF_SHIELD_DEFAULT | REFLECT_DEFAULT
            | COUNTER_AIM_AFTER_ACTIVATION | AUTO_DI_DEFAULT | AUTO_SDI_DEFAULT | AUTO_WALK_DEFAULT)
            || (TILT_TURN_DOWN..=TILT_TURN_UP).contains(&i)
    }
    /// Resolves which physical C-stick tilts should face the opponent.
    pub fn tilt_turn(self, kind: i32) -> crate::policies::posture::TiltSettings {
        self.tilt_turn_with_defaults(crate::policies::posture::TiltSettings {
            down: tilt_turn_down_default(kind),
            ..Default::default()
        })
    }
    /// Applies the fighter's saved directions over the supplied defaults.
    pub fn tilt_turn_with_defaults(
        self,
        defaults: crate::policies::posture::TiltSettings,
    ) -> crate::policies::posture::TiltSettings {
        crate::policies::posture::TiltSettings {
            down: self.value(TILT_TURN_DOWN, f32::from(defaults.down)) == 1.0,
            forward: self.value(TILT_TURN_FORWARD, f32::from(defaults.forward)) == 1.0,
            up: self.value(TILT_TURN_UP, f32::from(defaults.up)) == 1.0,
        }
    }
    /// Resolves attack range, retreat distance, and conservative escape speed.
    pub fn auto_spacing(&self, kind: i32) -> crate::policies::auto_spacing::Config {
        use crate::policies::auto_spacing::Config;
        Config {
            minimum_distance: self.get(AUTO_SPACING_MINIMUM_DISTANCE),
            bait_interval: self.get(AUTO_SPACING_BAIT),
            adaptive: self.get(AUTO_SPACING_ADAPT) == 1.,
            corner_pressure: self.get(AUTO_SPACING_CORNER) == 1.,
            margin: self.get(AUTO_SPACING_MARGIN),
            pressure: self.get(AUTO_SPACING_AGGRESSION) / 100.,
            poke: self.get(AUTO_SPACING_POKE) as u8,
            aerial: self.get(AUTO_SPACING_AERIAL) as u8,
            approach: self.get(AUTO_WALK_SPACING_PERCENT) / 100.,
            engagement_range: self.get(AUTO_SPACING_ENGAGEMENT_RANGE),
            engagement_height: self.get(AUTO_SPACING_ENGAGEMENT_HEIGHT),
            air_retreat_stick: self.get(AUTO_SPACING_AIR_RETREAT_STICK),
            escape_frames: self.get(AUTO_SPACING_RETREAT_FORECAST),
            fighter_kind: kind,
            ..Config::BASE
        }
    }
    /// Convert fighter-local attack coverage once for ranking and selection.
    /// Minimum retreat distance is a player-selected world-space gap.
    pub fn live_spacing(&self, kind: i32, scale: f32) -> Option<crate::policies::auto_spacing::Config> {
        if !(0.01..=10.).contains(&scale) { return None; }
        let mut config = self.auto_spacing(kind);
        config.engagement_range *= scale;
        config.engagement_height *= scale;
        Some(config)
    }

    /// Incoming reach is already in world units. Scale only the defender's allowances.
    pub fn grab_dodge_body(&self, scale: f32) -> Option<[f32; 2]> {
        if !(0.01..=10.).contains(&scale) { return None; }
        Some([
            (self.get(GRAB_DODGE_PADDING) * scale).min(MAX_GRAB_DODGE_PADDING),
            (self.get(GRAB_DODGE_HEIGHT) * scale).min(MAX_GRAB_DODGE_HEIGHT),
        ])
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
    pub fn dodge_lookahead(&self) -> f32 {
        self.get(GRAB_DODGE_LOOKAHEAD)
    }
    /// Close-range limit for an automatic standing grab.
    pub fn auto_grab_range(&self, kind: i32, standing: f32) -> f32 {
        self.live_auto_grab_range(kind, standing, 1.)
    }

    /// The close-range override is a world-space limit. Inherited reach is
    /// measured in fighter units and follows the observed fighter scale.
    pub fn live_auto_grab_range(&self, kind: i32, standing: f32, scale: f32) -> f32 {
        if let Some(range) = self.0[AUTO_GRAB_CLOSE] {
            return range;
        }
        if !(0.01..=10.).contains(&scale) {
            return 0.;
        }
        let standing = self.value(GRAB_RANGE, standing);
        let base = if standing.is_finite() && standing > 0. {
            standing
        } else {
            crate::fighters::fighter_data::ordinary_grab(kind, crate::fighters::native_states::CATCH)
                .and_then(|grab| grab.reach).unwrap_or(0.)
        };
        base * scale
    }
    /// Returns the shield observation used by the response.
    pub fn shield(&self) -> crate::policies::autopilot_guard::Envelope {
        crate::policies::autopilot_guard::Envelope {
            recovery_depth: self.get(SHIELD_SCAN_Y),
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
        if Self::is_bool(i) { return (0., 1., 1.); }
        match i {
            AUTO_SPACING_BAIT => (0., 120., 1.),
            AUTO_SPACING_ADAPT | AUTO_SPACING_CORNER => (0., 1., 1.),
            AUTO_SPACING_MARGIN => (0., 20., 0.5),
            AUTO_SPACING_POKE => (0., 3., 1.),
            AUTO_SPACING_AERIAL => (0., 5., 1.),
            AUTO_SPACING_AGGRESSION | AUTO_WALK_LEDGE_PERCENT | AUTO_WALK_SPACING_PERCENT => (0., 100., 1.),
            AUTO_SPACING_AIR_RETREAT_STICK => (0., 1., 0.01),
            AUTO_SPACING_MINIMUM_DISTANCE | AUTO_SPACING_ENGAGEMENT_RANGE => (0., 150., 0.5),
            AUTO_SPACING_ENGAGEMENT_HEIGHT => (0., 100., 0.5),
            REFLECT_STARTUP => (6., 30., 1.), REFLECT_MARGIN => (0., 8., 1.),
            REFLECT_MAX_HOLD => (6., 120., 1.), COUNTER_STARTUP => (1., 30., 1.),
            COUNTER_MARGIN => (0., 10., 1.), COUNTER_HALF_WIDTH | COUNTER_HALF_DEPTH => (1., 30., 0.5),
            COUNTER_HEIGHT => (1., 60., 0.5),
            GRAB_DODGE_LOOKAHEAD => (MIN_GRAB_DODGE_LOOKAHEAD_FRAMES, MAX_GRAB_DODGE_LOOKAHEAD_FRAMES, 0.5),
            SHIELD_SCAN_Y => (1., 300., 1.), GRAB_RANGE => (1., 60., 0.5),
            REFLECT_HALF_WIDTH | REFLECT_HALF_DEPTH => (1., 30., 0.5), REFLECT_HEIGHT => (1., 60., 0.5),
            SHIELD_FORECAST | AUTO_SPACING_RETREAT_FORECAST => (0., 10., 0.5),
            TECH_FLOOR_PADDING | TECH_CEILING_PADDING => (0., 15., 0.5),
            SHIELD_HOLD => (0., 20., 0.5), GRAB_DODGE_PADDING | TECH_HALF_WIDTH => (0., 30., 0.5),
            SHIELD_BODY_HALF_WIDTH | SHIELD_BODY_HALF_DEPTH | TECH_FLOOR_ORIGIN | TECH_WALL_LOW | TECH_WALL_MID => (0., 40., 0.5),
            SHIELD_BODY_HEIGHT | GRAB_DODGE_HEIGHT | TECH_WALL_HIGH | TECH_CEILING_ORIGIN => (0., 60., 0.5),
            SHIELD_WARNING_X | SHIELD_WARNING_Y | CROUCH_HEIGHT => (0., 100., 0.5),
            AUTO_GRAB_CLOSE | CROUCH_RANGE => (0., 150., 0.5), _ => (1., 150., 0.5),
        }
    }
    /// Parses and saves one named per-fighter tuning override.
    pub fn set(&mut self, key: &str, text: &str) -> Result<(), String> {
        if RETIRED_KEYS.contains(&key) {
            return Ok(());
        }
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
        if !value.is_finite() || !(lo..=hi).contains(&value)
            || matches!(i, AUTO_SPACING_POKE | AUTO_SPACING_AERIAL | AUTO_SPACING_ADAPT | AUTO_SPACING_CORNER) && value.fract() != 0.
        {
            return Err(format!("{key}: must be {lo}..{hi}"));
        }
        self.0[i] = Some(value);
        Ok(())
    }
    /// Returns the resolved tuning values.
    pub fn values(s: AssistSettings) -> Values {
        let mut values = DEFAULTS;
        values[GRAB_RANGE] = s.fighter.grab.standing_range;
        values[STAND_DISTANCE] = s.stand_distance;
        values[AUTO_GRAB_CLOSE] = s.fighter.grab.standing_range;
        values[TILT_TURN_DOWN] = f32::from(tilt_turn_down_default(s.fighter_kind));
        values[AUTO_WALK_DEFAULT] = f32::from(s.auto_walk);
        values[AUTO_WALK_LEDGE_PERCENT] = s.auto_walk_ledge_percent;
        values[AUTO_WALK_SPACING_PERCENT] = s.auto_walk_spacing_percent;
        Values(values)
    }
    /// Applies saved per-fighter overrides to the runtime assistance settings.
    pub fn apply(self, mut s: AssistSettings) -> AssistSettings {
        if let Some(value) = self.0[GRAB_RANGE] { s.fighter.grab.standing_range = value; }
        if let Some(value) = self.0[STAND_DISTANCE] { s.stand_distance = value; }
        if let Some(value) = self.0[AUTO_WALK_DEFAULT] { s.auto_walk = value == 1.; }
        if let Some(value) = self.0[AUTO_WALK_LEDGE_PERCENT] { s.auto_walk_ledge_percent = value; }
        if let Some(value) = self.0[AUTO_WALK_SPACING_PERCENT] { s.auto_walk_spacing_percent = value; }
        s
    }

}

#[cfg(test)]
#[path = "../../tests/unit/fighter_tuning_overrides.rs"]
mod tests;
