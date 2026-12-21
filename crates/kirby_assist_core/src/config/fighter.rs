//! Input-policy overrides only. Never writes native fighter parameters.
//! Stable menu/file fields and their policy conversion share this module.
//! `Tuning` applies overrides with the shared `DEFAULTS` fallbacks.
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

// Accept obsolete saved keys without activating them; saves remove these fields.
pub(crate) const RETIRED_KEYS: &[&str] = &[
    "shield_scan_x",
    "shield_scan_y",
    "shield_warning_x",
    "shield_warning_y",
    "counter_half_width",
    "counter_height",
    "counter_half_depth",
    "reflect_half_width",
    "reflect_height",
    "reflect_half_depth",
    "auto_spacing_ground_retreat_stick",
    "auto_spacing_minimum_distance",
    "auto_spacing_retreat_forecast",
    "auto_spacing_air_retreat_stick",
    "auto_spacing_margin",
    "auto_spacing_aggression",
    "auto_spacing_bait_interval",
    "auto_spacing_adaptive",
    "auto_spacing_corner_pressure",
    "auto_walk_spacing_percent",
];

// Runtime checks use the same limits as the editor.
pub const MIN_GAMEWATCH_REFLECT_STARTUP_FRAMES: f32 = FIELDS[REFLECT_STARTUP].bounds.0;
pub const MIN_GRAB_DODGE_LOOKAHEAD_FRAMES: f32 = FIELDS[GRAB_DODGE_LOOKAHEAD].bounds.0;
pub const MAX_GRAB_DODGE_LOOKAHEAD_FRAMES: f32 = FIELDS[GRAB_DODGE_LOOKAHEAD].bounds.1;
pub const DEFAULT_GRAB_DODGE_PADDING: f32 = DEFAULTS[GRAB_DODGE_PADDING];
pub const MAX_GRAB_DODGE_PADDING: f32 = FIELDS[GRAB_DODGE_PADDING].bounds.1;
pub const DEFAULT_GRAB_DODGE_HEIGHT: f32 = DEFAULTS[GRAB_DODGE_HEIGHT];
pub const MAX_GRAB_DODGE_HEIGHT: f32 = FIELDS[GRAB_DODGE_HEIGHT].bounds.1;

#[derive(Clone, Copy)]
enum Section {
    Grab,
    Shield,
    Tech,
    Reflect,
    Counter,
    Tilts,
    Spacing,
    Movement,
}
pub const SECTIONS: [&str; 8] = [
    "Grab and dodge",
    "Body and shield",
    "Tech",
    "Reflect",
    "Counter",
    "Tilts",
    "Spacing",
    "Movement",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    All,
    Crouch,
    Reflect,
    Counter,
    Binding,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Number,
    Frames,
    Body,
    Switch,
    Choice,
}

struct Field {
    section: Section,
    scope: Scope,
    format: Format,
    bounds: (f32, f32, f32),
}

// "policy" defaults come from the corresponding input policy, so editing
// the base geometry or timing also updates the menu's fallback.
mod base {
    const SHIELD: crate::policies::autopilot_guard::Envelope =
        crate::policies::autopilot_guard::Envelope::BASE;
    const SPACING: crate::policies::auto_spacing::Config = crate::policies::auto_spacing::Config::BASE;
    const TECH: crate::shared::survival::tech_prediction::Body =
        crate::shared::survival::tech_prediction::Body::BASE;

    pub(super) const GRAB_DODGE_LOOKAHEAD: f32 = crate::policies::spot_dodge::LOOKAHEAD;
    pub(super) const SHIELD_BODY_HALF_WIDTH: f32 = SHIELD.half_width;
    pub(super) const SHIELD_BODY_HEIGHT: f32 = SHIELD.height;
    pub(super) const SHIELD_BODY_HALF_DEPTH: f32 = SHIELD.half_depth;
    pub(super) const SHIELD_HOLD: f32 = crate::policies::autopilot_guard::HOLD_FRAMES;
    pub(super) const TECH_HALF_WIDTH: f32 = TECH.half_width;
    pub(super) const TECH_FLOOR_ORIGIN: f32 = TECH.floor_origin;
    pub(super) const TECH_WALL_LOW: f32 = TECH.wall[0];
    pub(super) const TECH_WALL_MID: f32 = TECH.wall[1];
    pub(super) const TECH_WALL_HIGH: f32 = TECH.wall[2];
    pub(super) const TECH_CEILING_ORIGIN: f32 = TECH.ceiling_origin;
    pub(super) const TECH_FLOOR_PADDING: f32 = TECH.floor_padding;
    pub(super) const TECH_CEILING_PADDING: f32 = TECH.ceiling_padding;
    pub(super) const CROUCH_RANGE: f32 = crate::policies::posture::AUTO_CROUCH_RANGE;
    pub(super) const CROUCH_HEIGHT: f32 = crate::policies::posture::AUTO_CROUCH_HEIGHT;
    pub(super) const AUTO_SPACING_ENGAGEMENT_RANGE: f32 = SPACING.engagement_range;
    pub(super) const AUTO_SPACING_ENGAGEMENT_HEIGHT: f32 = SPACING.engagement_height;
}

macro_rules! fields {
    ($($field:ident: $key:literal, $section:ident, $scope:ident, $format:ident,
        $default:expr, $bounds:expr => ($label:literal, $hint:literal)),* $(,)?) => {
        #[allow(non_camel_case_types)]
        enum FieldIndex { $($field),* }
        $(pub const $field: usize = FieldIndex::$field as usize;)*

        pub const COUNT: usize = [$($key),*].len();
        pub const KEYS: [&str; COUNT] = [$($key),*];
        pub const LABELS: [&str; COUNT] = [$($label),*];
        pub const HINTS: [&str; COUNT] = [$($hint),*];
        const DEFAULTS: [f32; COUNT] = [$($default),*];
        const FIELDS: [Field; COUNT] = [$(Field {
            section: Section::$section,
            scope: Scope::$scope,
            format: Format::$format,
            bounds: $bounds,
        }),*];
    };
}

include!(concat!(env!("OUT_DIR"), "/fighter_settings.rs"));

/// The two independent damage controls always use DI, then SDI.
pub const DAMAGE_STICKS: [usize; 2] = [AUTO_DI_DEFAULT, AUTO_SDI_DEFAULT];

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
    /// Rows in menu order within one group. Closed groups need no per-row checks.
    pub(crate) fn section_rows(section: usize) -> impl Iterator<Item = usize> {
        FIELDS.iter().enumerate().filter_map(move |(i, field)| {
            (field.section as usize == section && field.format != Format::Switch).then_some(i)
        })
    }

    /// Whether this tuning row is displayed and parsed as a frame count.
    pub fn frames(i: usize) -> bool {
        FIELDS
            .get(i)
            .is_some_and(|field| field.format == Format::Frames)
    }

    pub fn section(i: usize) -> usize {
        FIELDS
            .get(i)
            .map_or(Section::Movement, |field| field.section) as usize
    }

    pub fn visible(kind: i32, i: usize) -> bool {
        let Some(field) = FIELDS.get(i) else {
            return false;
        };
        match field.scope {
            Scope::All => true,
            Scope::Binding => false,
            Scope::Reflect => crate::fighters::game_and_watch::supports(kind),
            Scope::Counter => crate::fighters::lucina::supports(kind),
            Scope::Crouch => crate::config::button_bindings::Mode::IdleCrouch.supports(kind),
        }
    }

    pub(crate) fn editable_number(&self, kind: i32, i: usize, reflect_available: bool) -> bool {
        Self::visible(kind, i)
            && !Self::is_bool(i)
            && (FIELDS[i].scope != Scope::Reflect
                || reflect_available && self.0[REFLECT_DEFAULT].is_some())
    }

    pub fn is_bool(i: usize) -> bool {
        FIELDS
            .get(i)
            .is_some_and(|field| field.format == Format::Switch)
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
    /// Resolves the selected wall-out attacks and their bounded coverage.
    pub fn auto_spacing(&self, kind: i32) -> crate::policies::auto_spacing::Config {
        use crate::policies::auto_spacing::Config;
        Config {
            tilt_stick: Config::BASE.tilt_stick,
            poke: self.get(AUTO_SPACING_POKE) as u8,
            aerial: self.get(AUTO_SPACING_AERIAL) as u8,
            engagement_range: self.get(AUTO_SPACING_ENGAGEMENT_RANGE),
            engagement_height: self.get(AUTO_SPACING_ENGAGEMENT_HEIGHT),
            fighter_kind: kind,
        }
    }
    /// Convert fighter-local attack coverage once for ranking and selection.
    pub fn live_spacing(
        &self,
        kind: i32,
        scale: f32,
    ) -> Option<crate::policies::auto_spacing::Config> {
        if !(0.01..=10.).contains(&scale) {
            return None;
        }
        let mut config = self.auto_spacing(kind);
        config.engagement_range *= scale;
        config.engagement_height *= scale;
        Some(config)
    }

    /// Incoming reach is already in world units. Scale only the defender's allowances.
    pub fn grab_dodge_body(&self, scale: f32) -> Option<[f32; 2]> {
        if !(0.01..=10.).contains(&scale) {
            return None;
        }
        Some([
            (self.get(GRAB_DODGE_PADDING) * scale).min(MAX_GRAB_DODGE_PADDING),
            (self.get(GRAB_DODGE_HEIGHT) * scale).min(MAX_GRAB_DODGE_HEIGHT),
        ])
    }

    pub fn damage_sticks(&self, defaults: [bool; 2]) -> [bool; 2] {
        std::array::from_fn(|i| self.0[DAMAGE_STICKS[i]].map_or(defaults[i], |v| v == 1.0))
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
            crate::fighters::fighter_data::ordinary_grab(
                kind,
                crate::fighters::native_states::CATCH,
            )
            .and_then(|grab| grab.reach)
            .unwrap_or(0.)
        };
        base * scale
    }
    /// Use the existing specialist dimensions for all defenses on that
    /// fighter. Scale is applied once when reading the live fighter.
    pub fn defense_envelope(&self, kind: i32) -> crate::policies::autopilot_guard::Envelope {
        use crate::fighters::fighter_kinds::{LUCINA, MR_GAME_AND_WATCH};
        use crate::policies::autopilot_guard::Envelope;
        let base = Envelope::BASE;
        let [width, height, depth] = match kind {
            LUCINA | MR_GAME_AND_WATCH => [5., 16., 5.],
            _ => [base.half_width, base.height, base.half_depth],
        };
        Envelope {
            half_width: self.value(SHIELD_BODY_HALF_WIDTH, width),
            height: self.value(SHIELD_BODY_HEIGHT, height),
            half_depth: self.value(SHIELD_BODY_HALF_DEPTH, depth),
            forecast: self.get(SHIELD_FORECAST),
            ..base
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
    /// A zero dimension is a legacy reset value, never a usable probe.
    pub fn body_dimension(i: usize) -> bool {
        FIELDS
            .get(i)
            .is_some_and(|field| field.format == Format::Body)
    }

    /// Inclusive file limits and menu increment.
    pub fn bounds(i: usize) -> (f32, f32, f32) {
        FIELDS.get(i).map_or((1., 150., 0.5), |field| field.bounds)
    }

    fn checked_value(i: usize, value: f32) -> Result<Option<f32>, String> {
        let key = KEYS[i];
        let (lo, hi, _) = Self::bounds(i);
        if !value.is_finite() {
            return Err(format!("{key}: expected a finite value"));
        }
        if Self::is_bool(i) && value != 0. && value != 1. {
            return Err(format!("{key}: expected a boolean setting"));
        }
        if !(lo..=hi).contains(&value) || FIELDS[i].format == Format::Choice && value.fract() != 0.
        {
            return Err(format!("{key}: must be {lo}..{hi}"));
        }
        // A zero body dimension in older files restores the default.
        Ok((value != 0. || !Self::body_dimension(i)).then_some(value))
    }

    pub(crate) fn saved_value(&self, i: usize) -> Result<Option<f32>, String> {
        match self.0[i] {
            Some(value) => Self::checked_value(i, value),
            None => Ok(None),
        }
    }

    /// Older specialist settings supply missing body dimensions only on
    /// the fighter that used them. Explicit shared dimensions take priority.
    pub(crate) fn legacy_body_key(kind: i32, key: &str) -> Option<&'static str> {
        let suffix = if crate::fighters::lucina::supports(kind) {
            key.strip_prefix("counter_")?
        } else if crate::fighters::game_and_watch::supports(kind) {
            key.strip_prefix("reflect_")?
        } else {
            return None;
        };
        match suffix {
            "half_width" => Some(KEYS[SHIELD_BODY_HALF_WIDTH]),
            "height" => Some(KEYS[SHIELD_BODY_HEIGHT]),
            "half_depth" => Some(KEYS[SHIELD_BODY_HALF_DEPTH]),
            _ => None,
        }
    }

    /// Parses and saves one named per-fighter tuning override.
    pub fn set(&mut self, key: &str, text: &str) -> Result<(), String> {
        if RETIRED_KEYS.contains(&key) {
            return Ok(());
        }
        let i = KEYS
            .iter()
            .position(|&name| name == key)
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
        self.0[i] = Self::checked_value(i, value)?;
        Ok(())
    }
    /// Returns the resolved tuning values.
    pub fn values(s: AssistSettings) -> Values {
        let mut values = DEFAULTS;
        let body = Self::default().defense_envelope(s.fighter_kind);
        values[SHIELD_BODY_HALF_WIDTH] = body.half_width;
        values[SHIELD_BODY_HEIGHT] = body.height;
        values[SHIELD_BODY_HALF_DEPTH] = body.half_depth;
        values[GRAB_RANGE] = s.fighter.grab.standing_range;
        values[STAND_DISTANCE] = s.stand_distance;
        values[AUTO_GRAB_CLOSE] = s.fighter.grab.standing_range;
        values[TILT_TURN_DOWN] = f32::from(tilt_turn_down_default(s.fighter_kind));
        values[AUTO_WALK_DEFAULT] = f32::from(s.auto_walk);
        values[AUTO_WALK_LEDGE_PERCENT] = s.auto_walk_ledge_percent;
        Values(values)
    }
    /// Applies saved per-fighter overrides to the runtime assistance settings.
    pub fn apply(self, mut s: AssistSettings) -> AssistSettings {
        if let Some(value) = self.0[GRAB_RANGE] {
            s.fighter.grab.standing_range = value;
        }
        if let Some(value) = self.0[STAND_DISTANCE] {
            s.stand_distance = value;
        }
        if let Some(value) = self.0[AUTO_WALK_DEFAULT] {
            s.auto_walk = value == 1.;
        }
        if let Some(value) = self.0[AUTO_WALK_LEDGE_PERCENT] {
            s.auto_walk_ledge_percent = value;
        }
        s
    }
}

#[cfg(test)]
#[path = "../../tests/unit/fighter_tuning_overrides.rs"]
mod tests;
