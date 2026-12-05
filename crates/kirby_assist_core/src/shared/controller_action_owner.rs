//! One committed action owner, independent of controller polling frequency.
//! Priority admits new work; only native safety interrupts a committed tape.
//! Explicit cancellation and completion release both input and decision locks.
use super::mode_rules::ModeRules;
/// Native grab startup, pull, hold, pummel, release and throw belong to the
/// player's grab interaction. No automated punish may inject a throw here.
pub fn native_grab_active(status: i32) -> bool {
    matches!(
        status,
        crate::fighters::native_states::CATCH..=crate::fighters::native_states::THROW
    )
}

/// The owner of a committed action,
/// determining which gameplay source controls the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// `Safety` option in the `Owner` Smash policy state.
    Safety,
    /// `GrabDodge` option in the `Owner` Smash policy state.
    GrabDodge,
    /// `OptionRead` option in the `Owner` Smash policy state.
    OptionRead,
    /// `Trip` option in the `Owner` Smash policy state.
    Trip,
    /// `Fair` option in the `Owner` Smash policy state.
    Fair,
    /// `Trump` option in the `Owner` Smash policy state.
    Trump,
    /// `Ledge` option in the `Owner` Smash policy state.
    Ledge,
    /// `RollRead` option in the `Owner` Smash policy state.
    RollRead,
    /// `Defense` option in the `Owner` Smash policy state.
    Defense,
    /// `Turbo` option in the `Owner` Smash policy state.
    Turbo,
    /// `Posture` option in the `Owner` Smash policy state.
    Posture,
    /// `OutOfShield` option in the `Owner` Smash policy state.
    OutOfShield,
    /// `Reflect` option in the `Owner` Smash policy state.
    Reflect,
    /// Configured melee counter.
    Counter,
    Spacing,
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
    mut output: crate::shared::observations::gameplay::ControllerOutput,
) -> crate::shared::observations::gameplay::ControllerOutput {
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
    tech: crate::shared::survival::tech_input::TechOutput,
    mash: Option<[f32; 2]>,
    di: Option<[f32; 2]>,
    sdi: Option<[f32; 2]>,
) -> (
    crate::shared::observations::gameplay::ControllerOutput,
    Option<crate::shared::survival::tech_input::TechOutput>,
) {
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
    tech: crate::shared::survival::tech_input::TechOutput,
    mash: Option<[f32; 2]>,
    di: Option<[f32; 2]>,
    sdi: Option<[f32; 2]>,
    urgent: bool,
) -> (
    crate::shared::observations::gameplay::ControllerOutput,
    Option<crate::shared::survival::tech_input::TechOutput>,
) {
    let tech_has_priority = mash.is_none()
        && (di.is_none() || tech.owns_guard && !tech.press || urgent && tech.press)
        && (tech.press || tech.owns_guard);
    let selected_tech = tech_has_priority.then_some(tech);
    let output = crate::shared::observations::gameplay::ControllerOutput {
        requested: if selected_tech.is_some_and(|tech| tech.press) {
            crate::shared::native_input::MAPPER_ZR
        } else {
            0
        },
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

/// Represents the intent of an action owner, including whether it is present and committed.
#[derive(Clone, Copy)]
pub struct Intent {
    /// Runtime owner value used by Intent..
    pub owner: Owner,
    /// Runtime present value used by Intent..
    pub present: bool,
    /// Runtime committed value used by Intent..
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
    /// Returns the `input_sequence` result.
    pub fn input_sequence(owner: Owner, owned_buttons: u32) -> Self {
        Self::sequence_receipt(owner, owned_buttons, false)
    }
}

/// Tracks the ownership status of various action sources, including ledge priority and manual takeover.
#[derive(Default)]
pub struct ActionOwnership {
    /// Runtime locked value used by ActionOwnership..
    locked: Option<Owner>,
    /// Runtime ledge priority value used by ActionOwnership..
    ledge_priority: bool,
    /// Runtime automatic suspended value used by ActionOwnership..
    automatic_suspended: bool,
    held_counter: Option<Owner>,
    spacing_held: bool,
    /// Runtime manual value used by ActionOwnership..
    manual: crate::manual_controls::ManualTakeover,
    /// Runtime locked manual value used by ActionOwnership..
    locked_manual: Option<crate::manual_controls::ManualTakeover>,
}
impl ActionOwnership {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            locked: None,
            ledge_priority: false,
            automatic_suspended: false,
            held_counter: None,
            spacing_held: false,
            manual: crate::manual_controls::ManualTakeover::new(),
            locked_manual: None,
        }
    }
    /// An observed ledge visit reserves admission ahead of new general reads.
    /// An existing committed sequence finishes first; native safety still wins.
    /// Configured actions all share this gate; future action owners are blocked
    /// by default unless explicitly classified as passive/safety here.
    pub fn set_ledge_priority(&mut self, active: bool) {
        self.ledge_priority = active;
    }

    /// A held L mode displaces active scripts, but never passive safety input.
    pub fn set_l_mode_hold(&mut self, mode: Option<Owner>) -> Option<Owner> {
        self.ledge_priority = mode == Some(Owner::Ledge);
        self.spacing_held = mode == Some(Owner::Spacing);
        let displaced = self
            .locked
            .filter(|owner| ModeRules::l_hold_displaces(mode, *owner));
        if displaced.is_some() {
            self.unlock();
        }
        displaced
    }

    /// Determines whether the `ledge_priority` condition holds.
    pub fn ledge_priority(&self) -> bool {
        self.ledge_priority
    }
    /// Updates the `unlock` state using the supplied inputs.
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
    /// Checks whether the supplied owner is managed automatically.
    fn automatic(owner: Owner) -> bool {
        ModeRules::automatic(owner)
    }
    /// Determines whether the `automatic_active` condition holds.
    pub fn automatic_active(&self) -> bool {
        self.locked.is_some_and(Self::automatic)
    }
    /// Observe fresh physical intent continuously, but freeze the automatic
    /// admission/movement view for the lifetime of the committed owner. Explicit
    /// until-manual recipe steps still read physical_inputs().epoch().
    pub fn observe_manual(&mut self, buttons: u32, sticks: [f32; 4]) {
        self.manual.sample(buttons, sticks);
    }
    /// Returns the `physical_inputs` result.
    pub fn physical_inputs(&self) -> &crate::manual_controls::ManualTakeover {
        &self.manual
    }
    /// Returns the `policy_inputs` result.
    pub fn policy_inputs(&self) -> &crate::manual_controls::ManualTakeover {
        self.locked_manual.as_ref().unwrap_or(&self.manual)
    }
    /// Suspension prevents new automatic work. Cancellation of an active tape
    /// is explicit (disable, scene loss, native interruption or recipe handback).
    pub fn set_automatic_suspended(&mut self, active: bool) {
        self.automatic_suspended = active;
    }
    /// Determines whether the `automatic_suspended` condition holds.
    pub fn automatic_suspended(&self) -> bool {
        self.automatic_suspended
    }
    /// Returns the displaced owner so callers can discard its pending packet.
    pub fn set_counter_hold(&mut self, counter: bool) -> Option<Owner> {
        let requested_hold = counter.then_some(Owner::Counter);
        let previous_hold = self.held_counter;
        self.held_counter = requested_hold;
        let displaced = self.locked.filter(|owner| {
            ModeRules::counter_hold_displaces(counter, previous_hold.is_some(), *owner)
        });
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
        ModeRules {
            ledge_priority: self.ledge_priority,
            automatic_suspended: self.automatic_suspended,
            counter_held: self.held_counter.is_some(),
            spacing_held: self.spacing_held,
        }
    }
    /// Safety assists preempt committed work except during counter-only hold.
    /// Other contenders wait for cancellation or completion of the current owner.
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

    /// Returns an optional `select` value.
    pub fn select(&mut self, valid_scope: bool, intents: &[Intent]) -> Option<Owner> {
        if !valid_scope {
            self.unlock();
            self.ledge_priority = false;
            self.automatic_suspended = false;
            self.held_counter = None;
            self.spacing_held = false;
            return None;
        }
        if self.locked.is_some_and(|owner| {
            !intents
                .iter()
                .any(|intent| intent.owner == owner && intent.present && intent.committed)
        }) {
            self.unlock();
        }
        let winning_intent = intents
            .iter()
            .filter(|intent| intent.present && self.allows(intent.owner))
            .max_by_key(|intent| self.rules().selection_priority(intent.owner));
        let committed_owner = winning_intent
            .filter(|intent| intent.committed)
            .map(|intent| intent.owner);
        if committed_owner != self.locked {
            self.locked_manual = committed_owner.map(|_| self.manual);
        }
        self.locked = committed_owner;
        winning_intent.map(|intent| intent.owner)
    }
}

#[cfg(test)]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/unit/controller_action_owner_takeover.rs"
));
