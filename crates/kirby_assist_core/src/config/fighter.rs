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

const SWITCH: (f32, f32, f32) = (0., 1., 1.);
const SHIELD: crate::policies::autopilot_guard::Envelope =
    crate::policies::autopilot_guard::Envelope::BASE;
const SPACING: crate::policies::auto_spacing::Config = crate::policies::auto_spacing::Config::BASE;
const TECH: crate::shared::survival::tech_prediction::Body =
    crate::shared::survival::tech_prediction::Body::BASE;

// Order determines stable menu IDs. Append new fields and select their section explicitly.
// Each row declares key, section, scope, format, fallback, (min, max, step) and menu text.
// Fighter and universal defaults are resolved in Tuning::values.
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

fields! {
    GRAB_RANGE: "grab_range", Grab, All, Number, 0., (1., 60., 0.5) =>
        ("Standing grab reach (units)",
         "Grab reach at normal size for recipes, spacing and grab warnings. The observed grab type determines timing. Live fighter scale adjusts reach."),
    STAND_DISTANCE: "stand_distance", Movement, All, Number, 0., (1., 150., 0.5) =>
        ("Auto Walk: ledge stop distance (units)",
         "Minimum clearance from the observed ledge for manual Auto Walk movement. This does not position you automatically or change recipe inputs."),
    GRAB_DODGE_DEFAULT: "grab_dodge_default", Grab, All, Switch, 1., SWITCH =>
        ("Grab avoidance at startup",
         "Sets Grab Dodge at startup. Spacing allows the configured follow-up after a confirmed dodge. Holding Counter suppresses the follow-up."),
    OUT_OF_SHIELD_DEFAULT: "out_of_shield_default", Shield, All, Switch, 1., SWITCH =>
        ("Out of Shield at startup",
         "Sets the initial Out of Shield switch for shield grabs and configured backup responses."),
    GRAB_DODGE_LOOKAHEAD: "grab_dodge_lookahead", Grab, All, Frames, crate::policies::spot_dodge::LOOKAHEAD, (MIN_GRAB_DODGE_LOOKAHEAD_FRAMES, MAX_GRAB_DODGE_LOOKAHEAD_FRAMES, 0.5) =>
        ("Grab dodge forecast frames",
         "Forecast ordinary grab contact this many frames ahead. Controller delay is added up to a total of 8 frames."),
    SHIELD_BODY_HALF_WIDTH: "shield_body_half_width", Shield, All, Body, SHIELD.half_width, (0., 40., 0.5) =>
        ("Body half-width (units)",
         "Fallback for shield, counter and reflect on unsupported layouts. Live fighter scale applies."),
    SHIELD_BODY_HEIGHT: "shield_body_height", Shield, All, Body, SHIELD.height, (0., 60., 0.5) =>
        ("Body height (units)",
         "Fallback height at normal size when the native hurtbox layout is unsupported."),
    SHIELD_BODY_HALF_DEPTH: "shield_body_half_depth", Shield, All, Body, SHIELD.half_depth, (0., 40., 0.5) =>
        ("Body half-depth (units)",
         "Fallback depth at normal size when the native hurtbox layout is unsupported."),
    SHIELD_FORECAST: "shield_forecast", Shield, All, Frames, 5., (0., 10., 0.5) =>
        ("Shield forecast (frames)",
         "Shield against incoming hitboxes and predicted strikes within four frames plus input delay, limited by this forecast."),
    SHIELD_HOLD: "shield_hold", Shield, All, Frames, crate::policies::autopilot_guard::HOLD_FRAMES, (0., 20., 0.5) =>
        ("Shield release delay (frames)",
         "Extra frames to hold shield after the last incoming hitbox clears."),
    GRAB_DODGE_PADDING: "grab_dodge_padding", Grab, All, Number, DEFAULT_GRAB_DODGE_PADDING, (0., MAX_GRAB_DODGE_PADDING, 0.5) =>
        ("Grab dodge: body padding",
         "Scaled horizontal allowance for startup estimates. Active grab capsules take priority."),
    GRAB_DODGE_HEIGHT: "grab_dodge_height", Grab, All, Number, DEFAULT_GRAB_DODGE_HEIGHT, (0., MAX_GRAB_DODGE_HEIGHT, 0.5) =>
        ("Grab dodge: height tolerance",
         "Scaled vertical allowance for startup estimates. Active grab capsules take priority."),
    TECH_HALF_WIDTH: "tech_half_width", Tech, All, Number, TECH.half_width, (0., 30., 0.5) =>
        ("Tech probes: half-width",
         "Horizontal collision-probe offset from your root in game units. Increase to check a wider body; decrease for narrower checks. Never changes native tech eligibility."),
    TECH_FLOOR_ORIGIN: "tech_floor_origin", Tech, All, Number, TECH.floor_origin, (0., 40., 0.5) =>
        ("Tech probes: floor origin Y",
         "Floor-probe starting height above your root in game units. Increase to start farther above the floor; decrease to start closer. Affects predicted collision timing, not native tech windows."),
    TECH_WALL_LOW: "tech_wall_low", Tech, All, Number, TECH.wall[0], (0., 40., 0.5) =>
        ("Tech probes: low wall Y",
         "Lowest wall-probe height above your root in game units. Increase to test higher wall contact; decrease to test lower contact."),
    TECH_WALL_MID: "tech_wall_mid", Tech, All, Number, TECH.wall[1], (0., 40., 0.5) =>
        ("Tech probes: middle wall Y",
         "Middle wall-probe height above your root in game units. Increase/decrease to shift the middle wall-contact sample up/down."),
    TECH_WALL_HIGH: "tech_wall_high", Tech, All, Number, TECH.wall[2], (0., 60., 0.5) =>
        ("Tech probes: high wall Y",
         "Highest wall-probe height above your root in game units. Increase to detect higher wall contact; decrease for lower contact."),
    TECH_CEILING_ORIGIN: "tech_ceiling_origin", Tech, All, Number, TECH.ceiling_origin, (0., 60., 0.5) =>
        ("Tech probes: ceiling origin Y",
         "Ceiling-probe starting height above your root in game units. Increase to start nearer overhead surfaces; decrease to start lower."),
    TECH_FLOOR_PADDING: "tech_floor_padding", Tech, All, Number, TECH.floor_padding, (0., 15., 0.5) =>
        ("Tech probes: floor extra reach",
         "Extra downward floor-probe reach in game units. Increase to detect floor contacts farther below; decrease for tighter contact prediction. Does not allow techs outside native eligibility."),
    TECH_CEILING_PADDING: "tech_ceiling_padding", Tech, All, Number, TECH.ceiling_padding, (0., 15., 0.5) =>
        ("Tech probes: ceiling extra reach",
         "Extra upward ceiling-probe reach in game units. Increase to detect ceilings farther above; decrease for tighter contact prediction. Does not extend native tech windows."),
    CROUCH_RANGE: "crouch_range", Movement, Crouch, Number, crate::policies::posture::AUTO_CROUCH_RANGE, (0., 150., 0.5) =>
        ("Kirby crouch: horizontal opponent gap (units)",
         "Horizontal opponent-gap limit in game units for Kirby automatic crouch. Increase to crouch around farther opponents; decrease for closer opponents only."),
    CROUCH_HEIGHT: "crouch_height", Movement, Crouch, Number, crate::policies::posture::AUTO_CROUCH_HEIGHT, (0., 100., 0.5) =>
        ("Kirby crouch: vertical opponent gap (units)",
         "Vertical opponent-gap limit in game units for Kirby automatic crouch. Increase to include larger height differences; decrease for similar heights."),
    AUTO_GRAB_CLOSE: "auto_grab_close_range", Grab, All, Number, 0., (0., 150., 0.5) =>
        ("Shield grab range override (units)",
         "Overrides the scaled standing grab range in world units. Reset to inherit the standing reach. Authored recipes retain their limits."),
    REFLECT_DEFAULT: "reflect_default", Reflect, Reflect, Switch, 0., SWITCH =>
        ("Auto-reflect at startup",
         "ON enables this fighter's supported projectile reflection/absorption helper; OFF disables it. Unsupported fighters do not receive a reflector. Suppressed while auto spacing runs."),
    REFLECT_STARTUP: "reflect_startup", Reflect, Reflect, Frames, MIN_GAMEWATCH_REFLECT_STARTUP_FRAMES, (MIN_GAMEWATCH_REFLECT_STARTUP_FRAMES, 30., 1.) =>
        ("Reflect: startup frames",
         "Game frames until the reflector/absorber becomes active. Increase to request earlier before projectile contact; decrease only if real startup is faster. Game & Watch remains at least six native frames."),
    REFLECT_MARGIN: "reflect_margin", Reflect, Reflect, Frames, DEFAULT_REFLECT_MARGIN_FRAMES, (0., 8., 1.) =>
        ("Reflect: early margin",
         "Extra game frames of early warning beyond predicted contact and native startup. Increase to begin reflection earlier; decrease to react later. No extra waiting action is inserted."),
    REFLECT_MAX_HOLD: "reflect_max_hold", Reflect, Reflect, Frames, DEFAULT_REFLECT_MAX_HOLD_FRAMES, (6., 120., 1.) =>
        ("Reflect: maximum hold frames",
         "Maximum game frames to hold one confirmed reflector. Increase for a longer hold; decrease to release sooner. Missing threats, capture and interruptions can release earlier."),
    TILT_TURN_DOWN: "tilt_turn_down", Tilts, Binding, Switch, 0., SWITCH =>
        ("Tilt face: down",
         "ON aims recognized manual down tilts toward the tracked opponent; OFF keeps your direction. C-stick correction requires auto_turn_tilts_c_stick_tilt_mapping. Full A-stick flicks remain physical until a tilt is confirmed. No startup or physics changes."),
    TILT_TURN_FORWARD: "tilt_turn_forward", Tilts, Binding, Switch, 0., SWITCH =>
        ("Tilt face: forward",
         "ON aims recognized manual forward tilts toward the tracked opponent; OFF keeps your direction. C-stick correction requires auto_turn_tilts_c_stick_tilt_mapping. Ambiguous A-stick smash flicks remain physical. No reach or startup changes."),
    TILT_TURN_UP: "tilt_turn_up", Tilts, Binding, Switch, 0., SWITCH =>
        ("Tilt face: up",
         "ON aims recognized manual up tilts toward the tracked opponent; OFF keeps your direction. C-stick correction requires auto_turn_tilts_c_stick_tilt_mapping. Ambiguous A-stick smash flicks remain physical. No reach or startup changes."),
    COUNTER_STARTUP: "counter_startup", Counter, Counter, Frames, 6., (1., 30., 1.) =>
        ("Counter: startup frames",
         "Estimated frames before the native counter becomes active. Increase to request earlier; decrease only if native startup is actually faster. This never changes the move's real startup."),
    COUNTER_MARGIN: "counter_margin", Counter, Counter, Frames, 2., (0., 10., 1.) =>
        ("Counter: early margin",
         "Extra forecast frames before predicted incoming attack/projectile contact. Increase for earlier reactions; decrease to react later. Does not enable counters without a detected threat."),
    AUTO_DI_DEFAULT: "auto_di_default", Movement, All, Switch, 0., SWITCH =>
        ("Auto DI (experimental)",
         "Experimental input-only DI with observed blast bounds; not terrain-aware or guaranteed survival. Default OFF."),
    AUTO_SDI_DEFAULT: "auto_sdi_default", Movement, All, Switch, 0., SWITCH =>
        ("Auto SDI (experimental)",
         "Experimental input-only SDI with observed blast bounds and attacker direction. Default OFF."),
    AUTO_SPACING_ENGAGEMENT_RANGE: "auto_spacing_engagement_range", Spacing, All, Number, SPACING.engagement_range, (0., 150., 0.5) =>
        ("Spacing: estimated attack reach (units)",
         "Estimated reach at normal size. Fighter scale adjusts reach at runtime. Zero disables spacing attacks. The mod checks move timing, readiness and cross-axis coverage."),
    COUNTER_AIM_AFTER_ACTIVATION: "counter_aim_after_activation", Counter, Counter, Switch, 0., SWITCH =>
        ("Counter: aim after activation",
         "Lucina only: aim toward the tracked attacker after native counter stance starts, stopping before retaliation. Controller input only; native turnaround is not guaranteed."),
    AUTO_SPACING_ENGAGEMENT_HEIGHT: "auto_spacing_engagement_height", Spacing, All, Number, SPACING.engagement_height, (0., 100., 0.5) =>
        ("Spacing: estimated cross-axis coverage (units)",
         "Estimated coverage across the attack axis at normal size. Fighter scale adjusts coverage at runtime. Missing aerial physics blocks predictive attacks."),
    AUTO_WALK_DEFAULT: "auto_walk_default", Movement, All, Switch, 1., SWITCH =>
        ("Auto Walk at startup",
         "Enable the movement-only manual stick cap in held ledge mode. Attack and recipe inputs are untouched."),
    AUTO_WALK_LEDGE_PERCENT: "auto_walk_ledge_percent", Movement, All, Number, 35., (0., 100., 1.) =>
        ("Auto Walk: ledge stick cap %",
         "Maximum manual horizontal stick magnitude in held ledge mode. 0 is neutral; 100 preserves full physical movement."),
    AUTO_SPACING_POKE: "auto_spacing_poke", Spacing, All, Choice, 0., (0., 3., 1.) =>
        ("Spacing: ground attack",
         "Automatic picks a tilt by timing and position. A selected tilt is used exclusively, including during punishes."),
    AUTO_SPACING_AERIAL: "auto_spacing_aerial", Spacing, All, Choice, 0., (0., 5., 1.) =>
        ("Spacing: air attack",
         "Fair / Bair attacks toward the opponent using current facing. A single selected aerial never falls back to another attack."),
}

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
