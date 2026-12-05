//! Declarative rules: what situation activates a tool, when it fires, and what
//! logical input it requests. These types neither detect game state nor install
//! hooks. Shared text settings are parsed in live_input.rs; fighter
//! response functions are compiled Rust registrations.
//!
//! Extending the Scenario enum also requires updating its priority and this
//! fixed rule capacity; adding a new field alone does not wire a new live tool.
use crate::shared::controller::input::InputRecipe;
use crate::shared::observations::state::FighterKind;
use crate::shared::observations::state::RunContext;
use crate::shared::observations::state::Scenario;

/// Maximum number of scenarios that can be configured without a heap allocator.
pub const MAX_SCENARIO_RULES: usize = 10;

/// Experimental DI/SDI support; independent runtime preferences default OFF.
pub const AUTO_DAMAGE_STICK_ENABLED: bool = true;

/// Top-level configuration. Rules are disabled by default.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AssistConfig {
    /// Stores whether `AssistConfig` is enabled.
    pub enabled: bool,
    /// Runtime scope value used by AssistConfig..
    pub scope: AssistScope,
    // Fixed-size storage avoids allocating a vector whenever policy is evaluated.
    /// Runtime rules value used by AssistConfig..
    pub rules: [ScenarioRule; MAX_SCENARIO_RULES],
}

impl Default for AssistConfig {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            enabled: false,
            scope: AssistScope::default(),
            rules: [ScenarioRule::DISABLED; MAX_SCENARIO_RULES],
        }
    }
}

impl AssistConfig {
    /// Replaces the matching rule, or uses the first empty slot.
    /// Returns `false` for `Scenario::None` or when no empty slot remains.
    /// Disabled rules retain their settings until explicitly removed.
    pub fn set_rule(&mut self, rule: ScenarioRule) -> bool {
        if rule.scenario == Scenario::None {
            return false;
        }

        // Search existing entries first to avoid duplicates; `Scenario::None`
        // marks an empty slot.
        let position = |scenario| self.rules.iter().position(|r| r.scenario == scenario);
        let Some(slot) = position(rule.scenario).or_else(|| position(Scenario::None)) else {
            return false;
        };
        self.rules[slot] = rule;
        true
    }

    /// Returns mutable access to the configured rule for the requested scenario.
    fn rule_mut(&mut self, scenario: Scenario) -> Option<&mut ScenarioRule> {
        if scenario == Scenario::None {
            return None;
        }
        self.rules.iter_mut().find(|rule| rule.scenario == scenario)
    }

    /// Toggle a tool without losing its recipe or timing.
    pub fn set_rule_enabled(&mut self, scenario: Scenario, enabled: bool) -> bool {
        self.rule_mut(scenario)
            .map(|rule| rule.enabled = enabled)
            .is_some()
    }

    /// Remove a tool and free its configuration slot.
    pub fn remove_rule(&mut self, scenario: Scenario) -> bool {
        self.rule_mut(scenario)
            .map(|rule| *rule = ScenarioRule::DISABLED)
            .is_some()
    }

    // Disabled entries are intentionally ignored, but retain their settings so
    // toggling a tool back on does not discard its timing/custom recipe.
    /// Returns the enabled rule configured for the requested scenario.
    pub fn rule_for(&self, scenario: Scenario) -> Option<ScenarioRule> {
        self.rules
            .iter()
            .copied()
            .find(|rule| rule.enabled && rule.scenario == scenario)
    }
}

/// Select which fighter/controller may receive assistance, in any game mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AssistScope {
    /// Controls whether `AssistScope` requires local human control.
    pub require_locally_human_controlled: bool,
    /// Controls whether `AssistScope` requires Kirby.
    pub require_kirby: bool,
}

impl AssistScope {
    // `!flag || condition` means "only require condition when flag is true".
    // This scope is independent of game mode; the live adapter separately
    // validates its supported native controller/fighter before using the engine.
    /// Returns whether the supplied context is permitted by this scope.
    pub fn allows(self, context: RunContext) -> bool {
        (!self.require_locally_human_controlled || context.is_locally_human_controlled)
            && (!self.require_kirby || context.fighter == FighterKind::Kirby)
    }
}

impl Default for AssistScope {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            require_locally_human_controlled: true,
            require_kirby: false,
        }
    }
}

/// The action to take after a rule's timing condition has been met.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScenarioAction {
    /// One logical controller frame, merged with the human player's frame.
    ControllerRecipe(
        /// Carries the logical controller recipe in `ScenarioAction`.
        InputRecipe,
    ),
    /// A future feature for replaying a saved multi-frame input sequence.
    /// It is deliberately non-functional until a playback backend is written.
    PlaybackSlot(
        /// Carries the reserved recording slot in `ScenarioAction`.
        RecordingSlot,
    ),
}

/// Slot names reserve an understandable API for a future input recorder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordingSlot {
    /// `One` option in the `RecordingSlot` Smash policy state.
    One,
    /// `Two` option in the `RecordingSlot` Smash policy state.
    Two,
    /// `Three` option in the `RecordingSlot` Smash policy state.
    Three,
    /// `Four` option in the `RecordingSlot` Smash policy state.
    Four,
    /// `Five` option in the `RecordingSlot` Smash policy state.
    Five,
}

/// How a scenario's active-frame counter selects controller frames.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuleTiming {
    /// Wait this many scenario frames before the first action frame.
    pub start_after_frames: u16,
    /// Number of action frames to emit each time the rule activates.
    pub active_for_frames: u16,
    /// Zero means "run once". Any other value repeats from the first frame.
    pub repeat_every_frames: u16,
}

impl RuleTiming {
    /// `IMMEDIATELY_ONCE` is a configuration value used by the Smash runtime.
    pub const IMMEDIATELY_ONCE: Self = Self {
        start_after_frames: 0,
        active_for_frames: 1,
        repeat_every_frames: 0,
    };

    /// Returns the `after` result.
    pub const fn after(start_after_frames: u16) -> Self {
        Self {
            start_after_frames,
            ..Self::IMMEDIATELY_ONCE
        }
    }

    /// Returns the `pulse_every` result.
    pub const fn pulse_every(repeat_every_frames: u16) -> Self {
        Self {
            repeat_every_frames,
            ..Self::IMMEDIATELY_ONCE
        }
    }

    // Frame zero belongs to the scenario. After the initial delay, modulo (%)
    // repeats a pulse pattern: interval 3 / duration 1 means on, off, off, repeat.
    // The live caller supplies observed input updates, not a universal game clock.
    /// Checks whether the timing rule is active at the supplied scenario age.
    pub fn is_active_on(self, frames_active: u32) -> bool {
        if frames_active < self.start_after_frames as u32 {
            return false;
        }

        // Example: delay 2, duration 1, repeat 3 fires at ages 2, 5, 8, ...
        // .max(1) prevents a zero-duration action or a modulo-by-zero panic.
        // These generic recipe timings do not tune the live analog mash cycle.
        let duration = self.active_for_frames.max(1) as u32;
        let elapsed = frames_active - self.start_after_frames as u32;
        if self.repeat_every_frames == 0 {
            elapsed < duration
        } else {
            elapsed % (self.repeat_every_frames.max(1) as u32) < duration
        }
    }
}

/// A readable declaration: "in this scenario, propose this action at this time."
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScenarioRule {
    /// Stores whether `ScenarioRule` is enabled.
    pub enabled: bool,
    /// Runtime scenario value used by ScenarioRule..
    pub scenario: Scenario,
    /// Runtime timing value used by ScenarioRule..
    pub timing: RuleTiming,
    /// Runtime action value used by ScenarioRule..
    pub action: ScenarioAction,
}

impl ScenarioRule {
    /// `DISABLED` is a configuration value used by the Smash runtime.
    pub const DISABLED: Self = Self {
        enabled: false,
        scenario: Scenario::None,
        timing: RuleTiming::IMMEDIATELY_ONCE,
        action: ScenarioAction::ControllerRecipe(InputRecipe::NONE),
    };

    /// Returns the `controller` result.
    pub const fn controller(scenario: Scenario, timing: RuleTiming, recipe: InputRecipe) -> Self {
        Self {
            enabled: true,
            scenario,
            timing,
            action: ScenarioAction::ControllerRecipe(recipe),
        }
    }

    /// Returns the `playback` result.
    pub const fn playback(scenario: Scenario, timing: RuleTiming, slot: RecordingSlot) -> Self {
        Self {
            enabled: true,
            scenario,
            timing,
            action: ScenarioAction::PlaybackSlot(slot),
        }
    }
}

// Compiled only by cargo test on the host; these assertions are not live
// Switch logging or gameplay callbacks. Add regressions here for new behavior.
pub mod button_bindings;
pub mod settings;
#[cfg(test)]
#[path = "../tests/unit/config.rs"]
mod tests;
