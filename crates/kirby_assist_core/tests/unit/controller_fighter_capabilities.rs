use super::*;
use crate::fighters::fighter_kinds::KIRBY;
use crate::fighters::fighter_kinds::LUCINA;
use crate::fighters::fighter_kinds::MARIO;
use crate::fighters::fighter_kinds::MARTH;
use crate::fighters::fighter_kinds::MR_GAME_AND_WATCH;

#[test]
fn adapters_do_not_imply_other_fighter_support() {
    for (capability, supported) in [
        (Capability::MeleeCounter, LUCINA),
        (Capability::ProjectileReflector, MR_GAME_AND_WATCH),
        (Capability::FairFollowup, KIRBY),
        (Capability::TripFollowup, KIRBY),
    ] {
        assert!(supports(supported, capability));
        for excluded in [MARIO, MARTH, -1, LUCINA, MR_GAME_AND_WATCH, KIRBY] {
            if excluded != supported {
                assert!(!supports(excluded, capability));
            }
        }
    }
}

#[test]
fn existing_support_apis_share_the_registry() {
    for kind in [MARIO, MARTH, LUCINA, MR_GAME_AND_WATCH, KIRBY, -1] {
        assert_eq!(
            crate::fighters::auto_counter::supports(kind),
            supports(kind, Capability::MeleeCounter)
        );
        assert_eq!(
            crate::fighters::game_and_watch::supports(kind),
            supports(kind, Capability::ProjectileReflector)
        );
        assert_eq!(
            crate::fighters::kirby::supports_fair_followup(kind),
            supports(kind, Capability::FairFollowup)
        );
        assert_eq!(
            crate::fighters::kirby::supports_trip_followup(kind),
            supports(kind, Capability::TripFollowup)
        );
    }
}
