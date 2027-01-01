//! Controller-facing contracts: action ownership and Up-B receipts.

pub mod action_owner {
    //! One committed action owner, independent of controller polling frequency.
    //! Mode rules govern admission and explicit handoffs.
    //! Explicit cancellation and completion release both input and decision locks.
    use super::mode_rules::ModeRules;
    use crate::shared::observations::gameplay::ControllerOutput;
    use crate::assistance::survival::tech_input::TechOutput;
    /// Native grab startup, pull, hold, pummel, release and throw belong to the
    /// player's grab interaction. No automated punish may inject a throw here.
    pub fn native_grab_active(status: i32) -> bool {
        matches!(status, crate::fighters::native_states::CATCH..=crate::fighters::native_states::THROW)
    }

    /// Discriminants are stable trace bits. Priority lives in mode_rules::feature.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Owner {
        Safety, GrabDodge, OptionRead, Trip, Fair, Trump, Ledge, AutoReact,
        Defense, Turbo, Posture, OutOfShield,
        // Bit 12 is reserved for old recordings of the retired Reflect action.
        Counter = 13, Spacing,
    }

    impl Owner {
        pub const ALL: [Self; 14] = [
            Self::Safety, Self::GrabDodge, Self::OptionRead, Self::Trip, Self::Fair, Self::Trump,
            Self::Ledge, Self::AutoReact, Self::Defense, Self::Turbo, Self::Posture,
            Self::OutOfShield, Self::Counter, Self::Spacing,
        ];

        pub const fn label(self) -> &'static str {
            match self {
                Self::Safety => "Safety", Self::GrabDodge => "Grab dodge", Self::OptionRead => "Dodge follow-up",
                Self::Trip => "Trip follow-up", Self::Fair => "Fair follow-up", Self::Trump => "Ledge trump",
                Self::Ledge => "Sequence", Self::AutoReact => "Reaction", Self::Defense => "Defense",
                Self::Turbo => "Turbo / pivot", Self::Posture => "Posture", Self::OutOfShield => "Out of shield",
                Self::Counter => "Counter", Self::Spacing => "Spacing",
            }
        }
    }

    /// Ownership of a single delivered report is independent of whether the
    /// policy reserves later polls. Never mask the system or pause buttons.
    pub fn winning_output(
        winner: Option<Owner>,
        held_turbo: bool,
        mut output: ControllerOutput,
    ) -> ControllerOutput {
        let takeover = match winner {
            None | Some(Owner::Posture) => false,
            Some(Owner::Turbo) => held_turbo,
            Some(_) => true,
        };
        if takeover {
            output.owned |= crate::assistance::ledge_trap::SEQUENCE_BUTTONS;
            output.stick.get_or_insert([0.; 2]);
        }
        output
    }

    /// Exactly one native safety phase owns a packet. Capture mash, final launch
    /// DI, imminent tech, then early SDI is the fixed precedence. A losing tech
    /// proposal receives no mapper acknowledgment and cannot spend its lockout.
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
        use crate::shared::native_input::{MAPPER_RIGHT_STICK_DIRECTIONS, MAPPER_STICK_CLICKS, MAPPER_ZR};
        let select_tech = if tech.press {
            urgent || di.is_none()
        } else {
            tech.owns_guard
        };
        let selected_tech = (mash.is_none() && select_tech).then_some(tech);
        let requested = if selected_tech.is_some_and(|tech| tech.press) { MAPPER_ZR } else { 0 };
        let mut owned = requested | selected_tech.map_or(0, TechOutput::owned_buttons);
        if mash.is_some() {
            // A physical C-stick attack can also arrive through digital aliases.
            owned |= MAPPER_RIGHT_STICK_DIRECTIONS | MAPPER_STICK_CLICKS;
        }
        let output = ControllerOutput {
            requested,
            owned,
            stick: mash.or_else(|| {
                if let Some(tech) = selected_tech {
                    tech.owns_guard.then_some([0.; 2])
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
        // Once the threat clears, a passive shield tail yields to a new
        // response. Keep its real owner for packet selection and feedback.
        fn priority_owner(&self, incoming: bool) -> Owner {
            if self.owner == Owner::OutOfShield && !self.committed && !incoming {
                Owner::Defense
            } else {
                self.owner
            }
        }

        pub fn committed(owner: Owner, present: bool) -> Self {
            Self { owner, present, committed: true }
        }
        pub fn passive(owner: Owner, present: bool) -> Self {
            Self { owner, present, committed: false }
        }
        pub fn input_sequence(owner: Owner, owned_buttons: u32) -> Self {
            Self::committed(owner, owned_buttons != 0)
        }
    }

    /// Tracks the ownership status of various action sources, including ledge priority and manual takeover.
    #[derive(Default)]
    pub struct ActionOwnership {
        locked: Option<Owner>,
        delivered: bool,
        modes: ModeRules,
        manual: crate::manual_controls::ManualTakeover,
        locked_shield: Option<bool>,
    }
    impl ActionOwnership {
        pub const fn new() -> Self {
            Self {
                locked: None,
                delivered: false,
                modes: ModeRules {
                    awaiting_grab: false,
                    guard_threat: false,
                    shielding: false,
                    ledge_priority: false,
                    automatic_suspended: false,
                    counter_watch: false,
                    spacing_held: false,
                    ledge_held: false,
                },
                manual: crate::manual_controls::ManualTakeover::new(),
                locked_shield: None,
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
            // A blocked shield proposal cannot suppress movement.
            let shield_blocks = input.out_of_shield_owns_buttons && self.allows(Owner::OutOfShield);
            let movement_free = !input.auto_guarding && !shield_blocks;
            let ledge_movement = input.ledge.stick.is_some() && !input.auto_guarding
                && (ledge_priority || !input.turbo_active && !shield_blocks);
            [
                Intent {
                    owner: Owner::Ledge,
                    present: input.eligible && input.ledge_active && (ledge_committed || ledge_movement),
                    committed: ledge_committed,
                },
                Intent {
                    owner: Owner::Spacing,
                    present: input.eligible && input.spacing_held && input.spacing_requested && movement_free,
                    committed: input.spacing_committed,
                },
            ]
        }

        /// Manual buttons pause walking. A ready poke and its release own
        /// the controller for the same reasons as other reactions.
        pub fn spacing_requested(manual_attack: bool, output: crate::assistance::auto_spacing::Output) -> bool {
            let controls = output.controller;
            (controls.owned != 0 || controls.stick.is_some())
                && (!manual_attack || controls.owned & crate::shared::native_input::MAPPER_A != 0)
        }

        /// Only undelivered proposals can be displaced by a new hold.
        pub fn set_l_mode_hold(&mut self, mode: Option<Owner>) -> Option<Owner> {
            self.modes.ledge_priority = mode == Some(Owner::Ledge);
            self.modes.ledge_held = self.modes.ledge_priority;
            self.modes.spacing_held = mode == Some(Owner::Spacing);
            let owner = self.locked?;
            if self.delivered || !ModeRules::l_hold_displaces(mode, owner) {
                return None;
            }
            self.unlock();
            Some(owner)
        }

        pub fn set_grab_wait(&mut self, pending: bool) {
            self.modes.awaiting_grab = pending;
        }
        pub fn set_shielding(&mut self, shielding: bool) {
            self.modes.shielding = shielding;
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
        pub fn set_ledge_hold(&mut self, held: bool) {
            self.modes.ledge_held = held;
        }

        /// The mapper acknowledges the selected sequence, including authored neutral steps.
        pub fn acknowledge_action(&mut self, owner: Owner) {
            if self.locked == Some(owner) && ModeRules::sequence(owner) {
                self.delivered = true;
            }
        }

        pub fn status(&self, buttons: u32) -> &'static str {
            if self.modes.awaiting_grab { return "Waiting for native grab"; }
            if self.delivered { return "Active: finishing delivered sequence"; }
            if self.locked.is_some() { return "Active: input reserved"; }
            if (self.modes.spacing_held || buttons & crate::manual_controls::TURBO_TRIGGER != 0)
                && self.manual.movement_override(buttons) {
                return "Movement paused: manual input";
            }
            if self.modes.blocks_new_offense() { return "Automatic attacks blocked by active mode"; }
            if self.modes.counter_watch { return "Waiting for counter threat"; }
            "No input reservation"
        }

        pub fn protected(&self, owner: Owner) -> bool {
            self.delivered && self.locked == Some(owner)
        }

        fn unlock(&mut self) {
            self.delivered = false;
            self.locked = None;
            self.locked_shield = None;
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
            if !self.modes.admits(to) {
                self.unlock();
                return false;
            }
            self.delivered = false;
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
            reaction: Option<u32>,
            shield: Option<u32>,
            dodge: Option<u32>,
        ) -> Option<u32> {
            match self.locked {
                Some(Owner::AutoReact) => reaction,
                Some(Owner::OutOfShield) => shield,
                Some(Owner::GrabDodge | Owner::OptionRead) => dodge,
                _ => reaction.or(shield).or(dodge),
            }
        }
        /// Handback steps always see new physical edges. Freeze only the shield
        /// state at acquisition so unrelated holds cannot change a running recipe.
        pub fn observe_manual(&mut self, buttons: u32, sticks: [f32; 4]) {
            self.manual.sample(buttons, sticks);
        }
        pub fn physical_inputs(&self) -> &crate::manual_controls::ManualTakeover {
            &self.manual
        }
        pub fn policy_shield_held(&self) -> bool {
            self.locked_shield.unwrap_or_else(|| self.manual.shield_held())
        }
        /// Suspension prevents new automatic work. Cancellation of an active tape
        /// is explicit (disable, scene loss, native interruption or recipe handback).
        pub fn set_automatic_suspended(&mut self, active: bool) {
            self.modes.automatic_suspended = active;
        }
        pub fn automatic_suspended(&self) -> bool {
            self.modes.automatic_suspended
        }
        /// Read the complete admission policy without mutating ownership.
        pub fn rules(&self) -> ModeRules {
            self.modes
        }
        /// A mapped sequence owns even its neutral waits and final release.
        pub fn allows(&self, owner: Owner) -> bool {
            if self.delivered {
                return self.locked == Some(owner);
            }
            if self.locked == Some(owner) && ModeRules::offensive(owner)
                && self.modes.blocks_new_offense() {
                return false;
            }
            self.rules().allows(owner, self.locked)
        }

        /// Check admission after releasing a particular owner without changing state.
        pub fn allows_after_release(&self, owner: Owner, releasing: Owner) -> bool {
            if self.delivered || self.locked != Some(releasing) {
                return self.allows(owner);
            }
            self.modes.admits(owner)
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
                !self.allows(owner) || !intents.iter().any(|intent| intent.owner == owner && intent.present && intent.committed)
            }) {
                self.unlock();
            }
            let mut eligible = 0u16;
            let winning_intent = intents
                .iter()
                .filter(|intent| intent.present)
                .filter_map(|intent| {
                    let priority = intent.priority_owner(self.modes.guard_threat);
                    if !self.allows(intent.owner) || (priority != intent.owner && !self.allows(priority)) {
                        return None;
                    }
                    eligible |= 1 << intent.owner as u8;
                    Some((intent, self.modes.selection_priority(priority)))
                })
                .max_by_key(|(intent, priority)| (*priority, intent.owner == Owner::Defense))
                .map(|(intent, _)| intent);
            let committed_owner = winning_intent.filter(|intent| intent.committed).map(|intent| intent.owner);
            if committed_owner != self.locked {
                self.delivered = false;
                self.locked_shield = committed_owner.map(|_| self.manual.shield_held());
            }
            self.locked = committed_owner;
            (winning_intent.map(|intent| intent.owner), eligible)
        }
    }

    #[cfg(test)]
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/controller_action_owner_takeover.rs"));
}
pub use crate::fighters::capabilities as fighter_capabilities;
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
        pub ledge_compatible: bool,
        pub capability: Option<Capability>,
    }

    impl FeatureRule {
        pub fn supports_fighter(self, kind: i32) -> bool {
            self.capability.is_none_or(|capability| {
                super::fighter_capabilities::supports(kind, capability)
            })
        }
    }

    /// Highest rank wins among new proposals. Each row also defines activation,
    /// compatibility with a ledge reservation and fighter support.
    /// Committed actions and native delivery receipts are checked before ranking.
    pub const fn feature(owner: Owner) -> FeatureRule {
        rule(owner, false, true)
    }

    // A shield tail protects movement without suppressing a new punish.
    // An acquired ledge response takes precedence over that tail.
    const fn rule(owner: Owner, ledge_reserved: bool, incoming: bool) -> FeatureRule {
        use Activation::*;
        use Owner::*;
        let (priority, activation, ledge_compatible, capability) = match owner {
            Safety      => (18, PassiveOrExplicit, true,  None),
            GrabDodge   => (17, Automatic,         true,  None),
            Counter     => (16, HeldCounter,       false, Some(Capability::DownSpecialCounter)),
            OutOfShield => (14, Automatic,         true,  None),
            OptionRead  => (13, Automatic,         true,  None),
            AutoReact   => (12, Automatic,         true,  None),
            Defense     => (if incoming { 15 } else { 6 }, PassiveOrExplicit, true, None),
            Trip        => ( 8, Automatic,         false, Some(Capability::TripFollowup)),
            Fair        => ( 7, Automatic,         false, Some(Capability::FairFollowup)),
            Trump       => ( 5, PassiveOrExplicit, false, None),
            Ledge       => (if ledge_reserved { 9 } else { 4 }, PassiveOrExplicit, true, None),
            Spacing     => ( 3, PassiveOrExplicit, false, None),
            Turbo       => ( 2, PassiveOrExplicit, true,  None),
            Posture     => ( 1, PassiveOrExplicit, true,  None),
        };
        FeatureRule { priority, activation, ledge_compatible, capability }
    }

    /// Held controls are reservations only after acquisition.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct ModeRules {
        pub awaiting_grab: bool,
        pub guard_threat: bool,
        pub shielding: bool,
        pub ledge_priority: bool,
        pub automatic_suspended: bool,
        pub counter_watch: bool,
        pub spacing_held: bool,
        pub ledge_held: bool,
    }

    /// Resolves held-mode precedence without changing policy state or acknowledging input.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct HeldModes {
        pub ledge_active: bool,
        pub l_owner: Option<Owner>,
        pub automatic_suspended: bool,
        pub spacing_active: bool,
        /// A matched threat produces a single winning report.
        pub counter_watch: bool,
    }

    impl HeldModes {
        /// A held Counter watches without acquiring a reservation.
        /// An active ledge script retains its controls through its final release.
        pub fn resolve_controller(
            committed_ledge: bool,
            counter_held: bool,
            spacing_held: bool,
            ledge_requested: bool,
            custom_button: bool,
            reserves_automatic: bool,
        ) -> Self {
            let spacing_active = spacing_held && !committed_ledge && !counter_held && !custom_button;
            Self {
                counter_watch: counter_held && !committed_ledge,
                ledge_active: committed_ledge || ledge_requested && !spacing_active,
                l_owner: if committed_ledge { Some(Owner::Ledge) } else { spacing_active.then_some(Owner::Spacing) },
                automatic_suspended: committed_ledge || custom_button || reserves_automatic,
                spacing_active,
            }
        }
    }

    /// Held preferences relevant to lifecycle preservation, not new-action admission.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct LifecycleModes {
        pub spacing_held: bool,
        pub grab_dodge_enabled: bool,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct PreemptionPlan {
        pub keep_posture: bool,
        pub keep_turbo: bool,
        pub keep_reaction: bool,
        pub keep_guard_history: bool,
        pub keep_trump: bool,
        pub keep_spacing: bool,
        pub keep_ledge_defense: bool,
        pub keep_out_of_shield: bool,
        pub keep_dodge_response: bool,
        pub keep_dodge_defense: bool,
    }

    impl LifecycleModes {
        pub fn preemption(self, winner: Option<Owner>) -> PreemptionPlan {
            let spacing_defense = winner == Some(Owner::Spacing) && self.spacing_held;
            let keep_ledge_defense = matches!(winner, Some(Owner::Ledge | Owner::Defense)) || spacing_defense;
            PreemptionPlan {
                keep_posture: matches!(winner, None | Some(Owner::Posture)),
                keep_turbo: matches!(winner, None | Some(Owner::Turbo)),
                keep_reaction: winner == Some(Owner::AutoReact),
                keep_guard_history: winner.is_none() || keep_ledge_defense,
                keep_trump: winner == Some(Owner::Trump),
                keep_spacing: winner == Some(Owner::Spacing),
                keep_ledge_defense,
                keep_out_of_shield: winner == Some(Owner::OutOfShield) || spacing_defense
                    || self.spacing_held && winner == Some(Owner::Defense),
                keep_dodge_response: winner == Some(Owner::OptionRead),
                keep_dodge_defense: winner == Some(Owner::GrabDodge)
                    || matches!(winner, Some(Owner::Spacing | Owner::Counter)) && self.grab_dodge_enabled,
            }
        }
    }

    impl ModeRules {
        pub fn offensive(owner: Owner) -> bool {
            matches!(owner, Owner::AutoReact | Owner::OptionRead | Owner::OutOfShield | Owner::Trip | Owner::Fair)
        }

        pub fn sequence(owner: Owner) -> bool {
            Self::offensive(owner) || matches!(owner, Owner::Ledge | Owner::Trump)
        }

        pub fn blocks_new_offense(self) -> bool {
            self.ledge_held || self.ledge_priority || self.automatic_suspended
        }

        /// Rank fresh responses separately from delivered sequences.
        pub fn priority_response(owner: Owner) -> bool {
            matches!(owner, Owner::GrabDodge | Owner::OutOfShield | Owner::OptionRead | Owner::AutoReact)
        }

        pub fn automatic(owner: Owner) -> bool {
            matches!(feature(owner).activation, Activation::Automatic | Activation::HeldCounter)
        }

        pub fn selection_priority(self, owner: Owner) -> u8 {
            rule(owner, self.ledge_priority, self.guard_threat).priority
        }

        pub fn admits(self, owner: Owner) -> bool {
            if self.awaiting_grab && !Self::permits_grab_wait(owner, None) {
                return false;
            }
            if matches!(owner, Owner::Safety | Owner::GrabDodge) {
                return true;
            }
            // A fresh shield cancel needs guard. Its neutral release can
            // continue under the existing reservation after guard ends.
            if self.spacing_held && owner == Owner::OutOfShield && !self.shielding {
                return false;
            }
            if self.blocks_new_offense() && Self::offensive(owner) {
                return false;
            }
            if feature(owner).activation == Activation::HeldCounter {
                return self.counter_watch && !self.ledge_priority && !self.automatic_suspended;
            }
            (!self.automatic_suspended || !Self::automatic(owner))
                && (!self.ledge_priority || feature(owner).ledge_compatible)
        }

        /// Compare reservations before mapped delivery. ActionOwnership protects delivered work.
        pub fn allows(self, owner: Owner, committed: Option<Owner>) -> bool {
            if owner == Owner::Safety || committed == Some(owner) {
                return true;
            }
            if !self.admits(owner) {
                return false;
            }
            match committed {
                None => true,
                Some(active) if Self::priority_response(owner) || owner == Owner::Counter
                    || owner == Owner::Defense && self.guard_threat =>
                    self.selection_priority(owner) > self.selection_priority(active),
                // Grab dodge and counter already use the priority comparison above.
                Some(Owner::Spacing) => self.spacing_held && (owner == Owner::Defense || Self::offensive(owner)),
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

        pub fn l_hold_displaces(mode: Option<Owner>, committed: Owner) -> bool {
            mode.is_some() && Some(committed) != mode
                && !(mode == Some(Owner::Spacing) && Self::offensive(committed))
                && !matches!(committed, Owner::Safety | Owner::GrabDodge | Owner::Defense)
        }
    }
}
