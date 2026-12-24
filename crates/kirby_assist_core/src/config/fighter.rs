//! Input-policy overrides only. Never writes native fighter parameters.
//! Stable menu/file fields and their policy conversion share this module.
//! `Tuning` applies overrides with the shared `DEFAULTS` fallbacks.
use crate::assistance::posture;
use crate::fighters::fighter_profiles::tilt_turn_down_default;
use crate::config::settings::AssistSettings;

// Runtime checks use the same limits as the editor.
pub const MIN_GRAB_DODGE_LOOKAHEAD_FRAMES: f32 = FIELDS[GRAB_DODGE_LOOKAHEAD].bounds.0;
pub const MAX_GRAB_DODGE_LOOKAHEAD_FRAMES: f32 = FIELDS[GRAB_DODGE_LOOKAHEAD].bounds.1;
#[derive(Clone, Copy)]
enum Section {
    Grab,
    Shield,
    Tilts,
    Spacing,
    Movement,
}
pub const SECTIONS: [&str; 5] =
    ["Grab and dodge", "Shield", "Tilts", "Spacing", "Movement"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    All,
    Trip,
    Fair,
    Binding,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Frames,
    Switch,
    Choice,
}

struct Field {
    section: Section,
    scope: Scope,
    format: Format,
    bounds: (f32, f32, f32),
}

mod base {
    pub(super) const GRAB_DODGE_LOOKAHEAD: f32 = crate::assistance::spot_dodge::LOOKAHEAD;
    pub(super) const SHIELD_HOLD: f32 = 0.;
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
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tuning(
    /// Per-field optional tuning overrides in schema order.
    #[serde(with = "serde_big_array::BigArray")]
    pub [Option<f32>; COUNT],
);
/// Resolved numeric tuning values after defaults and fighter overrides are applied.
#[derive(Clone, Copy)]
pub struct Values(
    /// Fully resolved tuning values in schema order.
    pub [f32; COUNT],
);
impl Default for Values {
    /// Start from the same schema defaults used by the runtime.
    fn default() -> Self {
        Self(DEFAULTS)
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
    pub fn value(&self, index: usize, fallback: f32) -> f32 {
        self.0[index].unwrap_or(fallback)
    }
    /// The override, or this row's shared fixed default.
    pub fn get(&self, index: usize) -> f32 {
        self.value(index, DEFAULTS[index])
    }
    /// Rows in menu order within one group. Closed groups need no per-row checks.
    pub(crate) fn section_rows(section: usize) -> impl Iterator<Item = usize> {
        FIELDS.iter().enumerate().filter_map(move |(index, field)| {
            (field.section as usize == section && field.format != Format::Switch).then_some(index)
        })
    }

    /// Whether this tuning row is displayed and parsed as a frame count.
    pub fn frames(index: usize) -> bool {
        FIELDS.get(index).is_some_and(|field| field.format == Format::Frames)
    }

    pub fn section(index: usize) -> usize {
        FIELDS.get(index).map_or(Section::Movement, |field| field.section) as usize
    }

    pub fn visible(kind: i32, index: usize) -> bool {
        let Some(field) = FIELDS.get(index) else {
            return false;
        };
        match field.scope {
            Scope::All => true,
            Scope::Binding => false,
            Scope::Trip => crate::fighters::kirby::supports_trip_followup(kind),
            Scope::Fair => crate::fighters::kirby::supports_fair_followup(kind),
        }
    }

    pub fn editor_visible(kind: i32, index: usize) -> bool {
        Self::visible(kind, index) || matches!(index, TILT_TURN_DOWN | TILT_TURN_FORWARD | TILT_TURN_UP)
    }

    pub(crate) fn editable_number(&self, kind: i32, index: usize) -> bool {
        Self::visible(kind, index)
            && !Self::is_bool(index)
    }

    pub fn is_bool(index: usize) -> bool {
        FIELDS.get(index).is_some_and(|field| field.format == Format::Switch)
    }

    /// Resolves which physical C-stick tilts should face the opponent.
    pub fn tilt_turn(self, kind: i32) -> posture::TiltSettings {
        posture::TiltSettings {
            down: self.value(TILT_TURN_DOWN, f32::from(tilt_turn_down_default(kind))) == 1.0,
            forward: self.get(TILT_TURN_FORWARD) == 1.0,
            up: self.get(TILT_TURN_UP) == 1.0,
        }
    }
    /// Resolves the selected wall-out attacks and their bounded coverage.
    pub fn auto_spacing(&self, kind: i32) -> crate::assistance::auto_spacing::Config {
        use crate::assistance::auto_spacing::Config;
        Config {
            tilt_stick: Config::BASE.tilt_stick,
            poke: self.get(AUTO_SPACING_POKE) as u8,
            aerial: self.get(AUTO_SPACING_AERIAL) as u8,
            fighter_kind: kind,
        }
    }
    pub fn live_spacing(&self, kind: i32, scale: f32) -> Option<crate::assistance::auto_spacing::Config> {
        (0.01..=10.).contains(&scale).then(|| self.auto_spacing(kind))
    }

    pub fn damage_sticks(&self, defaults: [bool; 2]) -> [bool; 2] {
        std::array::from_fn(|i| self.0[DAMAGE_STICKS[i]].map_or(defaults[i], |v| v == 1.0))
    }

    /// Frames ahead used to predict an ordinary grab before spot-dodging.
    pub fn dodge_lookahead(&self) -> f32 {
        self.get(GRAB_DODGE_LOOKAHEAD)
    }
    pub fn defense_envelope(&self, _kind: i32) -> crate::assistance::autopilot_guard::Envelope {
        use crate::assistance::autopilot_guard::Envelope;
        Envelope { forecast: self.get(SHIELD_FORECAST) }
    }

    /// Inclusive file limits and menu increment.
    pub fn bounds(index: usize) -> (f32, f32, f32) {
        FIELDS.get(index).map_or((1., 150., 0.5), |field| field.bounds)
    }

    fn checked_value(index: usize, value: f32) -> Result<Option<f32>, String> {
        let key = KEYS[index];
        let field = &FIELDS[index];
        let (minimum, maximum, _) = field.bounds;
        if !value.is_finite() {
            return Err(format!("{key}: expected a finite value"));
        }
        if field.format == Format::Switch && value != 0. && value != 1. {
            return Err(format!("{key}: expected a boolean setting"));
        }
        if !(minimum..=maximum).contains(&value) || field.format == Format::Choice && value.fract() != 0. {
            return Err(format!("{key}: must be {minimum}..{maximum}"));
        }
        Ok(Some(value))
    }

    pub(crate) fn saved_value(&self, index: usize) -> Result<Option<f32>, String> {
        match self.0[index] {
            Some(value) => Self::checked_value(index, value),
            None => Ok(None),
        }
    }

    /// Parses and saves one named per-fighter tuning override.
    pub fn set(&mut self, key: &str, text: &str) -> Result<(), String> {
        self.set_checked(None, key, text)
    }

    pub(crate) fn set_for_fighter(&mut self, kind: i32, key: &str, text: &str) -> Result<(), String> {
        self.set_checked(Some(kind), key, text)
    }

    fn set_checked(&mut self, kind: Option<i32>, key: &str, text: &str) -> Result<(), String> {
        let index = KEYS
            .iter()
            .position(|&name| name == key)
            .ok_or_else(|| format!("unknown fighter setting {key}"))?;
        if matches!(FIELDS[index].scope, Scope::Trip | Scope::Fair) && kind.is_some_and(|kind| !Self::visible(kind, index)) {
            return Err(format!("unknown fighter setting {key}"));
        }
        if self.0[index].is_some() {
            return Err(format!("duplicate fighter setting {key}"));
        }
        let value = if Self::is_bool(index) {
            match text {
                "true" => 1.0,
                "false" => 0.0,
                _ => return Err(format!("{key}: expected true or false")),
            }
        } else {
            text.parse::<f32>().map_err(|_| format!("{key}: expected a number"))?
        };
        self.0[index] = Self::checked_value(index, value)?;
        Ok(())
    }
    /// Returns the resolved tuning values.
    pub fn values(settings: AssistSettings) -> Values {
        let mut values = DEFAULTS;
        values[TILT_TURN_DOWN] = f32::from(tilt_turn_down_default(settings.fighter_kind));
        Values(values)
    }

}

#[cfg(test)]
#[path = "../../tests/unit/fighter_tuning_overrides.rs"]
mod tests;
