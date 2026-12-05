mod takeover_tests {
    use super::*;
    use crate::{gameplay::ControllerOutput, native_input::GAMEPLAY_BUTTONS};

    #[test]
    fn spacing_allows_grab_dodge_preemption_and_resumes_without_other_automatic_modes() {
        let mut ownership = ActionOwnership::new();
        let spacing = Intent { owner: Owner::Spacing, present: true, committed: true };
        let dodge = Intent { owner: Owner::GrabDodge, present: true, committed: true };
        ownership.set_l_mode_hold(Some(Owner::Spacing));
        ownership.set_automatic_suspended(true);
        assert_eq!(ownership.select(true, &[spacing]), Some(Owner::Spacing));
        assert!(ownership.allows(Owner::GrabDodge));
        assert_eq!(ownership.select(true, &[spacing, dodge]), Some(Owner::GrabDodge));
        assert_eq!(ownership.set_l_mode_hold(Some(Owner::Spacing)), None);
        assert_eq!(ownership.select(true, &[spacing, dodge]), Some(Owner::GrabDodge));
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
        let intent = |owner| Intent { owner, present: true, committed: true };
        assert_eq!(ownership.select(true, &[intent(Owner::Spacing), intent(Owner::GrabDodge),
            intent(Owner::Safety)]), Some(Owner::Safety));
        assert!(!ownership.allows(Owner::GrabDodge));
    }

    #[test]
    fn counter_hold_yields_to_grab_dodge_and_resumes_without_enabling_other_modes() {
        let mut ownership = ActionOwnership::new();
        let intent = |owner| Intent { owner, present: true, committed: true };
        ownership.set_counter_hold(true);
        ownership.set_automatic_suspended(true);
        assert_eq!(ownership.select(true, &[intent(Owner::Counter)]), Some(Owner::Counter));
        assert!(ownership.allows(Owner::GrabDodge));
        assert_eq!(ownership.select(true, &[intent(Owner::Counter), intent(Owner::GrabDodge)]),
            Some(Owner::GrabDodge));
        assert_eq!(ownership.set_counter_hold(true), None);
        ownership.set_l_mode_hold(None);
        assert_eq!(ownership.select(true, &[intent(Owner::Counter), intent(Owner::GrabDodge)]),
            Some(Owner::GrabDodge));
        for owner in [Owner::Spacing, Owner::Defense, Owner::OptionRead, Owner::Safety] {
            assert!(!ownership.allows(owner));
        }
        ownership.release(Owner::GrabDodge);
        assert_eq!(ownership.select(true, &[intent(Owner::Counter)]), Some(Owner::Counter));
        ownership.set_counter_hold(false);
        ownership.set_automatic_suspended(true);
        assert!(!ownership.allows(Owner::GrabDodge));
    }

    #[test]
    fn held_counter_preempts_all_assists_without_restoring_old_owner() {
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
            requested: crate::native_input::MAPPER_ZR,
            owned: crate::ledge_trap::SEQUENCE_BUTTONS,
            stick: Some([0.; 2]),
            ..ControllerOutput::NONE
        };
        assert_eq!(
            exclusive_output(Some(Owner::Counter), true, shield),
            shield
        );
        assert_eq!(
            ownership.select(true, &[intent(Owner::Safety), intent(Owner::Counter)]),
            Some(Owner::Counter)
        );
        ownership.release(Owner::Safety);
        ownership.set_counter_hold(true);
        assert_eq!(
            ownership.select(true, &[intent(Owner::Counter)]),
            Some(Owner::Counter)
        );
        assert_eq!(
            ownership.set_counter_hold(false),
            Some(Owner::Counter)
        );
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
