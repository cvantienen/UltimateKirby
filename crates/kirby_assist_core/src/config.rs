//! Shared preferences, per-fighter tuning and controller bindings.
//! Startup reads the universal settings once. Fighter profiles supply defaults
//! before saved overrides and the current menu selection are applied.
pub mod document;
pub mod fighter;
pub mod universal;

pub mod button_bindings {
    //! Stable identities for mode switches, compatibility bindings and built-ins.
    //!
    //! `Mode` names a tool-level switch; `ModeBinding` records historical
    //! hold/toggle assignments. Parsing an identity is not proof the current
    //! menu offers it or the native adapter admits it. Recipe validation and
    //! reaction-control whitelists impose separate restrictions.
    //!
    //! `Builtin` selects an input helper without a user-authored action tape.
    //! Its serialized token, visible menu offset and native activation path
    //! must stay aligned when adding a helper. Do not rename saved tokens to
    //! improve display wording, or expose a mode by changing this enum alone.
    //! See `docs/CONTROLS.md` and `docs/SETTINGS_REFERENCE.md` for user workflows.
    named_enum! {
        pub enum Mode {
            LedgeTrap => "ledge_trap",
            AutoTech => "auto_tech",
            AutoMash => "auto_mash",
            IdleCrouch => "idle_crouch",
            TiltTurn => "tilt_turn",
            OutOfShield => "out_of_shield",
        }
    }
    impl Mode {
        pub fn id(self) -> &'static str { self.token() }
        pub fn parse(s: &str) -> Option<Self> { Self::from_token(s) }
        pub fn supports(self, kind: i32) -> bool {
            self != Self::IdleCrouch || kind == crate::fighters::fighter_kinds::KIRBY
        }
    }
    /// Available `Activation` choices for the Smash assistance menu.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum Activation {
        #[default]
        Hold,
        Toggle,
    }
    impl Activation {
        /// Stable hold or toggle token in saved recipes.
        pub fn id(self) -> &'static str {
            match self {
                Self::Hold => "hold",
                Self::Toggle => "toggle",
            }
        }
    }
    /// Historical mode assignment kept for reading and preserving saved recipes.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ModeBinding {
        pub mode: Mode,
        pub activation: Activation,
    }

    named_enum! {
        /// Input helpers assignable without a recipe tape.
        pub enum Builtin {
            Normal => "normal",
            LedgeAssist => "ledge_assist",
            TurboTeabag => "turbo_teabag",
            LedgeTrump => "ledge_trump",
            Counter => "counter_hold",
            CounterToggle => "counter_toggle",
            LModeSwap => "l_mode_swap",
        }
    }
    impl Builtin {
        /// Selectable native helpers; other saved helpers remain loadable only.
        pub const MENU: [Self; 4] = [
            Self::Normal,
            Self::LedgeTrump,
            Self::LModeSwap,
            Self::Counter,
        ];
        pub fn label(self) -> &'static str {
            match self {
                Self::Normal => "Default",
                Self::LedgeAssist => "Built-in: Ledge assist / walk",
                Self::TurboTeabag => "Built-in: Turbo t-bag",
                Self::LedgeTrump => "Built-in: Ledge trump",
                Self::Counter => "Built-in: Auto-counter (hold)",
                Self::CounterToggle => "Built-in: Counter (toggle)",
                Self::LModeSwap => "Built-in: L mode swap (ledge / spacing)",
            }
        }
        pub fn choice_id(self) -> &'static str {
            match self {
                Self::Normal => "__normal_button",
                Self::LedgeAssist => "__builtin_ledge_assist",
                Self::TurboTeabag => "__builtin_turbo_teabag",
                Self::LedgeTrump => "__builtin_ledge_trump",
                Self::Counter => "__builtin_counter_hold",
                Self::CounterToggle => "__builtin_counter_toggle",
                Self::LModeSwap => "__builtin_l_mode_swap",
            }
        }
        pub fn parse(value: &str) -> Option<Self> { Self::from_token(value) }

        pub fn default_for(slot: crate::fighters::fighter_profiles::presets::PresetSlot) -> Self {
            match slot {
                crate::fighters::fighter_profiles::presets::PresetSlot::R3 => Self::LModeSwap,
                _ => Self::Normal,
            }
        }
        /// Returns the selected menu index for a visible button built-in.
        pub fn visible_template_offset(self) -> Option<usize> {
            use crate::fighters::fighter_profiles::presets::PresetSlot;
            let position = Self::MENU.iter().position(|&entry| entry == self)?;
            Some(if position == 0 { 0 } else { PresetSlot::B_REVERSE_OFFSET + position })
        }
    }
}
pub mod settings {
    //! Settings shared by ledge and defense-response policies.
    use crate::fighters::fighter_profiles::{presets::PresetSlot, FighterGrabData};

    /// Validated assistance settings. Defaults and response timing are shared by both builds.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct AssistSettings {
        /// Native fighter identity for startup-loaded file menus.
        pub fighter_kind: i32,
        /// Indices into the fighter's startup-resolved menu lists. None preserves direct
        /// core/legacy callers that supply settings without using the battle menu.
        pub response_choices: [Option<usize>; PresetSlot::COUNT],
        /// Startup-parsed recipes for ledge responses and button bindings.
        /// Fixed-size copies keep text/file work out of live callbacks.
        pub sequence_overrides: [Option<crate::sequence_config::Sequence>; PresetSlot::COUNT],
        /// Numeric-only startup adjustments; these cannot register new actions.
        /// Resolved move timings and response switches for our selected fighter.
        pub fighter: FighterGrabData,
        pub enabled: bool,
        /// Enable the selected response to a witnessed generic ledge release.
        pub drop_defense: bool,
        /// Enables controller-stick walking toward a policy-selected stance.
        pub auto_walk: bool,
        /// Requested stick magnitude as a percentage, not world-space speed.
        pub auto_walk_ledge_percent: f32,
        pub auto_walk_spacing_percent: f32,
        /// Heuristic stage-side stance offset, not a universal optimal location.
        pub stand_distance: f32,
    }

    impl Default for AssistSettings {
        fn default() -> Self {
            Self {
                fighter_kind: crate::fighters::fighter_kinds::KIRBY,
                response_choices: [None; PresetSlot::COUNT],
                sequence_overrides: [None; PresetSlot::COUNT],
                fighter: FighterGrabData::from_kind(crate::fighters::fighter_kinds::KIRBY),
                enabled: false,
                drop_defense: true,
                auto_walk: true,
                auto_walk_ledge_percent: 35.,
                auto_walk_spacing_percent: 49.,
                stand_distance: 8.0,
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/config.rs"]
mod tests;
