mod takeover_tests {
    use super::*;
    use crate::shared::native_input::GAMEPLAY_BUTTONS;
    use crate::shared::observations::gameplay::ControllerOutput;

    #[test]
    fn idle_ledge_watch_has_no_reservation_but_acquired_tape_blocks_new_actions() {
        let mut ownership = ActionOwnership::new();
        let reaction = Intent { owner: Owner::RollRead, present: true, committed: true };
        let ledge = Intent { owner: Owner::Ledge, present: false, committed: true };
        assert_eq!(ownership.select(true, &[reaction, ledge]), Some(Owner::RollRead));
        ownership.release(Owner::RollRead);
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
        assert!(!ownership.allows(Owner::Counter));
        ownership.release(Owner::OutOfShield);
        let counter = Intent { owner: Owner::Counter, present: true, committed: true };
        assert_eq!(ownership.select(true, &[counter, grab]), Some(Owner::Counter));
        ownership.set_counter_hold(true);
        assert!(!ownership.allows(Owner::OutOfShield));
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
        ownership.set_automatic_suspended(true);
        ownership.set_ledge_priority(true);
        let rules = ownership.rules();
        assert!(!rules.admits(Owner::OptionRead));
        assert!(ownership.allows(Owner::OptionRead));
        assert!(rules.allows(Owner::Safety, Some(Owner::RollRead)));
        assert!(ownership.allows(Owner::Safety));
        assert!(!ownership.allows_after_release(Owner::OptionRead, Owner::OptionRead));
        ownership.set_counter_hold(true);
        let rules = ownership.rules();
        assert!(rules.allows(Owner::Safety, Some(Owner::Counter)));
        assert!(rules.admits(Owner::Safety));
        assert!(rules.admits(Owner::Counter));
        assert!(rules.admits(Owner::GrabDodge));
    }

    #[test]
    fn ledge_reservation_blocks_spacing_exception_but_counter_hold_overrides_it() {
        let mut ownership = ActionOwnership::new();
        ownership.set_l_mode_hold(Some(Owner::Spacing));
        ownership.set_automatic_suspended(true);
        ownership.set_ledge_priority(true);
        assert!(!ownership.allows(Owner::GrabDodge));
        assert!(!ownership.allows(Owner::Spacing));
        assert!(ownership.allows(Owner::Safety));
        ownership.set_counter_hold(true);
        assert!(ownership.allows(Owner::GrabDodge));
        assert!(ownership.allows(Owner::Counter));
        assert!(ownership.allows(Owner::Safety));
        ownership.set_counter_hold(false);
        assert!(!ownership.allows(Owner::GrabDodge));
        ownership.set_l_mode_hold(Some(Owner::Ledge));
        assert!(ownership.allows(Owner::Ledge));
        assert!(!ownership.allows(Owner::OptionRead));
    }

    #[test]
    fn feature_rules_only_admit_verified_specialized_fighter_adapters() {
        use crate::fighters::fighter_kinds::KIRBY;
        use crate::fighters::fighter_kinds::LUCINA;
        use crate::fighters::fighter_kinds::MARTH;
        use crate::fighters::fighter_kinds::MR_GAME_AND_WATCH;
        use crate::shared::controller::mode_rules::feature;
        for (owner, supported) in [
            (Owner::Counter, LUCINA),
            (Owner::Reflect, MR_GAME_AND_WATCH),
            (Owner::Fair, KIRBY),
            (Owner::Trip, KIRBY),
        ] {
            assert!(feature(owner).supports_fighter(supported));
            assert!(!feature(owner).supports_fighter(MARTH));
            assert!(!feature(owner).supports_fighter(-1));
        }
        assert!(feature(Owner::GrabDodge).supports_fighter(MARTH));
    }

    #[test]
    fn spacing_response_classification_preserves_preemption_and_held_mode_reservation() {
        let rules = ModeRules {
            spacing_held: true,
            ..Default::default()
        };
        for owner in [
            Owner::GrabDodge,
            Owner::OutOfShield,
            Owner::Defense,
            Owner::RollRead,
            Owner::OptionRead,
        ] {
            assert!(rules.allows(owner, Some(Owner::Spacing)));
            assert!(!ModeRules::l_hold_displaces(Some(Owner::Spacing), owner));
            assert!(!rules.allows(owner, Some(Owner::Safety)));
        }
        for owner in [
            Owner::Fair,
            Owner::Trip,
            Owner::Reflect,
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
        ownership.set_counter_hold(true);
        assert!(ownership.allows(Owner::GrabDodge));
        ownership.set_counter_hold(false);
        ownership.set_l_mode_hold(Some(Owner::Ledge));
        assert!(!ownership.allows(Owner::GrabDodge));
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
    fn counter_hold_yields_to_grab_dodge_and_resumes_without_enabling_other_modes() {
        let mut ownership = ActionOwnership::new();
        let intent = |owner| Intent {
            owner,
            present: true,
            committed: true,
        };
        ownership.set_counter_hold(true);
        ownership.set_automatic_suspended(true);
        assert_eq!(
            ownership.select(true, &[intent(Owner::Counter)]),
            Some(Owner::Counter)
        );
        assert!(ownership.allows(Owner::GrabDodge));
        assert_eq!(
            ownership.select(true, &[intent(Owner::Counter), intent(Owner::GrabDodge)]),
            Some(Owner::GrabDodge)
        );
        assert_eq!(ownership.set_counter_hold(true), None);
        ownership.set_l_mode_hold(None);
        assert_eq!(
            ownership.select(true, &[intent(Owner::Counter), intent(Owner::GrabDodge)]),
            Some(Owner::GrabDodge)
        );
        for owner in [Owner::Spacing, Owner::Defense, Owner::OptionRead] {
            assert!(!ownership.allows(owner));
        }
        assert!(ownership.allows(Owner::Safety));
        ownership.release(Owner::GrabDodge);
        assert_eq!(
            ownership.select(true, &[intent(Owner::Counter)]),
            Some(Owner::Counter)
        );
        ownership.set_counter_hold(false);
        ownership.set_automatic_suspended(true);
        assert!(!ownership.allows(Owner::GrabDodge));
    }

    #[test]
    fn held_counter_preempts_ordinary_assists_but_yields_to_native_safety() {
        let mut ownership = ActionOwnership::new();
        let intent = |owner| Intent {
            owner,
            present: true,
            committed: true,
        };
        assert_eq!(
            ownership.select(true, &[intent(Owner::Ledge)]),
            Some(Owner::Ledge)
        );
        assert_eq!(ownership.set_counter_hold(true), Some(Owner::Ledge));
        assert!(ownership.allows(Owner::Counter));
        assert!(!ownership.allows(Owner::Spacing));
        assert_eq!(
            ownership.select(true, &[intent(Owner::Counter)]),
            Some(Owner::Counter)
        );
        let neutral = exclusive_output(Some(Owner::Counter), true, ControllerOutput::NONE);
        assert_eq!(neutral.owned & GAMEPLAY_BUTTONS, GAMEPLAY_BUTTONS);
        assert_eq!(neutral.stick, Some([0.; 2]));
        let shield = ControllerOutput {
            requested: crate::shared::native_input::MAPPER_ZR,
            owned: crate::policies::ledge_trap::SEQUENCE_BUTTONS,
            stick: Some([0.; 2]),
            ..ControllerOutput::NONE
        };
        assert_eq!(exclusive_output(Some(Owner::Counter), true, shield), shield);
        assert_eq!(
            ownership.select(true, &[intent(Owner::Safety), intent(Owner::Counter)]),
            Some(Owner::Safety)
        );
        ownership.release(Owner::Safety);
        ownership.set_counter_hold(true);
        assert_eq!(
            ownership.select(true, &[intent(Owner::Counter)]),
            Some(Owner::Counter)
        );
        assert_eq!(ownership.set_counter_hold(false), Some(Owner::Counter));
        assert_eq!(ownership.select(true, &[]), None);
        assert_eq!(
            ownership.select(true, &[intent(Owner::Spacing)]),
            Some(Owner::Spacing)
        );
    }

    #[test]
    fn detected_ledge_wait_and_queued_reaction_own_neutral_controller() {
        for owner in [Owner::Ledge, Owner::RollRead] {
            let mut ownership = ActionOwnership::new();
            let intent = Intent::sequence_receipt(owner, 0, true);
            assert_eq!(ownership.select(true, &[intent]), Some(owner));
            assert_eq!(ownership.current_owner(), Some(owner));
            let output =
                exclusive_output(ownership.current_owner(), true, ControllerOutput::default());
            assert_eq!(output.owned & GAMEPLAY_BUTTONS, GAMEPLAY_BUTTONS);
            assert_eq!(output.stick, Some([0.; 2]));
            assert_eq!(ownership.select(true, &[intent]), Some(owner));
            assert_eq!(ownership.select(true, &[]), None);
            assert_eq!(ownership.current_owner(), None);
        }
    }
}
