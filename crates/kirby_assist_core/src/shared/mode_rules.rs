//! Admission, commitment and safety rules for controller action owners.
use super::action_owner::Owner;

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
    pub capability: Option<super::fighter_capabilities::Capability>,
}

impl FeatureRule {
    pub fn supports_fighter(self, kind: i32) -> bool {
        self.capability.map_or(true, |capability| {
            super::fighter_capabilities::supports(kind, capability)
        })
    }
}

pub const fn feature(owner: Owner) -> FeatureRule {
    use Activation::*;
    use Owner::*;
    let (priority, activation, exclusive_output, ledge_compatible) = match owner {
        Safety => (103, PassiveOrExplicit, true, true),
        Counter => (101, HeldCounter, true, false),
        Spacing => (100, PassiveOrExplicit, false, false),
        GrabDodge => (99, Automatic, true, false),
        OptionRead => (98, Automatic, true, false),
        RollRead => (97, Automatic, true, false),
        Ledge => (95, PassiveOrExplicit, true, true),
        OutOfShield => (92, Automatic, true, false),
        Trip => (90, Automatic, true, false),
        Fair => (80, Automatic, true, false),
        Trump => (70, PassiveOrExplicit, true, false),
        Reflect => (35, Automatic, true, false),
        Defense => (30, PassiveOrExplicit, false, true),
        Turbo => (10, PassiveOrExplicit, false, true),
        Posture => (5, PassiveOrExplicit, false, true),
    };
    use super::fighter_capabilities::Capability;
    let capability = match owner {
        Counter => Some(Capability::MeleeCounter),
        Reflect => Some(Capability::ProjectileReflector),
        Fair => Some(Capability::FairFollowup),
        Trip => Some(Capability::TripFollowup),
        _ => None,
    };
    FeatureRule {
        priority,
        activation,
        exclusive_output,
        ledge_compatible,
        capability,
    }
}

/// Independent observations are retained: Counter hold overrides both ledge and
/// automatic suspension, while spacing's GrabDodge exception still obeys ledge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModeRules {
    pub ledge_priority: bool,
    pub automatic_suspended: bool,
    pub counter_held: bool,
    pub spacing_held: bool,
}

impl ModeRules {
    pub fn automatic(owner: Owner) -> bool {
        matches!(
            feature(owner).activation,
            Activation::Automatic | Activation::HeldCounter
        )
    }

    pub fn admits(self, owner: Owner) -> bool {
        if self.counter_held {
            return matches!(owner, Owner::Counter | Owner::GrabDodge);
        }
        if feature(owner).activation == Activation::HeldCounter {
            return false;
        }
        (!self.automatic_suspended
            || !Self::automatic(owner)
            || self.spacing_held && matches!(owner, Owner::GrabDodge | Owner::OutOfShield))
            && (!self.ledge_priority || feature(owner).ledge_compatible)
    }

    pub fn safety_interrupts(self) -> bool {
        !self.counter_held
    }

    /// Admission governs new work; committed work survives changing automatic
    /// gates. Counter hold and the spacing dodge handoff are explicit exceptions.
    pub fn allows(self, owner: Owner, committed: Option<Owner>) -> bool {
        if self.counter_held {
            return self.admits(owner)
                && (committed.is_none()
                    || committed == Some(owner)
                    || owner == Owner::GrabDodge && committed == Some(Owner::Counter));
        }
        owner == Owner::Safety && self.safety_interrupts()
            || self.spacing_held
                && matches!(owner, Owner::GrabDodge | Owner::OutOfShield | Owner::Defense)
                && self.admits(owner)
                && matches!(committed, None | Some(Owner::Spacing))
            || committed == Some(owner)
            || self.admits(owner) && committed.is_none()
    }

    pub fn selection_priority(self, owner: Owner) -> u8 {
        if (self.spacing_held || self.counter_held) && owner == Owner::GrabDodge {
            102
        } else if self.spacing_held && matches!(owner, Owner::OutOfShield | Owner::Defense) {
            101
        } else {
            feature(owner).priority
        }
    }

    pub fn l_hold_displaces(mode: Option<Owner>, committed: Owner) -> bool {
        mode.is_some()
            && Some(committed) != mode
            && committed != Owner::Safety
            && !(mode == Some(Owner::Spacing)
                && matches!(committed, Owner::GrabDodge | Owner::OutOfShield | Owner::Defense))
    }

    pub fn counter_hold_displaces(held: bool, previous: bool, committed: Owner) -> bool {
        held && !matches!(committed, Owner::Counter | Owner::GrabDodge)
            || previous && committed == Owner::Counter && !held
    }
}
