//! Shared live settings and assignable native input helpers.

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
    /// Available `Mode` choices for the Smash assistance menu.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Mode {
        /// `LedgeTrap` option in the `Mode` Smash policy state.
        LedgeTrap,
        /// `AutoTech` option in the `Mode` Smash policy state.
        AutoTech,
        /// `AutoMash` option in the `Mode` Smash policy state.
        AutoMash,
        /// `IdleCrouch` option in the `Mode` Smash policy state.
        IdleCrouch,
        /// `TiltTurn` option in the `Mode` Smash policy state.
        TiltTurn,
        /// `SpotPunish` option in the `Mode` Smash policy state.
        SpotPunish,
        /// `OutOfShield` option in the `Mode` Smash policy state.
        OutOfShield,
    }
    impl Mode {
        fn identity(self) -> (&'static str, &'static str) {
            match self {
                Self::LedgeTrap => ("ledge_trap", "Ledge trap"),
                Self::AutoTech => ("auto_tech", "Auto-tech"),
                Self::AutoMash => ("auto_mash", "Auto-mash"),
                Self::IdleCrouch => ("idle_crouch", "Idle crouch"),
                Self::TiltTurn => ("tilt_turn", "Tilt face"),
                Self::SpotPunish => ("spot_punish", "Spot punish"),
                Self::OutOfShield => ("out_of_shield", "Out of shield"),
            }
        }
        /// `ALL` is a configuration value used by the Smash runtime.
        pub const ALL: [Self; 7] = [
            Self::LedgeTrap,
            Self::AutoTech,
            Self::AutoMash,
            Self::IdleCrouch,
            Self::TiltTurn,
            Self::SpotPunish,
            Self::OutOfShield,
        ];
        /// Tests whether the requested bit is set in the value.
        pub fn bit(self) -> u16 {
            1 << self as usize
        }
        /// Returns the native identifier of the observed object.
        pub fn id(self) -> &'static str {
            self.identity().0
        }
        /// Returns the display label for the value.
        pub fn label(self) -> &'static str {
            self.identity().1
        }
        /// Parses the supplied source into the module’s validated representation.
        pub fn parse(s: &str) -> Option<Self> {
            Self::ALL.into_iter().find(|m| m.id() == s)
        }
        /// Checks whether the current value supports the requested operation.
        pub fn supports(self, kind: i32) -> bool {
            self != Self::IdleCrouch || kind == crate::fighters::fighter_kinds::KIRBY
        }
    }
    /// Available `Activation` choices for the Smash assistance menu.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum Activation {
        #[default]
        /// `Hold` option in the `Activation` Smash policy state.
        Hold,
        /// `Toggle` option in the `Activation` Smash policy state.
        Toggle,
    }
    impl Activation {
        /// Returns the native identifier of the observed object.
        pub fn id(self) -> &'static str {
            match self {
                Self::Hold => "hold",
                Self::Toggle => "toggle",
            }
        }
    }
    /// Runtime Smash data carried by `ModeBinding`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ModeBinding {
        pub mode: Mode,
        pub activation: Activation,
    }
    impl ModeBinding {
        /// `COUNT` is a configuration value used by the Smash runtime.
        pub const COUNT: usize = Mode::ALL.len() * 2;
        /// Converts a millisecond offset into a `Duration`.
        pub fn at(index: usize) -> Option<Self> {
            Some(Self {
                mode: *Mode::ALL.get(index / 2)?,
                activation: if index.is_multiple_of(2) {
                    Activation::Hold
                } else {
                    Activation::Toggle
                },
            })
        }
        /// Returns the index of the selected entry.
        pub fn index(self) -> usize {
            self.mode as usize * 2 + usize::from(self.activation == Activation::Toggle)
        }
        /// Returns the display label for the value.
        pub fn label(self) -> &'static str {
            /// `LABELS` is a configuration value used by the Smash runtime.
            const LABELS: [&str; ModeBinding::COUNT] = [
                "Hold: Ledge trap",
                "Toggle: Ledge trap",
                "Hold: Auto-tech",
                "Toggle: Auto-tech",
                "Hold: Auto-mash",
                "Toggle: Auto-mash",
                "Hold: Idle crouch",
                "Toggle: Idle crouch",
                "Hold: Tilt face",
                "Toggle: Tilt face",
                "Hold: Spot punish",
                "Toggle: Spot punish",
                "Hold: Out of shield",
                "Toggle: Out of shield",
            ];
            LABELS[self.index()]
        }
        /// Returns the stable identifier of the selected choice.
        pub fn choice_id(self) -> &'static str {
            /// `IDS` is a configuration value used by the Smash runtime.
            const IDS: [&str; ModeBinding::COUNT] = [
                "__mode_ledge_trap_hold",
                "__mode_ledge_trap_toggle",
                "__mode_auto_tech_hold",
                "__mode_auto_tech_toggle",
                "__mode_auto_mash_hold",
                "__mode_auto_mash_toggle",
                "__mode_idle_crouch_hold",
                "__mode_idle_crouch_toggle",
                "__mode_tilt_turn_hold",
                "__mode_tilt_turn_toggle",
                "__mode_spot_punish_hold",
                "__mode_spot_punish_toggle",
                "__mode_out_of_shield_hold",
                "__mode_out_of_shield_toggle",
            ];
            IDS[self.index()]
        }
    }

    /// Existing native input helpers, assignable without executing a recipe tape.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Builtin {
        /// `Normal` option in the `Builtin` Smash policy state.
        Normal,
        /// `LedgeAssist` option in the `Builtin` Smash policy state.
        LedgeAssist,
        /// `TurboTeabag` option in the `Builtin` Smash policy state.
        TurboTeabag,
        /// `LedgeTrump` option in the `Builtin` Smash policy state.
        LedgeTrump,
        Counter,
        CounterToggle,
        LModeSwap,
    }
    impl Builtin {
        fn identity(self) -> (&'static str, &'static str, &'static str) {
            match self {
                Self::Normal => ("normal", "Default", "__normal_button"),
                Self::LedgeAssist => ("ledge_assist", "Built-in: Ledge assist / walk", "__builtin_ledge_assist"),
                Self::TurboTeabag => ("turbo_teabag", "Built-in: Turbo t-bag", "__builtin_turbo_teabag"),
                Self::LedgeTrump => ("ledge_trump", "Built-in: Ledge trump", "__builtin_ledge_trump"),
                Self::Counter => ("counter_hold", "Built-in: Auto-counter (hold)", "__builtin_counter_hold"),
                Self::CounterToggle => ("counter_toggle", "Built-in: Counter (toggle)", "__builtin_counter_toggle"),
                Self::LModeSwap => ("l_mode_swap", "Built-in: L mode swap (ledge / spacing)", "__builtin_l_mode_swap"),
            }
        }
        /// Supported native helpers, including non-menu assignable helpers.
        pub const ALL: [Self; 7] = [
            Self::Normal,
            Self::LedgeAssist,
            Self::TurboTeabag,
            Self::LedgeTrump,
            Self::Counter,
            Self::CounterToggle,
            Self::LModeSwap,
        ];
        /// Selectable native helpers; other saved helpers remain loadable only.
        pub const MENU: [Self; 4] = [
            Self::Normal,
            Self::LedgeTrump,
            Self::LModeSwap,
            Self::Counter,
        ];
        /// Returns the serialized token for the value.
        pub fn token(self) -> &'static str {
            self.identity().0
        }
        /// Returns the display label for the value.
        pub fn label(self) -> &'static str {
            self.identity().1
        }
        /// Returns the stable identifier of the selected choice.
        pub fn choice_id(self) -> &'static str {
            self.identity().2
        }
        /// Parses the supplied source into the module’s validated representation.
        pub fn parse(value: &str) -> Option<Self> {
            Self::ALL.into_iter().find(|b| b.token() == value)
        }
        /// Builds the default the for.
        pub fn default_for(slot: crate::fighters::fighter_profiles::presets::PresetSlot) -> Self {
            match slot {
                crate::fighters::fighter_profiles::presets::PresetSlot::R3 => Self::LModeSwap,
                _ => Self::Normal,
            }
        }
        /// Returns the legacy template offset used by saved startup defaults.
        pub fn template_offset(self) -> usize {
            match self {
                Self::Normal => 0,
                Self::LedgeAssist => 2,
                Self::TurboTeabag => 3,
                Self::LedgeTrump => 4,
                Self::Counter => 6,
                Self::CounterToggle => 8,
                Self::LModeSwap => 5,
            }
        }
        /// Returns the selected menu index for a visible button built-in.
        pub fn visible_template_offset(self) -> Option<usize> {
            match self {
                Self::Normal => Some(0),
                Self::LedgeTrump => {
                    Some(crate::fighters::fighter_profiles::presets::PresetSlot::B_REVERSE_OFFSET + 1)
                }
                Self::LModeSwap => {
                    Some(crate::fighters::fighter_profiles::presets::PresetSlot::B_REVERSE_OFFSET + 2)
                }
                Self::Counter => {
                    Some(crate::fighters::fighter_profiles::presets::PresetSlot::B_REVERSE_OFFSET + 3)
                }
                Self::LedgeAssist
                | Self::TurboTeabag
                | Self::CounterToggle => None,
            }
        }
    }
}
pub mod settings {
    //! Settings shared by ledge and defense-response policies.
    use crate::fighters::fighter_profiles::{FighterGrabData, LedgeResponses};
    use crate::shared::native_input::MAPPER_R;

    /// Validated assistance settings. Defaults and response timing are shared by both builds.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct AssistSettings {
        /// Native fighter identity for startup-loaded file menus.
        pub fighter_kind: i32,
        /// Indices into the fighter's startup-resolved menu lists. None preserves direct
        /// core/legacy callers that supply settings without using the battle menu.
        pub response_choices: [Option<usize>; crate::fighters::fighter_profiles::presets::PresetSlot::COUNT],
        /// Startup-parsed recipes for the five selected compiled or file-added IDs.
        /// Fixed-size copies keep text/file work out of live callbacks.
        pub sequence_overrides: [Option<crate::sequence_config::Sequence>;
            crate::fighters::fighter_profiles::presets::PresetSlot::COUNT],
        /// Numeric-only startup adjustments; these cannot register new actions.
        /// Resolved move timings and response switches for our selected fighter.
        pub fighter: FighterGrabData,
        pub responses: LedgeResponses,
        /// Stores whether `AssistSettings` is enabled.
        pub enabled: bool,
        /// Enable the selected response to a witnessed generic ledge release.
        pub drop_defense: bool,
        /// Native-time budget to request/confirm the drop punish before shielding.
        // Ranges/heights/stance distances are WORLD units, not stick percentages.
        // Increasing reach only makes the policy willing to attack from farther
        // away; it does not enlarge Kirby's real hitbox and can create more whiffs.
        /// Broad target acquisition limits in world units.
        pub horizontal_range: f32,
        pub vertical_range: f32,
        // Follow limits keep the acquired opponent through its get-up travel;
        // acquisition limits above decide whether to acquire it in the first place.
        pub follow_range: f32,
        pub follow_vertical_range: f32,
        /// Preserve player movement between response inputs.
        pub manual_spacing: bool,
        /// Player owns spacing; normal/jump/grab timing does not test reach.
        pub distance_agnostic: bool,
        /// Baseline horizontal walk strength: normal cap is -0.02, near-full
        /// horizontal cap is +0.03, both bounded to 0.1..0.45.
        pub walk_strength: f32,
        pub auto_position: bool,
        /// Heuristic stage-side stance offset, not a universal optimal location.
        pub stand_distance: f32,
        // Unlike distances, move_strength is normalized stick magnitude (0..1).
        pub move_strength: f32,
        /// Legacy parsed setting. Captures always return control to the player.
        pub throw_outward: bool,
        /// Native mask of the button mapped to Grab; R for this user's controls.
        pub grab_button: u32,
    }

    impl Default for AssistSettings {
        /// Returns the default value for this type.
        fn default() -> Self {
            Self {
                fighter_kind: crate::fighters::fighter_kinds::KIRBY,
                response_choices: [None; crate::fighters::fighter_profiles::presets::PresetSlot::COUNT],
                sequence_overrides: [None; crate::fighters::fighter_profiles::presets::PresetSlot::COUNT],
                fighter: FighterGrabData::from_kind(crate::fighters::fighter_kinds::KIRBY),
                responses: LedgeResponses::default(),
                enabled: false,
                drop_defense: true,
                horizontal_range: 12.0,
                vertical_range: 10.0,
                follow_range: 40.0,
                follow_vertical_range: 48.0,
                manual_spacing: true,
                distance_agnostic: true,
                walk_strength: 0.35,
                auto_position: true,
                stand_distance: 8.0,
                move_strength: 1.0,
                throw_outward: false,
                grab_button: MAPPER_R,
            }
        }
    }
}

/// Experimental DI/SDI support; independent runtime preferences default OFF.
pub const AUTO_DAMAGE_STICK_ENABLED: bool = true;

#[cfg(test)]
#[path = "../tests/unit/config.rs"]
mod tests;
