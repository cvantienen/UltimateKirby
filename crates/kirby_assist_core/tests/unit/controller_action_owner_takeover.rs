mod takeover_tests {
    use super::*;
    use crate::shared::native_input::GAMEPLAY_BUTTONS;
    use crate::shared::observations::gameplay::ControllerOutput;

    #[test]
    fn resolved_counter_watch_yields_to_ledge_through_release_then_resumes() {
        use crate::shared::controller::mode_rules::{HeldModes, LifecycleModes};
        let mut ownership = ActionOwnership::new();
        let ledge = Intent::sequence_receipt(Owner::Ledge, 0, true);
        for _ in 0..3 {
            let modes = HeldModes::resolve_controller(true, true, true, true, false, true, true);
            assert!(!modes.counter_watch && !modes.spacing_active);
            ownership.set_counter_watch(modes.counter_watch);
            ownership.set_l_mode_hold(modes.l_owner);
            ownership.set_automatic_suspended(modes.automatic_suspended);
            assert!(!ownership.allows(Owner::Counter));
            assert!(ownership.allows(Owner::Safety));
            assert!(ownership.allows(Owner::GrabDodge));
            assert_eq!(ownership.select(true, &[ledge]), Some(Owner::Ledge));
            let lifecycle = LifecycleModes { counter_held: modes.counter_watch, ..Default::default() };
            assert!(!lifecycle.preemption(Some(Owner::GrabDodge)).keep_counter);
            assert!(lifecycle.retain_suspended_counter(true));
        }
        assert_eq!(ownership.select(true, &[]), None);
        let modes = HeldModes::resolve_controller(false, true, false, true, false, false, false);
        assert!(modes.counter_watch && modes.spacing_active);
        ownership.set_l_mode_hold(modes.l_owner);
        ownership.set_counter_watch(modes.counter_watch);
        ownership.set_automatic_suspended(modes.automatic_suspended);
        assert!(ownership.allows(Owner::Counter));
        assert_eq!(ownership.select(true, &[Intent::sequence_receipt(Owner::Counter, 0, true)]), Some(Owner::Counter));
    }

    #[test]
    fn resolved_idle_counter_does_not_reserve_spacing_but_acquisition_does() {
        use crate::shared::controller::mode_rules::HeldModes;
        let idle = HeldModes::resolve_controller(false, true, false, true, true, false, false);
        assert!(idle.counter_watch && idle.spacing_active && !idle.ledge_active);
        assert!(!idle.automatic_suspended);
        let acquired = HeldModes::resolve_controller(false, true, true, true, true, false, false);
        assert!(acquired.counter_watch && acquired.automatic_suspended);
        assert!(!acquired.spacing_active && !acquired.ledge_active);
        let released = HeldModes::resolve_controller(false, false, true, true, false, false, false);
        assert!(!released.counter_watch && released.spacing_active && !released.automatic_suspended);
        let custom = HeldModes::resolve_controller(false, true, false, true, true, true, true);
        assert!(custom.counter_watch && custom.ledge_active && custom.automatic_suspended);
        assert!(!custom.spacing_active);
    }

    #[test]
    fn controller_resolution_preserves_existing_hold_precedence_for_all_inputs() {
        use crate::shared::controller::mode_rules::HeldModes;
        for bits in 0..128 {
            let flag = |bit| bits & (1 << bit) != 0;
            let (committed, held, acquired, spacing, ledge, custom, reserved) =
                (flag(0), flag(1), flag(2), flag(3), flag(4), flag(5), flag(6));
            let resolved = HeldModes::resolve_controller(committed, held, acquired, spacing, ledge, custom, reserved);
            let watch = held && !committed;
            let existing = HeldModes::resolve_committed_ledge(committed,
                (watch && acquired).then_some(Owner::Counter), spacing, ledge, custom, reserved);
            assert_eq!(resolved.counter_watch, watch);
            assert_eq!(resolved.ledge_active, existing.ledge_active);
            assert_eq!(resolved.l_owner, existing.l_owner);
            assert_eq!(resolved.spacing_active, existing.spacing_active);
            assert_eq!(resolved.automatic_suspended, existing.automatic_suspended);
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
        ownership.acknowledge_action(Owner::OptionRead);
        ownership.set_automatic_suspended(true);
        ownership.set_ledge_priority(true);
        let rules = ownership.rules();
        assert!(!rules.admits(Owner::OptionRead));
        assert!(ownership.allows(Owner::OptionRead));
        assert!(rules.allows(Owner::Safety, Some(Owner::AutoReact)));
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
    fn ledge_and_counter_holds_preserve_grab_dodge() {
        let mut ownership = ActionOwnership::new();
        ownership.set_l_mode_hold(Some(Owner::Spacing));
        ownership.set_automatic_suspended(true);
        ownership.set_ledge_priority(true);
        assert!(ownership.allows(Owner::GrabDodge));
        assert!(!ownership.allows(Owner::Spacing));
        assert!(ownership.allows(Owner::Safety));
        ownership.set_counter_hold(true);
        assert!(ownership.allows(Owner::GrabDodge));
        assert!(ownership.allows(Owner::Counter));
        assert!(ownership.allows(Owner::Safety));
        ownership.set_counter_hold(false);
        assert!(ownership.allows(Owner::GrabDodge));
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
            Owner::AutoReact,
            Owner::OptionRead,
            Owner::Fair,
            Owner::Trip,
            Owner::Reflect,
        ] {
            let defense = matches!(owner, Owner::GrabDodge | Owner::Defense | Owner::Reflect);
            assert_eq!(rules.allows(owner, Some(Owner::Spacing)), defense);
            assert_eq!(ModeRules::l_hold_displaces(Some(Owner::Spacing), owner), !matches!(owner, Owner::GrabDodge | Owner::Defense));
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
        ownership.set_counter_hold(true);
        assert!(ownership.allows(Owner::GrabDodge));
        ownership.set_counter_hold(false);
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
        assert!(ownership.allows(Owner::GrabDodge));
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
        for owner in [Owner::Ledge, Owner::AutoReact] {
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
