//! Normalize game facts into small Rust values that policy can understand.
//! Scenario names describe observations, not game commands. Most variants are
//! extension points; the current live adapter publishes Clatter and Tech only.
//!
//! Traits at the bottom define a contract for the generic runtime/examples.
//! They do not automatically read game memory or install native callbacks.

/// simple label that tells the generic assist engine what it knows about the fighter
/// It allows the engine to differentiate between known fighters, unknown fighters, and Kirby specifically.
/// ***
/// Need to analyse more, may be extended in the future to include other specific fighters and unique modes/modifiers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FighterKind {
    /// `Kirby` option in the `FighterKind` Smash policy state.
    Kirby,
    /// `Other` option in the `FighterKind` Smash policy state.
    Other,
    /// `Unknown` option in the `FighterKind` Smash policy state.
    Unknown,
}

/// A normalized situation that can activate an assistance rule.
/// The priority order follows the Training Modpack's public mash selection
/// flow: specific defensive situations win over broad grounded/airborne ones.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Scenario {
    /// `Tech` option in the `Scenario` Smash policy state.
    Tech,
    /// `Clatter` option in the `Scenario` Smash policy state.
    Clatter,
    /// `Tumble` option in the `Scenario` Smash policy state.
    Tumble,
    /// `Hitstun` option in the `Scenario` Smash policy state.
    Hitstun,
    /// `Parry` option in the `Scenario` Smash policy state.
    Parry,
    /// `Footstool` option in the `Scenario` Smash policy state.
    Footstool,
    /// `Landing` option in the `Scenario` Smash policy state.
    Landing,
    /// `Ledge` option in the `Scenario` Smash policy state.
    Ledge,
    /// `Grounded` option in the `Scenario` Smash policy state.
    Grounded,
    /// `Airborne` option in the `Scenario` Smash policy state.
    Airborne,
    // Sentinel for an unused observation/rule slot; it is not an active tool.
    #[default]
    /// `None` option in the `Scenario` Smash policy state.
    None,
}

impl Scenario {
    /// Lower values have higher precedence when multiple samples are active.
    pub const fn priority(self) -> u8 {
        match self {
            Self::Tech => 0,
            Self::Clatter => 1,
            Self::Tumble => 2,
            Self::Hitstun => 3,
            Self::Parry => 4,
            Self::Footstool => 5,
            Self::Landing => 6,
            Self::Ledge => 7,
            Self::Grounded => 8,
            Self::Airborne => 9,
            Self::None => u8::MAX,
        }
    }
}

/// A situation supplied by a live or pretend game-state adapter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
// Age belongs to a particular occurrence, not match time: active -> inactive
// -> active restarts at zero. The live ScenarioCounter implements that contract.
///
pub struct ScenarioSample {
    /// Runtime scenario value used by ScenarioSample..
    pub scenario: Scenario,
    /// Frame zero is the first frame in this scenario.
    pub frames_active: u32,
}

impl ScenarioSample {
    /// `EMPTY` is a configuration value used by the Smash runtime.
    pub const EMPTY: Self = Self {
        scenario: Scenario::None,
        frames_active: 0,
    };

    /// Constructs a new value with the type’s initial state.
    pub const fn new(scenario: Scenario, frames_active: u32) -> Self {
        Self {
            scenario,
            frames_active,
        }
    }
}

/// A small snapshot with room for overlapping conditions (for example, tumble
/// and hitstun). The engine chooses the highest-priority active scenario.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FighterObservation {
    /// active-frame or active-state data.
    pub active: [ScenarioSample; Self::MAX_SAMPLES],
}

impl FighterObservation {
    /// Sets the upper bound for samples.
    pub const MAX_SAMPLES: usize = 3;

    /// `EMPTY` is a configuration value used by the Smash runtime.
    pub const EMPTY: Self = Self {
        active: [ScenarioSample::EMPTY; Self::MAX_SAMPLES],
    };

    /// Returns the `one` result.
    pub const fn one(scenario: Scenario, frames_active: u32) -> Self {
        Self {
            active: [
                ScenarioSample::new(scenario, frames_active),
                ScenarioSample::EMPTY,
                ScenarioSample::EMPTY,
            ],
        }
    }

    // Return the sample WITH its age; choosing only its name would lose the
    // timing information needed by delayed/pulsing rules.
    /// Returns an optional `highest_priority` value.
    pub fn highest_priority(self) -> Option<ScenarioSample> {
        self.active
            .into_iter()
            .filter(|sample| sample.scenario != Scenario::None)
            .min_by_key(|sample| sample.scenario.priority())
    }
}

impl Default for FighterObservation {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self::EMPTY
    }
}

/// Facts that must be established before the engine may propose an action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RunContext {
    /// Runtime is locally human controlled value used by RunContext..
    pub is_locally_human_controlled: bool,
    /// Runtime fighter value used by RunContext..
    pub fighter: FighterKind,
}

// Compiled only by cargo test on the host; these assertions are not live
// Switch logging or gameplay callbacks. Add regressions here for new behavior.
#[cfg(test)]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/observations_state.rs"));
