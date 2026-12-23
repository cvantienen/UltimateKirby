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
    use crate::fighters::fighter_profiles::presets::PresetSlot;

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
            use crate::fighters::capabilities::{supports, Capability};
            self != Self::IdleCrouch || supports(kind, Capability::IdleCrouch)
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
            Normal => "normal" => "Default",
            LedgeAssist => "ledge_assist" => "Built-in: Ledge assist / walk",
            TurboTeabag => "turbo_teabag" => "Built-in: Turbo t-bag",
            LedgeTrump => "ledge_trump" => "Built-in: Ledge trump",
            Counter => "counter_hold" => "Built-in: Auto-counter (hold)",
            CounterToggle => "counter_toggle" => "Built-in: Counter (toggle)",
            LModeSwap => "l_mode_swap" => "Built-in: L mode swap (ledge / spacing)",
        }
    }
    impl Builtin {
        /// Selectable native helpers; other saved helpers remain loadable only.
        pub const MENU: [Self; 4] = [Self::Normal, Self::LedgeTrump, Self::LModeSwap, Self::Counter];
        pub fn supported_by(self, kind: i32) -> bool {
            !matches!(self, Self::Counter | Self::CounterToggle)
                || crate::fighters::lucina::supports(kind)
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

        pub fn default_for(slot: PresetSlot) -> Self {
            match slot {
                PresetSlot::R3 => Self::LModeSwap,
                _ => Self::Normal,
            }
        }
        /// Returns the selected menu index for a visible button built-in.
        pub fn visible_template_offset(self) -> Option<usize> {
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
        /// Startup-parsed recipes for ledge responses and button bindings.
        /// Fixed-size copies keep text/file work out of live callbacks.
        pub sequence_overrides: [Option<crate::sequence_config::Sequence>; PresetSlot::COUNT],
        /// Numeric-only startup adjustments; these cannot register new actions.
        /// Resolved move timings and response switches for our selected fighter.
        pub fighter: FighterGrabData,
        pub enabled: bool,
        /// Enable the selected response to a witnessed generic ledge release.
        pub drop_defense: bool,
    }

    impl Default for AssistSettings {
        fn default() -> Self {
            Self {
                fighter_kind: crate::fighters::fighter_kinds::KIRBY,
                sequence_overrides: [None; PresetSlot::COUNT],
                fighter: FighterGrabData::from_kind(crate::fighters::fighter_kinds::KIRBY),
                enabled: false,
                drop_defense: true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_builtin_tokens_are_not_selectable() {
        use button_bindings as button;
        for token in [
            "short_hop", "auto_defense_hold", "auto_defense_toggle",
            "auto_spacing", "auto_spacing_toggle",
        ] {
            assert_eq!(button::Builtin::parse(token), None, "{token}");
        }
        for builtin in [
            button::Builtin::Normal,
            button::Builtin::LedgeAssist,
            button::Builtin::TurboTeabag,
            button::Builtin::LedgeTrump,
            button::Builtin::Counter,
            button::Builtin::CounterToggle,
            button::Builtin::LModeSwap,
        ] {
            assert_eq!(button::Builtin::parse(builtin.token()), Some(builtin));
        }
    }
}
