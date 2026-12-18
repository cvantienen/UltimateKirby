//! Controller-facing contracts: action ownership and Up-B receipts.

pub mod action_owner {
    //! One committed action owner, independent of controller polling frequency.
    //! Mode rules govern admission and explicit handoffs.
    //! Explicit cancellation and completion release both input and decision locks.
    use super::mode_rules::ModeRules;
    use crate::shared::observations::gameplay::ControllerOutput;
    use crate::shared::survival::tech_input::TechOutput;
    /// Native grab startup, pull, hold, pummel, release and throw belong to the
    /// player's grab interaction. No automated punish may inject a throw here.
    pub fn native_grab_active(status: i32) -> bool {
        matches!(
            status,
            crate::fighters::native_states::CATCH..=crate::fighters::native_states::THROW
        )
    }

    /// Discriminants are stable trace bits. Priority lives in mode_rules::feature.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Owner {
        Safety, GrabDodge, OptionRead, Trip, Fair, Trump, Ledge, RollRead,
        Defense, Turbo, Posture, OutOfShield, Reflect, Counter, Spacing,
    }

    /// Select the base physical escape request for automatic special owners.
    /// Shield grabs and authored ledge/button tapes retain their own controls.
    pub fn automatic_escape_request(
        owner: Option<Owner>,
        roll: u32,
        option: u32,
        shield_up_b: Option<u32>,
    ) -> Option<u32> {
        match owner {
            Some(Owner::RollRead) => Some(roll),
            Some(Owner::OptionRead) => Some(option),
            Some(Owner::OutOfShield) => shield_up_b,
            _ => None,
        }
    }
    impl Owner {
        /// Determines whether the selected action owns the complete input packet.
        pub fn exclusive(self) -> bool {
            super::mode_rules::feature(self).exclusive_output
        }
    }

    /// Complete the selected packet at the shared output boundary. Even a neutral
    /// wait/release owns all gameplay sources; absent axes mean neutral, not human
    /// passthrough. Passive movement/posture helpers deliberately remain partial.
    pub fn exclusive_output(
        owner: Option<Owner>,
        committed: bool,
        mut output: ControllerOutput,
    ) -> ControllerOutput {
        if committed && owner.is_some_and(Owner::exclusive) {
            output.owned |= crate::policies::ledge_trap::SEQUENCE_BUTTONS;
            output.stick = Some(output.stick.unwrap_or([0.; 2]));
        }
        output
    }

    /// Exactly one native safety phase owns a packet. Capture mash, final launch
    /// DI, imminent tech, then early SDI is the fixed precedence. A losing tech
    /// proposal receives no mapper acknowledgment and cannot spend its lockout.
    pub fn safety_output(
        tech: TechOutput,
        mash: Option<[f32; 2]>,
        di: Option<[f32; 2]>,
        sdi: Option<[f32; 2]>,
    ) -> (ControllerOutput, Option<TechOutput>) {
        let (mut output, acknowledged) = safety_output_with_deadline(tech, mash, di, sdi, false);
        if acknowledged.is_some_and(|tech| tech.press) {
            output.stick = None;
        }
        (output, acknowledged)
    }
    /// A native tech opportunity may displace launch DI for a Guard press.
    /// Owned preparation/release phases stay neutral so Guard handoff cannot roll.
    /// Final DI displaces nonurgent presses; additive releases do not interrupt it.
    pub fn safety_output_with_deadline(
        tech: TechOutput,
        mash: Option<[f32; 2]>,
        di: Option<[f32; 2]>,
        sdi: Option<[f32; 2]>,
        urgent: bool,
    ) -> (ControllerOutput, Option<TechOutput>) {
        use crate::shared::native_input::{
            MAPPER_RIGHT_STICK_DIRECTIONS, MAPPER_STICK_CLICKS, MAPPER_ZR,
        };
        let tech_has_priority = mash.is_none()
            && (di.is_none() || tech.owns_guard && !tech.press || urgent && tech.press)
            && (tech.press || tech.owns_guard);
        let selected_tech = tech_has_priority.then_some(tech);
        let requested = if selected_tech.is_some_and(|tech| tech.press) {
            MAPPER_ZR
        } else {
            0
        };
        let mut owned = requested | selected_tech.map_or(0, TechOutput::owned_buttons);
        if mash.is_some() {
            // A physical C-stick attack can also arrive through digital aliases.
            owned |= MAPPER_RIGHT_STICK_DIRECTIONS | MAPPER_STICK_CLICKS;
        }
        let output = ControllerOutput {
            requested,
            owned,
            stick: mash.or_else(|| {
                if selected_tech.is_some() {
                    Some([0.; 2])
                } else {
                    di.or(sdi)
                }
            }),
            ..Default::default()
        };
        (output, selected_tech)
    }

    /// Current proposals and blockers for ledge and held spacing selection.
    #[derive(Clone, Copy, Default)]
    pub struct MovementProposals {
        pub eligible: bool,
        pub ledge_active: bool,
        pub ledge_pending: bool,
        /// Whether the ledge policy needs a response observation, if present.
        pub ledge_observing: Option<bool>,
        pub ledge: ControllerOutput,
        pub spacing_held: bool,
        pub spacing_requested: bool,
        /// Only a press or its mapped release needs a reservation.
        pub spacing_committed: bool,
        pub auto_guarding: bool,
        pub out_of_shield_owns_buttons: bool,
        pub turbo_active: bool,
    }

    /// Represents the intent of an action owner, including whether it is present and committed.
    #[derive(Clone, Copy)]
    pub struct Intent {
        pub owner: Owner,
        pub present: bool,
        pub committed: bool,
    }
    impl Intent {
        /// The final neutral release still belongs to the sequence, even after its
        /// interpreter has finished. Repeated mapper polls must deliver that release
        /// before a competing owner can take over on the next observation.
        /// A bounded native receipt keeps the reservation and emits an exclusive
        /// neutral packet at the shared output boundary until success or expiry.
        pub fn sequence_receipt(owner: Owner, owned_buttons: u32, receipt: bool) -> Self {
            Self {
                owner,
                present: owned_buttons != 0 || receipt,
                committed: owned_buttons != 0 || receipt,
            }
        }
        pub fn input_sequence(owner: Owner, owned_buttons: u32) -> Self {
            Self::sequence_receipt(owner, owned_buttons, false)
        }
    }

    /// Tracks the ownership status of various action sources, including ledge priority and manual takeover.
    #[derive(Default)]
    pub struct ActionOwnership {
        locked: Option<Owner>,
        modes: ModeRules,
        manual: crate::manual_controls::ManualTakeover,
        locked_manual: Option<crate::manual_controls::ManualTakeover>,
    }
    impl ActionOwnership {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                locked: None,
                modes: ModeRules {
                    awaiting_grab: false,
                    guard_threat: false,
                    ledge_priority: false,
                    automatic_suspended: false,
                    counter_held: false,
                    counter_watch: false,
                    spacing_held: false,
                },
                manual: crate::manual_controls::ManualTakeover::new(),
                locked_manual: None,
            }
        }
        /// An observed ledge visit reserves admission ahead of new general reads.
        /// An existing committed sequence finishes first; native safety still wins.
        /// Configured actions all share this gate; future action owners are blocked
        /// by default unless explicitly classified as passive/safety here.
        pub fn set_ledge_priority(&mut self, active: bool) {
            self.modes.ledge_priority = active;
        }

        /// Revalidate the observed ledge reservation and admit movement packets.
        pub fn movement_intents(&mut self, input: MovementProposals) -> [Intent; 2] {
            let ledge_buttons = input.ledge.owned != 0;
            let ledge_priority = input.eligible && input.ledge_active
                && (input.ledge_pending || self.ledge_priority() && !input.spacing_held
                    && input.ledge_observing.is_some_and(|watching| watching || ledge_buttons));
            self.set_ledge_priority(ledge_priority);

            let ledge_committed = input.ledge_pending || ledge_buttons;
            // An idle ledge watch yields to defense and Turbo.
            let ledge_admitted = ledge_committed
                || !input.auto_guarding
                    && (ledge_priority || !input.turbo_active && !input.out_of_shield_owns_buttons);
            [
                Intent {
                    owner: Owner::Ledge,
                    present: input.eligible && input.ledge_active
                        && ledge_admitted
                        && (ledge_buttons || input.ledge.stick.is_some() || input.ledge_pending),
                    committed: ledge_committed,
                },
                Intent {
                    owner: Owner::Spacing,
                    present: input.eligible && input.spacing_held
                        && input.spacing_requested
                        && !input.auto_guarding
                        && !input.out_of_shield_owns_buttons,
                    committed: input.spacing_committed,
                },
            ]
        }

        /// An unsubmitted spacing attack may yield. Always finish a delivered
        /// attack's release even if manual attack input arrives.
        pub fn spacing_requested(
            manual_attack: bool,
            output: crate::policies::auto_spacing::Output,
        ) -> bool {
            let controls = output.controller;
            (controls.owned != 0 || controls.stick.is_some())
                && (!manual_attack || !output.attack && controls.owned & crate::shared::native_input::MAPPER_A != 0)
        }

        /// A held L mode displaces active scripts, but never passive safety input.
        pub fn set_l_mode_hold(&mut self, mode: Option<Owner>) -> Option<Owner> {
            self.modes.ledge_priority = mode == Some(Owner::Ledge);
            self.modes.spacing_held = mode == Some(Owner::Spacing);
            let displaced = self
                .locked
                .filter(|owner| ModeRules::l_hold_displaces(mode, *owner));
            if displaced.is_some() {
                self.unlock();
            }
            displaced
        }

        pub fn set_grab_wait(&mut self, pending: bool) {
            self.modes.awaiting_grab = pending;
        }
        pub fn set_guard_threat(&mut self, incoming: bool) {
            self.modes.guard_threat = incoming;
        }
        pub fn set_counter_watch(&mut self, enabled: bool) {
            self.modes.counter_watch = enabled;
        }

        pub fn ledge_priority(&self) -> bool {
            self.modes.ledge_priority
        }
        fn unlock(&mut self) {
            self.locked = None;
            self.locked_manual = None;
        }
        /// Release only this owner when native startup/cancellation has ended it.
        pub fn release(&mut self, owner: Owner) {
            if self.locked == Some(owner) {
                self.unlock();
            }
        }
        /// Transfer an explicitly chained response after native confirmation. This
        /// retains the input snapshot; unrelated proposals must use select().
        pub fn handoff(&mut self, from: Owner, to: Owner) -> bool {
            if self.locked != Some(from) {
                return false;
            }
            self.locked = Some(to);
            true
        }
        /// Current committed owner; preparation with no committed input is None.
        pub fn current_owner(&self) -> Option<Owner> {
            self.locked
        }
        /// The shared reaction sample must follow the committed response.
        /// A missing locked target cannot be replaced by another watch.
        pub fn reaction_target(
            &self,
            roll: Option<u32>,
            shield: Option<u32>,
            dodge: Option<u32>,
        ) -> Option<u32> {
            match self.locked {
                Some(Owner::RollRead) => roll,
                Some(Owner::OutOfShield) => shield,
                Some(Owner::GrabDodge | Owner::OptionRead) => dodge,
                _ => roll.or(shield).or(dodge),
            }
        }
        /// Observe fresh physical intent continuously, but freeze the automatic
        /// admission/movement view for the lifetime of the committed owner. Explicit
        /// until-manual recipe steps still read physical_inputs().epoch().
        pub fn observe_manual(&mut self, buttons: u32, sticks: [f32; 4]) {
            self.manual.sample(buttons, sticks);
        }
        pub fn physical_inputs(&self) -> &crate::manual_controls::ManualTakeover {
            &self.manual
        }
        pub fn policy_inputs(&self) -> &crate::manual_controls::ManualTakeover {
            self.locked_manual.as_ref().unwrap_or(&self.manual)
        }
        /// Suspension prevents new automatic work. Cancellation of an active tape
        /// is explicit (disable, scene loss, native interruption or recipe handback).
        pub fn set_automatic_suspended(&mut self, active: bool) {
            self.modes.automatic_suspended = active;
        }
        pub fn automatic_suspended(&self) -> bool {
            self.modes.automatic_suspended
        }
        /// Returns the displaced owner so callers can discard its pending packet.
        pub fn set_counter_hold(&mut self, counter: bool) -> Option<Owner> {
            let previous_hold = self.modes.counter_held;
            self.modes.counter_held = counter;
            let displaced = self
                .locked
                .filter(|owner| ModeRules::counter_hold_displaces(counter, previous_hold, *owner));
            if displaced.is_some() {
                self.unlock();
            }
            displaced
        }
        /// Scope-independent admission gates shared by every owner.
        fn admissible(&self, owner: Owner) -> bool {
            self.rules().admits(owner)
        }

        /// Read the complete admission policy without mutating ownership.
        pub fn rules(&self) -> ModeRules {
            self.modes
        }
        /// Native safety can always interrupt a committed owner.
        pub fn allows(&self, owner: Owner) -> bool {
            self.rules().allows(owner, self.locked)
        }

        /// Check admission after releasing a particular owner without changing state.
        pub fn allows_after_release(&self, owner: Owner, releasing: Owner) -> bool {
            if self.locked != Some(releasing) {
                return self.allows(owner);
            }
            self.admissible(owner)
        }

        pub fn select(&mut self, valid_scope: bool, intents: &[Intent]) -> Option<Owner> {
            self.select_with_mask(valid_scope, intents).0
        }

        /// Capture admissible proposals before changing the committed owner.
        pub fn select_with_mask(&mut self, valid_scope: bool, intents: &[Intent]) -> (Option<Owner>, u16) {
            if !valid_scope {
                self.unlock();
                self.modes = ModeRules::default();
                return (None, 0);
            }
            if self.locked.is_some_and(|owner| {
                !intents
                    .iter()
                    .any(|intent| intent.owner == owner && intent.present && intent.committed)
            }) {
                self.unlock();
            }
            let mut eligible = 0u16;
            let winning_intent = intents
                .iter()
                .filter(|intent| intent.present && self.allows(intent.owner))
                .inspect(|intent| eligible |= 1 << intent.owner as u8)
                .max_by_key(|intent| self.modes.selection_priority(intent.owner));
            let committed_owner = winning_intent
                .filter(|intent| intent.committed)
                .map(|intent| intent.owner);
            if committed_owner != self.locked {
                self.locked_manual = committed_owner.map(|_| self.manual);
            }
            self.locked = committed_owner;
            (winning_intent.map(|intent| intent.owner), eligible)
        }
    }

    #[cfg(test)]
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/unit/controller_action_owner_takeover.rs"
    ));
}
pub mod fighter_capabilities {
    //! Verified fighter-specific input adapters, not a roster of native move abilities.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Capability {
        MeleeCounter,
        ProjectileReflector,
        FairFollowup,
        TripFollowup,
    }

    pub const fn supported_fighters(capability: Capability) -> &'static [i32] {
        match capability {
            Capability::MeleeCounter => &[crate::fighters::fighter_kinds::LUCINA],
            Capability::ProjectileReflector => &[crate::fighters::fighter_kinds::MR_GAME_AND_WATCH],
            Capability::FairFollowup | Capability::TripFollowup => {
                &[crate::fighters::fighter_kinds::KIRBY]
            }
        }
    }

    pub fn supports(kind: i32, capability: Capability) -> bool {
        supported_fighters(capability).contains(&kind)
    }

    #[cfg(test)]
    mod tests {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/unit/controller_fighter_capabilities.rs"
        ));
    }
}
pub mod mode_rules {
    //! Admission, commitment and safety rules for controller action owners.
    use super::action_owner::Owner;
    use super::fighter_capabilities::Capability;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Activation {
        Automatic,
        HeldCounter,
        PassiveOrExplicit,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FeatureRule {
        pub priority: u8,
        pub activation: Activation,
        pub exclusive_output: bool,
        pub ledge_compatible: bool,
        pub capability: Option<Capability>,
    }

    impl FeatureRule {
        pub fn supports_fighter(self, kind: i32) -> bool {
            self.capability.map_or(true, |capability| {
                super::fighter_capabilities::supports(kind, capability)
            })
        }
    }

    /// Highest rank wins among new proposals. Each row also defines activation,
    /// full-packet ownership, compatibility with a ledge reservation and fighter support.
    /// Committed actions and native delivery receipts are checked before ranking.
    pub const fn feature(owner: Owner) -> FeatureRule {
        rule(owner, false, true)
    }

    // A shield tail protects movement without suppressing a new punish.
    // An acquired ledge response takes precedence over that tail.
    const fn rule(owner: Owner, ledge_reserved: bool, incoming: bool) -> FeatureRule {
        use Activation::*;
        use Owner::*;
        let (priority, activation, exclusive_output, ledge_compatible, capability) = match owner {
            Safety      => (17, PassiveOrExplicit, true , true,  None),
            GrabDodge   => (16, Automatic,         true,  true,  None),
            OutOfShield => (15, Automatic,         true,  true,  None),
            OptionRead  => (14, Automatic,         true,  true,  None),
            RollRead    => (13, Automatic,         true,  true,  None),
            Counter     => (12, HeldCounter,       true,  false, Some(Capability::MeleeCounter)),
            Reflect     => (11, Automatic,         true,  false, Some(Capability::ProjectileReflector)),
            Defense     => (if incoming { 10 } else { 6 }, PassiveOrExplicit, false, true, None),
            Trip        => ( 8, Automatic,         true,  false, Some(Capability::TripFollowup)),
            Fair        => ( 7, Automatic,         true,  false, Some(Capability::FairFollowup)),
            Trump       => ( 5, PassiveOrExplicit, true,  false, None),
            Ledge       => (if ledge_reserved { 9 } else { 4 }, PassiveOrExplicit, true, true, None),
            Spacing     => ( 3, PassiveOrExplicit, false, false, None),
            Turbo       => ( 2, PassiveOrExplicit, false, true,  None),
            Posture     => ( 1, PassiveOrExplicit, false, true,  None),
        };
        FeatureRule {
            priority,
            activation,
            exclusive_output,
            ledge_compatible,
            capability,
        }
    }

    /// Held controls are reservations only after acquisition.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct ModeRules {
        pub awaiting_grab: bool,
        pub guard_threat: bool,
        pub ledge_priority: bool,
        pub automatic_suspended: bool,
        pub counter_held: bool,
        pub counter_watch: bool,
        pub spacing_held: bool,
    }

    /// Resolves held-mode precedence without changing policy state or acknowledging input.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct HeldModes {
        pub ledge_active: bool,
        pub l_owner: Option<Owner>,
        pub automatic_suspended: bool,
        pub spacing_active: bool,
        /// Effective Counter hold, distinct from an acquired reservation.
        pub counter_watch: bool,
    }

    impl HeldModes {
        /// A held Counter watches without reserving input until acquisition.
        /// A committed ledge tape suppresses that watch until its final release.
        pub fn resolve_controller(
            committed_ledge: bool,
            counter_held: bool,
            counter_acquired: bool,
            spacing_held: bool,
            ledge_requested: bool,
            custom_button: bool,
            reserves_automatic: bool,
        ) -> Self {
            let counter_watch = counter_held && !committed_ledge;
            Self {
                counter_watch,
                ..Self::resolve_committed_ledge(
                    committed_ledge,
                    (counter_watch && counter_acquired).then_some(Owner::Counter),
                    spacing_held,
                    ledge_requested,
                    custom_button,
                    reserves_automatic,
                )
            }
        }

        /// A selected ledge tape owns its activation until completion; other
        /// held modes cannot cancel it between emitted input steps.
        pub fn resolve_committed_ledge(
            committed_ledge: bool,
            defensive_owner: Option<Owner>,
            spacing_held: bool,
            ledge_requested: bool,
            custom_button: bool,
            reserves_automatic: bool,
        ) -> Self {
            if committed_ledge {
                Self { l_owner: Some(Owner::Ledge), ..Self::resolve(None, false, true, false, true) }
            } else {
                Self::resolve(defensive_owner, spacing_held, ledge_requested,
                    custom_button, reserves_automatic)
            }
        }

        pub fn resolve(
            defensive_owner: Option<Owner>,
            spacing_held: bool,
            ledge_requested: bool,
            custom_button: bool,
            reserves_automatic: bool,
        ) -> Self {
            let ledge_active = ledge_requested && (!spacing_held || custom_button);
            let l_owner = if defensive_owner.is_some() || custom_button {
                None
            } else if spacing_held {
                Some(Owner::Spacing)
            } else {
                None
            };
            Self {
                ledge_active,
                l_owner,
                automatic_suspended: defensive_owner.is_some() || custom_button || reserves_automatic,
                spacing_active: l_owner == Some(Owner::Spacing),
                counter_watch: defensive_owner == Some(Owner::Counter),
            }
        }
    }

    /// Held preferences relevant to lifecycle preservation, not new-action admission.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct LifecycleModes {
        pub spacing_held: bool,
        pub counter_held: bool,
        pub grab_dodge_enabled: bool,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct PreemptionPlan {
        pub keep_counter: bool,
        pub keep_spacing: bool,
        pub keep_ledge_defense: bool,
        pub keep_out_of_shield: bool,
        pub keep_dodge_response: bool,
        pub keep_dodge_defense: bool,
    }

    impl LifecycleModes {
        pub fn preemption(self, winner: Option<Owner>) -> PreemptionPlan {
            let spacing_defense = winner == Some(Owner::Spacing) && self.spacing_held;
            PreemptionPlan {
                keep_counter: winner == Some(Owner::Counter)
                    || winner == Some(Owner::GrabDodge) && self.counter_held,
                keep_spacing: winner == Some(Owner::Spacing),
                keep_ledge_defense: matches!(winner, Some(Owner::Ledge | Owner::Defense))
                    || spacing_defense,
                keep_out_of_shield: winner == Some(Owner::OutOfShield) || spacing_defense
                    || self.spacing_held && winner == Some(Owner::Defense),
                keep_dodge_response: winner == Some(Owner::OptionRead),
                keep_dodge_defense: winner == Some(Owner::GrabDodge)
                    || matches!(winner, Some(Owner::Spacing | Owner::Counter))
                        && self.grab_dodge_enabled,
            }
        }

        pub fn retain_suspended_counter(self, awaiting_receipt: bool) -> bool {
            self.counter_held || awaiting_receipt
        }

    }

    impl ModeRules {
        // Spacing can yield even during its attack/release pair. A held L
        // must not displace the same response on the next controller poll.
        fn spacing_response(owner: Owner) -> bool {
            Self::automatic(owner) || owner == Owner::Defense
        }

        /// These responses keep watching during held modes and playback.
        /// Their relative priority also governs interruption of an active response.
        pub fn priority_response(owner: Owner) -> bool {
            matches!(owner, Owner::GrabDodge | Owner::OutOfShield | Owner::OptionRead | Owner::RollRead)
        }

        pub fn automatic(owner: Owner) -> bool {
            matches!(
                feature(owner).activation,
                Activation::Automatic | Activation::HeldCounter
            )
        }

        pub fn selection_priority(self, owner: Owner) -> u8 {
            rule(owner, self.ledge_priority, self.guard_threat).priority
        }

        pub fn admits(self, owner: Owner) -> bool {
            if self.awaiting_grab && !Self::permits_grab_wait(owner, None) {
                return false;
            }
            if Self::priority_response(owner) {
                return true;
            }
            if self.counter_held {
                return matches!(owner, Owner::Safety | Owner::Counter);
            }
            if feature(owner).activation == Activation::HeldCounter {
                return self.counter_watch && !self.ledge_priority && !self.automatic_suspended;
            }
            (!self.automatic_suspended || !Self::automatic(owner))
                && (!self.ledge_priority || feature(owner).ledge_compatible)
        }

        /// A committed tape includes its neutral waits and release. A new
        /// priority response must outrank it. Native safety always wins.
        pub fn allows(self, owner: Owner, committed: Option<Owner>) -> bool {
            if owner == Owner::Safety || committed == Some(owner) {
                return true;
            }
            if !self.admits(owner) {
                return false;
            }
            match committed {
                None => true,
                Some(active) if Self::priority_response(owner) =>
                    self.selection_priority(owner) > self.selection_priority(active),
                Some(Owner::Spacing) => self.spacing_held && Self::spacing_response(owner),
                _ => false,
            }
        }

        /// An observed cliff option can displace ordinary assists only.
        pub fn ledge_displaces(owner: Owner) -> bool {
            matches!(owner, Owner::Spacing | Owner::Trip | Owner::Fair | Owner::Trump)
        }

        pub fn permits_grab_wait(owner: Owner, source: Option<Owner>) -> bool {
            matches!(owner, Owner::Safety | Owner::Defense) || Some(owner) == source
        }

        pub fn permits_walk(owner: Option<Owner>, output: crate::shared::observations::gameplay::ControllerOutput) -> bool {
            matches!(owner, None | Some(Owner::Spacing | Owner::Ledge))
                && output.owned == 0 && output.requested == 0 && output.stick.is_none()
        }

        pub fn l_hold_displaces(mode: Option<Owner>, committed: Owner) -> bool {
            mode.is_some()
                && Some(committed) != mode
                && committed != Owner::Safety
                && !Self::priority_response(committed)
                && !(mode == Some(Owner::Spacing) && Self::spacing_response(committed))
        }

        pub fn counter_hold_displaces(held: bool, previous: bool, committed: Owner) -> bool {
            held && !Self::priority_response(committed) && !matches!(committed, Owner::Safety | Owner::Counter)
                || previous && committed == Owner::Counter && !held
        }
    }
}
pub(crate) mod up_b_receipt {
    //! Bounded input-free wait for a direct automatic Up-B startup.
    use crate::policies::move_input::{DeliveryBudget, UpBReceipt};
    use crate::shared::observations::gameplay::GameplayContext;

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
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/unit/controller_up_b_receipt.rs"
    ));
}
