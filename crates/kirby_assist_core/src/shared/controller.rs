//! Controller-facing contracts: logical input, action ownership and Up-B receipts.

#[path = "controller/action_owner.rs"]
pub mod action_owner;
#[path = "controller/mode_rules.rs"]
pub mod mode_rules;
#[path = "controller/fighter_capabilities.rs"]
pub mod fighter_capabilities;
pub mod input {
    //! Logical controller input and conservative arbitration.
    //!
    //! These are application-level names, not Horizon HID values or Smash memory
    //! layouts. The live policy translates its chosen logical recipe to physical
    //! button requests, and native_input translates those to Smash's raw bitfield.
    //! Generic arbitration here is additive; takeover exists separately in the raw
    //! live overlay and does not change these teaching/example types.

    /// A set of logical buttons the assist is allowed to add.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    // A newtype wraps a number so logical buttons cannot accidentally be passed
    // where a raw hardware mask is expected. `1 << n` reserves one bit per button.
    ///
    pub struct ButtonSet(
        /// Bit mask containing logical button permissions.
        u16,
    );

    impl ButtonSet {
        /// `EMPTY` is a configuration value used by the Smash runtime.
        pub const EMPTY: Self = Self(0);
        /// `ATTACK` is a configuration value used by the Smash runtime.
        pub const ATTACK: Self = Self(1 << 0);
        /// `SPECIAL` is a configuration value used by the Smash runtime.
        pub const SPECIAL: Self = Self(1 << 1);
        /// `JUMP` is a configuration value used by the Smash runtime.
        pub const JUMP: Self = Self(1 << 2);
        /// `SHIELD` is a configuration value used by the Smash runtime.
        pub const SHIELD: Self = Self(1 << 3);
        /// `GRAB` is a configuration value used by the Smash runtime.
        pub const GRAB: Self = Self(1 << 4);
        /// `DPAD_UP` is a configuration value used by the Smash runtime.
        pub const DPAD_UP: Self = Self(1 << 5);
        /// `DPAD_DOWN` is a configuration value used by the Smash runtime.
        pub const DPAD_DOWN: Self = Self(1 << 6);
        /// `DPAD_LEFT` is a configuration value used by the Smash runtime.
        pub const DPAD_LEFT: Self = Self(1 << 7);
        /// `DPAD_RIGHT` is a configuration value used by the Smash runtime.
        pub const DPAD_RIGHT: Self = Self(1 << 8);

        // & keeps bits shared by both masks. Comparing against `other` asks whether
        // ALL its bits are present, so contains(ATTACK.union(JUMP)) needs both.
        /// Determines whether the `contains` condition holds.
        pub const fn contains(self, other: Self) -> bool {
            (self.0 & other.0) == other.0
        }

        // Bitwise OR combines sets: ATTACK | JUMP means both are held.
        /// Returns the `union` result.
        pub const fn union(self, other: Self) -> Self {
            Self(self.0 | other.0)
        }

        /// Returns the `difference` result.
        pub const fn difference(self, other: Self) -> Self {
            Self(self.0 & !other.0)
        }

        /// Checks whether empty.
        pub const fn is_empty(self) -> bool {
            self.0 == 0
        }
    }

    /// A normalized logical stick position. Its numeric range is adapter-defined.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct StickPosition {
        /// Runtime x value used by StickPosition..
        pub x: i16,
        /// Runtime y value used by StickPosition..
        pub y: i16,
    }

    impl StickPosition {
        /// `NEUTRAL` is a configuration value used by the Smash runtime.
        pub const NEUTRAL: Self = Self { x: 0, y: 0 };
        /// `LEFT` is a configuration value used by the Smash runtime.
        pub const LEFT: Self = Self { x: -1, y: 0 };
        /// `RIGHT` is a configuration value used by the Smash runtime.
        pub const RIGHT: Self = Self { x: 1, y: 0 };
        /// `UP` is a configuration value used by the Smash runtime.
        pub const UP: Self = Self { x: 0, y: 1 };
        /// `DOWN` is a configuration value used by the Smash runtime.
        pub const DOWN: Self = Self { x: 0, y: -1 };
    }

    /// A logical input snapshot used by the generic adapter and examples.
    /// It is NOT layout-compatible with the game's native Controller allocation.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct ControllerFrame {
        /// Runtime buttons value used by ControllerFrame..
        pub buttons: ButtonSet,
        /// Runtime left stick value used by ControllerFrame..
        pub left_stick: StickPosition,
        /// Runtime right stick value used by ControllerFrame..
        pub right_stick: StickPosition,
        /// Runtime left trigger value used by ControllerFrame..
        pub left_trigger: u8,
        /// Runtime right trigger value used by ControllerFrame..
        pub right_trigger: u8,
    }

    /// Whether an action leaves movement alone or requests a left-stick position.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    // This enum distinguishes "do not touch the player's stick" from "actively
    // request neutral". A neutral Request is still an override requiring permission.
    ///  Whether an action leaves movement alone or requests a left-stick position.
    pub enum LeftStickIntent {
        #[default]
        /// Represents the `PreservePlayer` case of `LeftStickIntent`.
        PreservePlayer,
        /// Represents the `Request` case of `LeftStickIntent`.
        Request(
            /// Carries the requested stick position in `LeftStickIntent`.
            StickPosition,
        ),
    }

    /// A named, inspectable recipe for one logical controller frame.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct InputRecipe {
        /// Runtime buttons to add value used by InputRecipe..
        pub buttons_to_add: ButtonSet,
        /// Runtime left stick value used by InputRecipe..
        pub left_stick: LeftStickIntent,
    }

    impl InputRecipe {
        /// `NONE` is a configuration value used by the Smash runtime.
        pub const NONE: Self = Self {
            buttons_to_add: ButtonSet::EMPTY,
            left_stick: LeftStickIntent::PreservePlayer,
        };

        /// Returns the `buttons` result.
        pub const fn buttons(buttons_to_add: ButtonSet) -> Self {
            Self {
                buttons_to_add,
                left_stick: LeftStickIntent::PreservePlayer,
            }
        }

        /// Returns the `buttons_with_left_stick` result.
        pub const fn buttons_with_left_stick(
            buttons_to_add: ButtonSet,
            left_stick: StickPosition,
        ) -> Self {
            Self {
                buttons_to_add,
                left_stick: LeftStickIntent::Request(left_stick),
            }
        }
    }

    /// Explicit permissions for arbitration. Keep the default button-only policy
    /// until a directional input path is independently tested.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct InputPermissions {
        /// Runtime allow left stick override value used by InputPermissions..
        pub allow_left_stick_override: bool,
    }

    /// The non-destructive result of applying a recipe to player input.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct ArbitrationResult {
        /// current native animation frame.
        pub frame: ControllerFrame,
        /// Runtime added buttons value used by ArbitrationResult..
        pub added_buttons: ButtonSet,
        /// Runtime blocked left stick request value used by ArbitrationResult..
        pub blocked_left_stick_request: bool,
    }

    /// Applies one assist recipe to the player's input for this frame.
    /// Requested buttons are added to held player buttons; an empty request adds
    /// nothing. The left stick stays with the player unless an override is allowed.
    /// The right stick and both triggers always stay with the player.
    /// This generic helper always adds requested buttons, even with default
    /// permissions. It does not implement exclusive ownership or saved-sequence
    /// playback.
    pub const fn arbitrate(
        user: ControllerFrame,
        recipe: InputRecipe,
        permissions: InputPermissions,
    ) -> ArbitrationResult {
        // Keep the player's stick, or use the requested position only when permitted.
        // Report a blocked request so callers can distinguish it from no request.
        let (left_stick, blocked_left_stick_request) = match recipe.left_stick {
            LeftStickIntent::PreservePlayer => (user.left_stick, false),
            LeftStickIntent::Request(position) if permissions.allow_left_stick_override => {
                (position, false)
            }
            LeftStickIntent::Request(_) => (user.left_stick, true),
        };

        // Union preserves every held button and adds the recipe's requested buttons.
        ArbitrationResult {
            frame: ControllerFrame {
                buttons: user.buttons.union(recipe.buttons_to_add),
                left_stick,
                right_stick: user.right_stick,
                left_trigger: user.left_trigger,
                right_trigger: user.right_trigger,
            },
            // Distinguish newly added buttons from ones the player already held.
            added_buttons: recipe.buttons_to_add.difference(user.buttons),
            blocked_left_stick_request,
        }
    }

    // Compiled only by cargo test on the host; these assertions are not live
    // Switch logging or gameplay callbacks. Add regressions here for new behavior.
    #[cfg(test)]
    include!("../../tests/unit/controller_input.rs");
}
pub(crate) mod up_b_receipt {
    //! Bounded input-free wait for a direct automatic Up-B startup.
    use crate::shared::observations::gameplay::GameplayContext;
    use crate::policies::move_input::DeliveryBudget;
    use crate::policies::move_input::UpBReceipt;

    /// Available `ReceiptAction` choices for the Smash assistance menu.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum ReceiptAction {
        /// `Continue` option in the `ReceiptAction` Smash policy state.
        Continue,
        /// `Confirm` option in the `ReceiptAction` Smash policy state.
        Confirm,
        /// `Wait` option in the `ReceiptAction` Smash policy state.
        Wait,
        /// `Cancel` option in the `ReceiptAction` Smash policy state.
        Cancel,
    }

    /// Checks whether a pending operation is stored.
    pub(crate) fn pending(seen: bool, sent: bool) -> bool {
        !seen && sent
    }

    /// Returns the `evaluate` result.
    pub(crate) fn evaluate(
        seen: bool,
        native: bool,
        waiting: bool,
        from_dodge: bool,
        context: GameplayContext,
        receipt: &UpBReceipt,
        delivery: &DeliveryBudget,
    ) -> ReceiptAction {
        if native && !seen {
            return ReceiptAction::Confirm;
        }
        if !pending(seen, receipt.sent()) {
            return ReceiptAction::Continue;
        }

        if !crate::policies::reaction_rules::automatic_up_b_receipt_status(
            context.status,
            context.situation,
            from_dodge,
        ) || receipt.expired()
        {
            return ReceiptAction::Cancel;
        }
        if waiting || context.stopped || !context.can_act || delivery.exhausted() {
            ReceiptAction::Wait
        } else {
            ReceiptAction::Continue
        }
    }

    #[cfg(test)]
    include!("../../tests/unit/controller_up_b_receipt.rs");
}
