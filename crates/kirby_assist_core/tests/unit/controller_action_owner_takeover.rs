mod takeover_tests {
    use super::*;
    use crate::shared::native_input::GAMEPLAY_BUTTONS;
    use crate::shared::observations::gameplay::ControllerOutput;

    #[test]
    fn resolved_counter_watch_yields_to_ledge_through_release_then_resumes() {
        use crate::assistance::controller::mode_rules::{HeldModes, LifecycleModes};
        let mut ownership = ActionOwnership::new();
        let ledge = Intent::committed(Owner::Ledge, true);
        for _ in 0..3 {
            let modes = HeldModes::resolve_controller(true, true, true, false, true, true);
            assert!(!modes.counter_watch && !modes.spacing_active);
            ownership.set_counter_watch(modes.counter_watch);
            ownership.set_l_mode_hold(modes.l_owner);
            ownership.set_automatic_suspended(modes.automatic_suspended);
            assert!(!ownership.allows(Owner::Counter));
            assert!(ownership.allows(Owner::Safety));
            assert!(ownership.allows(Owner::GrabDodge));
            assert_eq!(ownership.select(true, &[ledge]), Some(Owner::Ledge));
            let lifecycle = LifecycleModes::default();
            let takeover = lifecycle.preemption(Some(Owner::GrabDodge));
            assert!(takeover.keep_dodge_defense);
            assert!(!takeover.keep_guard_history && !takeover.keep_reaction);
        }
        assert_eq!(ownership.select(true, &[]), None);
        let modes = HeldModes::resolve_controller(false, true, true, false, false, false);
        assert!(modes.counter_watch && !modes.spacing_active);
        ownership.set_l_mode_hold(modes.l_owner);
        ownership.set_counter_watch(modes.counter_watch);
        ownership.set_automatic_suspended(modes.automatic_suspended);
        assert!(ownership.allows(Owner::Counter));
        assert_eq!(ownership.select(true, &[Intent::passive(Owner::Counter, true)]), Some(Owner::Counter));
    }

    #[test]
    fn held_modes_resolve_all_combinations_without_synthetic_counter_ownership() {
        use crate::assistance::controller::mode_rules::HeldModes;
        for bits in 0..64 {
            let flag = |bit| bits & (1 << bit) != 0;
            let (committed, held, spacing, ledge, custom, reserved) =
                (flag(0), flag(1), flag(2), flag(3), flag(4), flag(5));
            let modes = HeldModes::resolve_controller(committed, held, spacing, ledge, custom, reserved);
            assert_eq!(modes.counter_watch, held && !committed);
            assert_eq!(modes.spacing_active, spacing && !(held || committed || custom));
            assert_eq!(modes.ledge_active, committed || ledge && !modes.spacing_active);
            assert_eq!(modes.automatic_suspended, committed || custom || reserved);
            assert_eq!(modes.l_owner == Some(Owner::Ledge), committed);
            assert_eq!(modes.l_owner == Some(Owner::Spacing), modes.spacing_active);
        }
    }

    #[test]
    fn ledge_reservation_blocks_fresh_reactions() {
        let mut ownership = ActionOwnership::new();
        let reaction = Intent { owner: Owner::AutoReact, present: true, committed: true };
        let ledge = Intent { owner: Owner::Ledge, present: false, committed: true };
        assert_eq!(ownership.select(true, &[reaction, ledge]), Some(Owner::AutoReact));
        ownership.release(Owner::AutoReact);
        ownership.set_ledge_priority(true);
        ownership.set_counter_watch(true);
        let ledge = Intent { present: true, ..ledge };
        assert_eq!(ownership.select(true, &[reaction, ledge]), Some(Owner::Ledge));
        assert!(!ownership.allows(Owner::Counter));
        assert!(!ownership.allows(Owner::OutOfShield));
        assert!(ownership.allows(Owner::Safety));
    }

    #[test]
    fn idle_counter_watch_coexists_but_does_not_steal_committed_delivery() {
        let mut ownership = ActionOwnership::new();
        ownership.set_counter_watch(true);
        assert!(ownership.allows(Owner::Counter));
        assert!(ownership.allows(Owner::OutOfShield));
        let grab = Intent { owner: Owner::OutOfShield, present: true, committed: true };
        assert_eq!(ownership.select(true, &[grab]), Some(Owner::OutOfShield));
        ownership.acknowledge_action(Owner::OutOfShield);
        assert!(!ownership.allows(Owner::Counter));
        ownership.release(Owner::OutOfShield);
        let counter = Intent::passive(Owner::Counter, true);
        assert_eq!(ownership.select(true, &[counter, grab]), Some(Owner::Counter));
        assert_eq!(ownership.current_owner(), None);
        assert!(ownership.allows(Owner::OutOfShield));
        assert!(ownership.allows(Owner::Safety));
    }

    #[test]
    fn rule_snapshot_distinguishes_admission_from_commitment_and_safety() {
        let mut ownership = ActionOwnership::new();
        let intent = Intent {
            owner: Owner::OptionRead,
            present: true,
            committed: true,
        };
        assert_eq!(ownership.select(true, &[intent]), Some(Owner::OptionRead));
        ownership.acknowledge_action(Owner::OptionRead);
        ownership.set_automatic_suspended(true);
        ownership.set_ledge_priority(true);
        let rules = ownership.rules();
        assert!(!rules.admits(Owner::OptionRead));
        assert!(ownership.allows(Owner::OptionRead));
        assert!(rules.allows(Owner::Safety, Some(Owner::AutoReact)));
        assert!(!ownership.allows(Owner::Safety));
        assert!(ownership.allows_after_release(Owner::OptionRead, Owner::OptionRead));
    }

    #[test]
    fn ledge_and_counter_holds_preserve_grab_dodge() {
        let mut ownership = ActionOwnership::new();
        ownership.set_l_mode_hold(Some(Owner::Spacing));
        ownership.set_automatic_suspended(true);
        ownership.set_ledge_priority(true);
        assert!(ownership.allows(Owner::GrabDodge));
        assert!(!ownership.allows(Owner::Spacing));
        assert!(ownership.allows(Owner::Safety));
        ownership.set_counter_watch(true);
        assert!(!ownership.allows(Owner::Counter));
        assert!(ownership.allows(Owner::GrabDodge));
        ownership.set_l_mode_hold(Some(Owner::Ledge));
        assert!(ownership.allows(Owner::Ledge));
        assert!(!ownership.allows(Owner::OptionRead));
    }

    #[test]
    fn universal_actions_do_not_require_specialist_adapters() {
        use crate::assistance::controller::mode_rules::feature;
        for profile in crate::fighters::fighter_profiles::FighterProfiles::default().all_profiles() {
            let kind = profile.fighter_kind;
            for owner in [Owner::GrabDodge, Owner::Defense, Owner::AutoReact, Owner::Spacing, Owner::OutOfShield] {
                assert!(feature(owner).supports_fighter(kind), "{}: {owner:?}", profile.name);
            }
            assert_eq!(feature(Owner::Counter).supports_fighter(kind), profile.fighter_data().unwrap().counter_startup.is_some());
            assert_eq!((Owner::Counter as u8, Owner::Spacing as u8), (13, 14));
        }
    }

    #[test]
    fn spacing_response_classification_preserves_preemption_and_held_mode_reservation() {
        let rules = ModeRules {
            shielding: true,
            spacing_held: true,
            ..Default::default()
        };
        for owner in [
            Owner::GrabDodge,
            Owner::OutOfShield,
            Owner::Defense,
            Owner::AutoReact,
            Owner::OptionRead,
            Owner::Fair,
            Owner::Trip,
        ] {
            assert!(rules.allows(owner, Some(Owner::Spacing)));
            assert!(!ModeRules::l_hold_displaces(Some(Owner::Spacing), owner));
            assert!(!rules.allows(owner, Some(Owner::Safety)));
        }
        for owner in [
            Owner::Turbo,
            Owner::Posture,
        ] {
            assert!(!rules.allows(owner, Some(Owner::Spacing)));
            assert!(ModeRules::l_hold_displaces(Some(Owner::Spacing), owner));
        }
        let ledge = ModeRules {
            ledge_priority: true,
            ..rules
        };
        assert!(!ledge.allows(Owner::OptionRead, Some(Owner::Spacing)));
        assert!(ledge.allows(Owner::Defense, Some(Owner::Spacing)));
    }

    #[test]
    fn spacing_allows_grab_dodge_preemption_and_resumes_without_other_automatic_modes() {
        let mut ownership = ActionOwnership::new();
        let spacing = Intent {
            owner: Owner::Spacing,
            present: true,
            committed: true,
        };
        let dodge = Intent {
            owner: Owner::GrabDodge,
            present: true,
            committed: true,
        };
        ownership.set_l_mode_hold(Some(Owner::Spacing));
        ownership.set_automatic_suspended(true);
        assert_eq!(ownership.select(true, &[spacing]), Some(Owner::Spacing));
        assert!(ownership.allows(Owner::GrabDodge));
        assert_eq!(
            ownership.select(true, &[spacing, dodge]),
            Some(Owner::GrabDodge)
        );
        assert_eq!(ownership.set_l_mode_hold(Some(Owner::Spacing)), None);
        assert_eq!(
            ownership.select(true, &[spacing, dodge]),
            Some(Owner::GrabDodge)
        );
        assert!(!ownership.allows(Owner::OptionRead));
        assert!(!ownership.allows(Owner::OutOfShield));
        ownership.release(Owner::GrabDodge);
        assert_eq!(ownership.select(true, &[spacing]), Some(Owner::Spacing));
        ownership.set_counter_watch(true);
        assert!(ownership.allows(Owner::GrabDodge));
        ownership.set_counter_watch(false);
        ownership.set_l_mode_hold(Some(Owner::Ledge));
        assert!(ownership.allows(Owner::GrabDodge));
    }

    #[test]
    fn spacing_grab_dodge_never_preempts_native_safety() {
        let mut ownership = ActionOwnership::new();
        ownership.set_l_mode_hold(Some(Owner::Spacing));
        ownership.set_automatic_suspended(true);
        let intent = |owner| Intent {
            owner,
            present: true,
            committed: true,
        };
        assert_eq!(
            ownership.select(
                true,
                &[
                    intent(Owner::Spacing),
                    intent(Owner::GrabDodge),
                    intent(Owner::Safety)
                ]
            ),
            Some(Owner::Safety)
        );
        assert!(!ownership.allows(Owner::GrabDodge));
    }

    #[test]
    fn detected_ledge_wait_and_queued_reaction_own_neutral_controller() {
        for owner in [Owner::Ledge, Owner::AutoReact] {
            let mut ownership = ActionOwnership::new();
            let intent = Intent::committed(owner, true);
            assert_eq!(ownership.select(true, &[intent]), Some(owner));
            assert_eq!(ownership.current_owner(), Some(owner));
            let output =
                winning_output(ownership.current_owner(), false, ControllerOutput::default());
            assert_eq!(output.owned & GAMEPLAY_BUTTONS, GAMEPLAY_BUTTONS);
            assert_eq!(output.stick, Some([0.; 2]));
            assert_eq!(ownership.select(true, &[intent]), Some(owner));
            assert_eq!(ownership.select(true, &[]), None);
            assert_eq!(ownership.current_owner(), None);
        }
    }
}
