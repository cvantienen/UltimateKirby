use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
use kirby_assist_core::shared::controller::action_owner::Intent;
use kirby_assist_core::shared::controller::action_owner::Owner;
use kirby_assist_core::fighters::kirby::TripContext;
use kirby_assist_core::fighters::kirby::TripFollowup;
use kirby_assist_core::fighters::kirby::TripTarget;
use kirby_assist_core::manual_controls::ManualOverlay;
use kirby_assist_core::manual_controls::TurboOutput;
use kirby_assist_core::shared::native_input::ButtonTrace;
use kirby_assist_core::shared::native_input::MAPPER_A;
fn intent(owner: Owner, committed: bool) -> Intent {
    Intent {
        owner,
        present: true,
        committed,
    }
}

#[test]
fn competing_watches_follow_only_the_committed_actor() {
    let mut ownership = ActionOwnership::new();
    let targets = |o: &ActionOwnership| o.reaction_target(Some(1), Some(2), Some(3));
    assert_eq!(targets(&ownership), Some(1));
    for (owner, expected) in [
        (Owner::OutOfShield, 2),
        (Owner::GrabDodge, 3),
        (Owner::OptionRead, 3),
        (Owner::RollRead, 1),
    ] {
        assert_eq!(ownership.select(true, &[intent(owner, true)]), Some(owner));
        assert_eq!(targets(&ownership), Some(expected));
        assert_eq!(ownership.reaction_target(
            (expected != 1).then_some(1),
            (expected != 2).then_some(2),
            (expected != 3).then_some(3),
        ), None);
        ownership.release(owner);
    }
}

#[test]
fn movement_overlap_replays_turbo_ledge_spacing_and_out_of_shield() {
    use kirby_assist_core::shared::controller::action_owner::MovementProposals;
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;

    let mut ownership = ActionOwnership::new();
    let turbo = intent(Owner::Turbo, false);
    let idle_watch = MovementProposals {
        eligible: true,
        ledge_active: true,
        ledge_observing: Some(true),
        ledge: ControllerOutput {
            stick: Some([0.2, 0.0]),
            ..Default::default()
        },
        turbo_active: true,
        ..Default::default()
    };
    let [ledge, spacing] = ownership.movement_intents(idle_watch);
    assert_eq!(
        ownership.select(true, &[ledge, spacing, turbo]),
        Some(Owner::Turbo),
    );

    ownership.set_ledge_priority(true);
    let pending = MovementProposals {
        ledge_pending: true,
        ..idle_watch
    };
    let [ledge, spacing] = ownership.movement_intents(pending);
    assert_eq!(
        ownership.select(true, &[ledge, spacing, turbo]),
        Some(Owner::Ledge),
    );

    let spacing_held = MovementProposals {
        spacing_held: true,
        spacing_requested: true,
        ..pending
    };
    let [ledge, spacing] = ownership.movement_intents(spacing_held);
    assert!(ledge.present && spacing.present);
    assert_eq!(
        ownership.select(true, &[ledge, spacing, turbo]),
        Some(Owner::Ledge),
    );

    let completed = MovementProposals {
        ledge_active: false,
        ledge_pending: false,
        ..spacing_held
    };
    let [ledge, spacing] = ownership.movement_intents(completed);
    assert_eq!(
        ownership.select(true, &[ledge, spacing, turbo]),
        Some(Owner::Spacing),
    );

    let [ledge, spacing] = ownership.movement_intents(MovementProposals {
        out_of_shield_owns_buttons: true,
        ..completed
    });
    assert!(!spacing.present);
    let oos = intent(Owner::OutOfShield, true);
    assert_eq!(
        ownership.select(true, &[ledge, spacing, turbo, oos]),
        Some(Owner::OutOfShield),
    );
}

#[test]
fn safety_overlap_replays_button_ownership_from_the_selected_phase() {
    use kirby_assist_core::shared::controller::action_owner::safety_output_with_deadline;
    use kirby_assist_core::shared::native_input::{
        MAPPER_RIGHT_STICK_DIRECTIONS, MAPPER_STICK_CLICKS, MAPPER_ZR, SEQUENCE_GUARD_INPUTS,
    };
    use kirby_assist_core::shared::survival::tech_input::TechOutput;

    let press = TechOutput {
        press: true,
        owns_guard: true,
    };
    let release = TechOutput { press: false, ..press };
    let mash = [0.0, 1.0];
    let di = [1.0, 0.0];
    let (output, receipt) = safety_output_with_deadline(press, Some(mash), Some(di), None, true);
    assert_eq!(output.stick, Some(mash));
    assert_eq!(
        output.owned,
        MAPPER_RIGHT_STICK_DIRECTIONS | MAPPER_STICK_CLICKS,
    );
    assert_eq!(output.requested, 0);
    assert_eq!(receipt, None);

    let (output, receipt) = safety_output_with_deadline(press, None, Some(di), None, false);
    assert_eq!(output.stick, Some(di));
    assert_eq!((output.owned, output.requested, receipt), (0, 0, None));

    let (output, receipt) = safety_output_with_deadline(press, None, Some(di), None, true);
    assert_eq!(output.stick, Some([0.0; 2]));
    assert_eq!(
        (output.owned, output.requested, receipt),
        (SEQUENCE_GUARD_INPUTS, MAPPER_ZR, Some(press)),
    );

    let (output, receipt) = safety_output_with_deadline(release, None, None, None, false);
    assert_eq!(
        (output.owned, output.requested, receipt),
        (SEQUENCE_GUARD_INPUTS, 0, Some(release)),
    );

    let standalone_press = TechOutput { owns_guard: false, ..press };
    let (output, receipt) = safety_output_with_deadline(standalone_press, None, None, None, false);
    assert_eq!(
        (output.owned, output.requested, receipt),
        (MAPPER_ZR, MAPPER_ZR, Some(standalone_press)),
    );
}

#[test]
fn responses_survive_held_modes_and_ordinary_suspension() {
    for response in [Owner::GrabDodge, Owner::OutOfShield, Owner::OptionRead, Owner::RollRead] {
        for mode in [None, Some(Owner::Spacing), Some(Owner::Ledge)] {
            let mut control = ActionOwnership::new();
            control.set_l_mode_hold(mode);
            control.set_automatic_suspended(true);
            assert_eq!(control.select(true, &[intent(response, true)]), Some(response));
            assert_eq!(control.set_counter_hold(true), None);
            assert_eq!(control.set_l_mode_hold(mode), None);
            assert_eq!(control.current_owner(), Some(response));
            assert!(!control.allows(Owner::Counter));
            assert!(!control.allows(Owner::Ledge));
        }
    }
}

#[test]
fn l_modes_preempt_scripts_switch_cleanly_and_preserve_safety() {
    for mode in [Owner::Ledge, Owner::Spacing] {
        for previous in [Owner::RollRead, Owner::OutOfShield, Owner::GrabDodge,
            Owner::OptionRead, Owner::Reflect, Owner::Trip, Owner::Fair,
            Owner::Trump, Owner::Ledge, Owner::Spacing] {
            let mut control = ActionOwnership::new();
            control.select(true, &[intent(previous, true)]);
            let retained = matches!(previous, Owner::GrabDodge | Owner::OutOfShield | Owner::RollRead | Owner::OptionRead)
                || mode == Owner::Spacing
                && matches!(previous, Owner::Reflect | Owner::Trip | Owner::Fair);
            assert_eq!(control.set_l_mode_hold(Some(mode)),
                (previous != mode && !retained).then_some(previous));
            control.set_automatic_suspended(true);
            if retained {
                assert_eq!(control.current_owner(), Some(previous));
                assert!(!control.allows(mode));
                assert_eq!(control.select(true, &[intent(mode, true), intent(previous, true)]),
                    Some(previous));
                control.release(previous);
            }
            assert!(control.allows(mode), "{previous:?} blocked {mode:?}");
            assert_eq!(control.select(true, &[intent(mode, true)]), Some(mode));
        }
        let mut control = ActionOwnership::new();
        control.select(true, &[intent(Owner::Safety, true)]);
        assert_eq!(control.set_l_mode_hold(Some(mode)), None);
        assert_eq!(control.current_owner(), Some(Owner::Safety));
        control.release(Owner::Safety);
        assert!(control.allows(mode));
    }
    let mut control = ActionOwnership::new();
    control.set_l_mode_hold(Some(Owner::Ledge));
    control.select(true, &[intent(Owner::Ledge, true)]);
    control.set_l_mode_hold(Some(Owner::Spacing));
    assert!(!control.ledge_priority());
    assert!(control.allows(Owner::Spacing));
    control.select(true, &[intent(Owner::Spacing, true)]);
    control.release(Owner::Spacing);
    control.set_l_mode_hold(None);
    control.set_automatic_suspended(false);
    assert!(control.allows(Owner::RollRead), "automatic reactions resume after L release");
}

#[test]
fn held_spacing_reserves_modes_even_without_an_attack_packet() {
    let mut control = ActionOwnership::new();
    control.select(true, &[intent(Owner::Counter, true)]);
    control.release(Owner::Counter);
    control.set_automatic_suspended(true);
    let spacing = intent(Owner::Spacing, true);
    assert_eq!(control.select(true, &[spacing, intent(Owner::Counter, true)]), Some(Owner::Spacing));
    for owner in [Owner::Counter, Owner::Reflect, Owner::Ledge,
        Owner::Turbo, Owner::Posture, Owner::Trump] {
        assert!(!control.allows(owner));
    }
    assert!(control.allows(Owner::Safety));
    control.release(Owner::Spacing);
    control.set_automatic_suspended(false);
    assert!(!control.allows(Owner::Counter));
    control.set_counter_hold(true);
    assert!(control.allows(Owner::Counter));
}

#[test]
fn counter_requires_hold_then_preempts_sequences_and_keeps_release_reservation() {
    for owner in [
        Owner::Ledge,
        Owner::Reflect,
    ] {
        let mut control = ActionOwnership::new();
        control.select(true, &[intent(owner, true)]);
        assert!(!control.allows(Owner::Counter));
        assert_eq!(
            control.select(true, &[intent(owner, true), intent(Owner::Counter, true)]),
            Some(owner)
        );
        assert_eq!(control.set_counter_hold(true), Some(owner));
        assert_eq!(control.select(true, &[intent(owner, true), intent(Owner::Counter, true)]),
            Some(Owner::Counter));
    }
    let mut control = ActionOwnership::new();
    control.set_counter_hold(true);
    control.select(true, &[intent(Owner::Counter, true)]);
    assert_eq!(
        control.select(
            true,
            &[intent(Owner::Counter, true), intent(Owner::RollRead, true)]
        ),
        Some(Owner::RollRead)
    );
    control.set_counter_hold(false);
    assert_eq!(
        control.select(true, &[intent(Owner::RollRead, true)]),
        Some(Owner::RollRead)
    );
}
#[test]
fn counter_hold_preserves_native_safety_and_excludes_ordinary_owners() {
    let mut control = ActionOwnership::new();
    control.select(true, &[intent(Owner::Safety, true)]);
    assert_eq!(control.set_counter_hold(true), None);
    assert_eq!(control.current_owner(), Some(Owner::Safety));
    assert!(control.allows(Owner::Safety));
    assert!(!control.allows(Owner::Counter));
    control.release(Owner::Safety);
    for owner in [Owner::Defense, Owner::Spacing, Owner::Turbo,
        Owner::Posture, Owner::Trump, Owner::Ledge, Owner::Reflect, Owner::Trip,
        Owner::Fair] {
        assert!(!control.allows(owner));
        assert_eq!(control.select(true, &[intent(owner, true)]), None);
    }
    assert!(control.allows(Owner::Counter));
    assert_eq!(control.select(true, &[intent(Owner::Counter, true)]), Some(Owner::Counter));
    assert!(control.allows(Owner::GrabDodge));
    assert_eq!(control.select(true, &[intent(Owner::Counter, true), intent(Owner::GrabDodge, true)]),
        Some(Owner::GrabDodge));
    assert!(!control.allows(Owner::Counter));
    control.release(Owner::GrabDodge);
    assert_eq!(control.select(true, &[intent(Owner::Counter, true)]), Some(Owner::Counter));
    control.set_counter_hold(false);
    assert_eq!(control.select(true, &[intent(Owner::Safety, true)]), Some(Owner::Safety));
}

#[test]
fn native_survival_preempts_held_counter_without_acknowledging_losing_tech() {
    use kirby_assist_core::shared::controller::action_owner::safety_output;
    use kirby_assist_core::shared::survival::tech_input::TechOutput;
    for (mash, di, sdi) in [
        (Some([1., 0.]), None, None),
        (None, Some([-1., 0.]), None),
        (None, None, Some([0., 1.])),
    ] {
        let mut control = ActionOwnership::new();
        control.set_counter_hold(true);
        let counter = intent(Owner::Counter, true);
        assert_eq!(control.select(true, &[counter]), Some(Owner::Counter));
        assert!(control.allows(Owner::Safety));
        let tech = TechOutput { press: di.is_some(), ..Default::default() };
        let (output, receipt) = safety_output(tech, mash, di, sdi);
        assert_eq!(output.stick, mash.or(di).or(sdi));
        assert!(receipt.is_none());
        assert_eq!(control.select(true, &[counter, intent(Owner::Safety, false)]),
            Some(Owner::Safety));
        assert_eq!(control.current_owner(), None);
        assert_eq!(control.select(true, &[counter]), Some(Owner::Counter));
        assert_eq!(control.select(false, &[intent(Owner::Safety, false)]), None);
    }
    let mut control = ActionOwnership::new();
    control.set_counter_hold(true);
    let counter = intent(Owner::Counter, true);
    control.select(true, &[counter]);
    let tech = TechOutput { press: true, ..Default::default() };
    let (_, receipt) = safety_output(tech, None, None, None);
    assert!(receipt.unwrap().press);
    assert_eq!(control.select(true, &[counter, intent(Owner::Safety, false)]),
        Some(Owner::Safety));
    assert_eq!(control.select(true, &[counter, Intent { owner: Owner::Safety,
        present: false, committed: false }]), Some(Owner::Counter));
}

#[test]
fn acquired_ledge_visit_reserves_new_work_without_replacing_committed_reads() {
    for read in [Owner::OptionRead, Owner::RollRead] {
        let mut control = ActionOwnership::new();
        control.select(true, &[intent(read, true)]);
        control.set_ledge_priority(true);
        assert!(control.allows(read));
        assert!(!control.allows(Owner::Ledge));
        assert_eq!(
            control.select(true, &[intent(read, true), intent(Owner::Ledge, true)]),
            Some(read)
        );
        assert_eq!(
            control.select(true, &[intent(Owner::Ledge, true)]),
            Some(Owner::Ledge)
        );
        for _ in 0..8 {
            assert_eq!(
                control.select(true, &[intent(read, true), intent(Owner::Ledge, true)]),
                Some(read)
            );
        }
        assert_eq!(control.select(false, &[intent(Owner::Ledge, true)]), None);
        assert!(!control.ledge_priority());
        assert!(control.allows(read));
    }
}

#[test]
fn committed_actions_keep_control_through_release_frames_and_passive_competitors() {
    for owner in [
        Owner::Ledge,
        Owner::RollRead,
        Owner::Fair,
        Owner::Fair,
        Owner::Trip,
    ] {
        let mut control = ActionOwnership::new();
        assert_eq!(control.select(true, &[intent(owner, true)]), Some(owner));
        for _ in 0..20 {
            assert_eq!(
                control.select(
                    true,
                    &[
                        intent(owner, true),
                        intent(Owner::Defense, false),
                        intent(Owner::Turbo, false)
                    ]
                ),
                Some(owner)
            );
        }
        assert_eq!(
            control.select(true, &[intent(Owner::Defense, false)]),
            Some(Owner::Defense),
            "completion hands back in the same sample"
        );
    }
}
#[test]
fn native_safety_preempts_committed_reactions_and_scope_still_cancels() {
    let mut control = ActionOwnership::new();
    control.select(true, &[intent(Owner::RollRead, true)]);
    assert!(!control.allows(Owner::Ledge));
    assert!(!control.allows(Owner::Defense));
    assert_eq!(
        control.select(
            true,
            &[intent(Owner::RollRead, true), intent(Owner::Trip, true)]
        ),
        Some(Owner::RollRead)
    );
    assert_eq!(
        control.select(
            true,
            &[intent(Owner::Trip, true), intent(Owner::Fair, true)]
        ),
        Some(Owner::Trip)
    );
    assert_eq!(
        control.select(
            true,
            &[intent(Owner::Trip, true), intent(Owner::Safety, false)]
        ),
        Some(Owner::Safety),
        "native safety must preempt an active auto reaction"
    );
    assert_eq!(control.select(false, &[intent(Owner::Trip, true)]), None);
    assert!(control.allows(Owner::Ledge));
}
#[test]
fn safety_preemption_respects_presence_and_releases_the_old_reservation() {
    for committed in [false, true] {
        let mut control = ActionOwnership::new();
        let tape = intent(Owner::RollRead, true);
        control.select(true, &[tape]);
        control.set_ledge_priority(true);
        control.set_automatic_suspended(true);
        assert!(control.allows(Owner::Safety));
        assert_eq!(
            control.select(
                true,
                &[
                    tape,
                    Intent {
                        owner: Owner::Safety,
                        present: false,
                        committed,
                    }
                ]
            ),
            Some(Owner::RollRead)
        );
        assert_eq!(
            control.select(true, &[tape, intent(Owner::Safety, committed)]),
            Some(Owner::Safety)
        );
        assert_eq!(control.current_owner(), committed.then_some(Owner::Safety));
        assert_eq!(control.select(true, &[tape]), Some(Owner::RollRead));
        assert_eq!(
            control.select(false, &[intent(Owner::Safety, committed)]),
            None
        );
    }
}

#[test]
fn explicit_manual_tools_yield_to_roll_reads_and_confirmed_followups() {
    for manual in [Owner::Trump] {
        let mut control = ActionOwnership::new();
        control.select(true, &[intent(Owner::RollRead, true)]);
        assert_eq!(
            control.select(true, &[intent(Owner::RollRead, true), intent(manual, true)]),
            Some(Owner::RollRead)
        );
        let mut control = ActionOwnership::new();
        control.select(true, &[intent(Owner::Trip, true)]);
        assert_eq!(
            control.select(true, &[intent(Owner::Trip, true), intent(manual, true)]),
            Some(Owner::Trip)
        );
    }
}
#[test]
fn trip_fsmash_stick_and_a_remain_paired_when_no_timed_punish_is_present() {
    for facing in [-1.0, 1.0] {
        let mut trip = TripFollowup::default();
        let mut control = ActionOwnership::new();
        let mut overlay = ManualOverlay::default();
        let mut targets = kirby_assist_core::fighters::kirby::TripTargets::default();
        targets[0] = Some(TripTarget {
            id: 2,
            status: kirby_assist_core::fighters::native_states::status::SLIP_WAIT,
            relative_position: [facing * 8.0, 0.0],
            grounded: true,
            hit_confirmed: true,
        });
        let base = TripContext {
            smash_buffer_open: true,
            object: 1,
            kirby: true,
            status: kirby_assist_core::fighters::native_states::status::ATTACK_LW3,
            motion: 1,
            frame: 10.0,
            grounded: true,
            facing,
            stopped: false,
            targets,
        };
        let mut before = base;
        before.frame = 9.0;
        before.targets[0].as_mut().unwrap().status = kirby_assist_core::fighters::native_states::status::WAIT;
        before.targets[0].as_mut().unwrap().hit_confirmed = false;
        trip.sample(true, before);
        for step in 0..6 {
            let out = trip.sample(
                true,
                TripContext {
                    frame: 10.0 + step as f32,
                    ..base
                },
            );
            assert_eq!(
                control.select(
                    true,
                    &[intent(Owner::Trip, true), intent(Owner::Defense, false)]
                ),
                Some(Owner::Trip)
            );
            let raw = overlay.apply_controls(
                ButtonTrace::default(),
                [0.0, -1.0],
                TurboOutput { stick: out.stick },
                0,
                out.requested,
                out.owned,
            );
            assert_eq!(
                raw.buttons.held & MAPPER_A,
                if step % 2 == 1 { MAPPER_A } else { 0 }
            );
            if step % 2 == 1 {
                assert_eq!(raw.stick, [facing, 0.0]);
            }
        }
    }
}

#[test]
fn reaction_can_interrupt_ordinary_work_but_ledge_reservation_cannot() {
    for punish in [Owner::Ledge, Owner::RollRead] {
        for other in [
            Owner::Trip,
            Owner::Fair,
            Owner::Fair,
            Owner::Trump,
            Owner::Defense,
            Owner::Turbo,
            Owner::Posture,
        ] {
            for committed in [false, true] {
                let mut control = ActionOwnership::new();
                control.select(true, &[intent(other, committed)]);
                // An acquired ledge visit reserves the next free packet.
                control.set_ledge_priority(punish == Owner::Ledge);
                let expected = if committed && punish == Owner::Ledge { other } else { punish };
                assert_eq!(
                    control.select(true, &[intent(other, committed), intent(punish, true)]),
                    Some(expected)
                );
            }
        }
    }
}

#[test]
fn priority_reads_interrupt_only_lower_ranked_tapes() {
    for (current, next, interrupt) in [
        (Owner::Ledge, Owner::RollRead, true),
        (Owner::Ledge, Owner::OptionRead, true),
        (Owner::RollRead, Owner::OptionRead, true),
        (Owner::OptionRead, Owner::RollRead, false),
        (Owner::RollRead, Owner::Ledge, false),
    ] {
        let mut control = ActionOwnership::new();
        control.select(true, &[intent(current, true)]);
        assert_eq!(control.allows(next), interrupt);
        assert_eq!(
            control.select(true, &[intent(current, true), intent(next, true)]),
            Some(if interrupt { next } else { current })
        );
        assert_eq!(
            control.select(true, &[intent(current, true), intent(Owner::Safety, false)]),
            Some(Owner::Safety),
            "native safety must preempt committed controller sequences"
        );
    }
}
#[test]
fn posture_is_last_even_while_other_modes_are_only_preparing() {
    for other in [
        Owner::Safety,
        Owner::OptionRead,
        Owner::Trip,
        Owner::Fair,
        Owner::Fair,
        Owner::Trump,
        Owner::Ledge,
        Owner::RollRead,
        Owner::Defense,
        Owner::Turbo,
    ] {
        let mut control = ActionOwnership::new();
        assert_eq!(
            control.select(true, &[intent(Owner::Posture, false)]),
            Some(Owner::Posture)
        );
        assert!(
            control.allows(other),
            "crouching must not block proposal generation for {other:?}"
        );
        assert_eq!(
            control.select(true, &[intent(Owner::Posture, false), intent(other, false)]),
            Some(other)
        );
    }
}

#[test]
fn ledge_reservation_blocks_ordinary_actions_until_released() {
    for owner in [
        Owner::Trip,
        Owner::Fair,
        Owner::Trump,
    ] {
        let mut control = ActionOwnership::new();
        control.set_ledge_priority(true);
        assert!(!control.allows(owner));
        assert!(control.allows(Owner::Ledge));
        assert_eq!(
            control.select(true, &[intent(owner, true), intent(Owner::Ledge, true)]),
            Some(Owner::Ledge)
        );
        control.set_ledge_priority(false);
        assert!(
            !control.allows(owner),
            "reservation loss cannot end a still-running tape"
        );
        control.release(Owner::Ledge);
        assert!(control.allows(owner));
        assert_eq!(control.select(true, &[intent(owner, true)]), Some(owner));
    }
}

#[test]
fn priority_responses_take_over_only_lower_ranked_inputs_in_either_order() {
    let order = [Owner::Safety, Owner::GrabDodge, Owner::OutOfShield,
        Owner::OptionRead, Owner::RollRead, Owner::Counter, Owner::Reflect,
        Owner::Ledge, Owner::Trip, Owner::Fair, Owner::Trump, Owner::Spacing];
    for (rank, &current) in order.iter().enumerate() {
        for (index, &other) in order[..5].iter().enumerate() {
            for reverse in [true, false] {
                let mut control = ActionOwnership::new();
                control.set_counter_hold(current == Owner::Counter);
                let active = intent(current, true);
                assert_eq!(control.select(true, &[active]), Some(current));
                let mut pair = [active, intent(other, other != Owner::Safety)];
                if reverse { pair.reverse(); }
                let expected = if index < rank { other } else { current };
                assert_eq!(control.allows(other), index <= rank, "{other:?} vs {current:?}");
                assert_eq!(control.select(true, &pair), Some(expected));
            }
        }
    }
    let mut control = ActionOwnership::new();
    control.select(true, &[intent(Owner::OutOfShield, true)]);
    control.set_ledge_priority(true);
    assert_eq!(
        control.select(
            true,
            &[intent(Owner::OutOfShield, true), intent(Owner::Ledge, true)]
        ),
        Some(Owner::OutOfShield)
    );
}

#[test]
fn lifecycle_plan_preserves_defensive_handoffs_without_retaining_unrelated_modes() {
    use kirby_assist_core::shared::controller::mode_rules::LifecycleModes;
    let modes = LifecycleModes { spacing_held: true, counter_held: true, grab_dodge_enabled: true };
    let dodge = modes.preemption(Some(Owner::GrabDodge));
    assert!(dodge.keep_counter && !dodge.keep_spacing && dodge.keep_dodge_defense);
    assert!(!dodge.keep_ledge_defense && !dodge.keep_out_of_shield && !dodge.keep_dodge_response);
    let spacing = modes.preemption(Some(Owner::Spacing));
    assert!(spacing.keep_spacing && spacing.keep_ledge_defense && spacing.keep_out_of_shield);
    assert!(spacing.keep_dodge_defense && !spacing.keep_counter);
    let response = modes.preemption(Some(Owner::OptionRead));
    assert!(response.keep_dodge_response);
    assert!(!response.keep_counter && !response.keep_spacing && !response.keep_dodge_defense);
    for winner in [None, Some(Owner::Safety), Some(Owner::RollRead)] {
        let plan = modes.preemption(winner);
        assert!(!plan.keep_counter && !plan.keep_spacing && !plan.keep_ledge_defense
            && !plan.keep_out_of_shield && !plan.keep_dodge_response && !plan.keep_dodge_defense);
    }
    let disabled = LifecycleModes::default();
    assert!(!disabled.preemption(Some(Owner::GrabDodge)).keep_spacing);
    assert!(!disabled.preemption(Some(Owner::GrabDodge)).keep_counter);
    assert!(!disabled.preemption(Some(Owner::Spacing)).keep_out_of_shield);
    assert!(!disabled.retain_suspended_counter(false));
    assert!(disabled.retain_suspended_counter(true));
}

#[test]
fn held_mode_resolution_preserves_counter_spacing_and_custom_preview_precedence() {
    use kirby_assist_core::shared::controller::mode_rules::HeldModes;
    for counter in [false, true] {
        for spacing in [false, true] {
            for ledge in [false, true] {
                for custom in [false, true] {
                    for reserved in [false, true] {
                        let modes = HeldModes::resolve(counter.then_some(Owner::Counter),
                            spacing, ledge, custom, reserved);
                        let ledge_active = ledge && (!spacing || custom);
                        let expected_owner = if counter || custom { None }
                            else if spacing { Some(Owner::Spacing) }
                            else { None };
                        assert_eq!(modes.ledge_active, ledge_active);
                        assert_eq!(modes.l_owner, expected_owner);
                        assert_eq!(modes.spacing_active, spacing && !custom && !counter);
                        assert_eq!(modes.automatic_suspended, counter || custom || reserved);
                        let mut ownership = ActionOwnership::new();
                        ownership.set_counter_hold(counter);
                        ownership.set_l_mode_hold(modes.l_owner);
                        ownership.set_automatic_suspended(modes.automatic_suspended);
                        let rules = ownership.rules();
                        assert_eq!(rules.counter_held, counter);
                        assert_eq!(rules.spacing_held, expected_owner == Some(Owner::Spacing));
                        assert_eq!(rules.ledge_priority, expected_owner == Some(Owner::Ledge));
                        ownership.select(false, &[]);
                        assert_eq!(ownership.rules(), Default::default());
                    }
                }
            }
        }
    }
}

#[test]
fn tilt_interrupts_only_passive_spacing_and_priority_is_order_independent() {
    let mut control = ActionOwnership::new();
    control.set_l_mode_hold(Some(Owner::Spacing));
    control.select(true, &[intent(Owner::Spacing, true)]);
    let mut output = kirby_assist_core::policies::auto_spacing::Output::default();
    output.controller.stick = Some([0.2, 0.]);
    assert!(!ActionOwnership::spacing_requested(true, output));
    output.controller.owned = MAPPER_A;
    output.attack = true;
    assert!(!ActionOwnership::spacing_requested(true, output));
    output.attack = false;
    assert!(ActionOwnership::spacing_requested(true, output));
    assert_eq!(control.select(true, &[intent(Owner::Posture, false)]), Some(Owner::Posture));

    let mut options = [intent(Owner::RollRead, true), intent(Owner::OutOfShield, true)];
    for _ in 0..2 {
        let (winner, allowed) = control.select_with_mask(true, &options);
        assert_eq!(winner, Some(Owner::OutOfShield));
        assert_eq!(allowed, (1 << Owner::RollRead as u8) | (1 << Owner::OutOfShield as u8));
        let (_, locked) = control.select_with_mask(true, &options);
        assert_eq!(locked, 1 << Owner::OutOfShield as u8);
        control.release(Owner::OutOfShield);
        options.reverse();
    }
}

#[test]
fn scripted_grabs_from_neutral_keep_their_owner_and_block_competing_inputs() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::policies::grab_handoff::GrabHandoff;
    use kirby_assist_core::shared::native_input::MAPPER_R;
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;

    for owner in [Owner::Ledge, Owner::RollRead, Owner::OptionRead] {
        let mut handoff = GrabHandoff::default();
        let mut control = ActionOwnership::new();
        let mut requests = [intent(owner, true), intent(Owner::Posture, false)];
        handoff.observe(true, status::WAIT, situation::GROUND);
        handoff.restrict(&mut requests);
        let winner = control.select(true, &requests);
        assert_eq!(winner, Some(owner));
        let packet = GrabHandoff::grab_packet(ControllerOutput {
            requested: MAPPER_R,
            owned: MAPPER_R,
            ..Default::default()
        });
        assert_eq!(packet.requested, MAPPER_R);
        assert!(handoff.permits(winner, packet, Some([0.; 2])));

        handoff.mapped(1, winner, true, true, true);
        handoff.restrict(&mut requests);
        assert!(requests[0].present && !requests[1].present);
        handoff.observe(true, status::CATCH, situation::GROUND);
        assert!(!handoff.pending());
    }
}

#[test]
fn micro_steps_never_lock_reactions_or_share_a_guard_packet() {
    use kirby_assist_core::shared::controller::action_owner::MovementProposals;
    for owner in [Owner::GrabDodge, Owner::RollRead, Owner::OptionRead, Owner::OutOfShield,
        Owner::Defense, Owner::Safety] {
        let mut control = ActionOwnership::new();
        control.set_l_mode_hold(Some(Owner::Spacing));
        let request = MovementProposals { eligible: true, spacing_held: true,
            spacing_requested: true, ..Default::default() };
        let [_, step] = control.movement_intents(request);
        assert_eq!(control.select(true, &[step]), Some(Owner::Spacing));
        assert_eq!(control.current_owner(), None);
        let reaction = intent(owner, owner != Owner::Defense && owner != Owner::Safety);
        assert_eq!(control.select(true, &[reaction, step]), Some(owner));
        let [ledge, blocked] = control.movement_intents(MovementProposals {
            auto_guarding: true, ledge_active: true, ..request
        });
        assert!(!blocked.present && !ledge.present);
    }
}

#[test]
fn configured_reactions_can_preempt_spacing_and_finish_while_l_stays_held() {
    use kirby_assist_core::shared::controller::mode_rules::HeldModes;
    let modes = HeldModes::resolve(None, true, false, false, false);
    for owner in [Owner::RollRead, Owner::OptionRead, Owner::OutOfShield, Owner::GrabDodge] {
        let mut control = ActionOwnership::new();
        let spacing = intent(Owner::Spacing, true);
        control.set_l_mode_hold(modes.l_owner);
        assert_eq!(control.select(true, &[spacing]), Some(Owner::Spacing));
        let guard = intent(Owner::Defense, false);
        for _ in 0..3 {
            assert_eq!(control.set_l_mode_hold(modes.l_owner), None);
            control.set_automatic_suspended(modes.automatic_suspended);
            assert!(control.allows(owner));
            assert_eq!(control.select(true, &[intent(owner, true), spacing, guard]), Some(owner));
        }
        assert_eq!(control.select(true, &[spacing, guard]), Some(Owner::Defense));
        assert_eq!(control.select(true, &[spacing]), Some(Owner::Spacing));
    }
}

#[test]
fn committed_ledge_mode_survives_release_and_competing_holds_until_completion() {
    use kirby_assist_core::shared::controller::mode_rules::HeldModes;
    let modes = HeldModes::resolve_committed_ledge(true, Some(Owner::Counter),
        true, false, true, false);
    assert!(modes.ledge_active);
    assert!(!modes.spacing_active);
    assert_eq!(modes.l_owner, Some(Owner::Ledge));
    let mut ownership = ActionOwnership::new();
    ownership.set_l_mode_hold(modes.l_owner);
    ownership.set_automatic_suspended(modes.automatic_suspended);
    assert_eq!(ownership.select(true, &[intent(Owner::Ledge, true)]), Some(Owner::Ledge));
    assert_eq!(ownership.select(true, &[intent(Owner::Ledge, true),
        intent(Owner::Spacing, true), intent(Owner::Trip, true)]), Some(Owner::Ledge));
    ownership.release(Owner::Ledge);
    let released = HeldModes::resolve_committed_ledge(false, None, false, false, false, false);
    assert!(!released.ledge_active);
    ownership.set_l_mode_hold(released.l_owner);
    ownership.set_automatic_suspended(released.automatic_suspended);
    assert_eq!(ownership.select(true, &[intent(Owner::RollRead, true)]), Some(Owner::RollRead));
}

#[test]
fn every_fresh_pair_has_one_winner_in_either_order() {
    use Owner::*;
    let order = [Safety, GrabDodge, OutOfShield, OptionRead, RollRead,
        Counter, Reflect, Defense, Trip, Fair, Trump, Ledge, Spacing, Turbo, Posture];
    for (index, &higher) in order.iter().enumerate() {
        for &lower in &order[index + 1..] {
            for pair in [[higher, lower], [lower, higher]] {
                let mut control = ActionOwnership::new();
                control.set_counter_watch(true);
                control.set_guard_threat(true);
                let proposals = pair.map(|owner| intent(owner, false));
                let (winner, admitted) = control.select_with_mask(true, &proposals);
                assert_eq!(admitted, (1 << higher as u8) | (1 << lower as u8));
                assert_eq!(winner, Some(higher), "{pair:?}");
                assert_eq!(control.current_owner(), None);
            }
        }
    }
}

#[test]
fn incoming_guard_beats_ordinary_followups_but_a_tail_only_blocks_movement() {
    for other in [Owner::Trip, Owner::Fair] {
        let mut control = ActionOwnership::new();
        let shield = intent(Owner::Defense, false);
        let punish = intent(other, true);
        control.set_guard_threat(true);
        assert_eq!(control.select(true, &[punish, shield]), Some(Owner::Defense));
        control.set_guard_threat(false);
        assert_eq!(control.select(true, &[shield, intent(Owner::Spacing, true)]), Some(Owner::Defense));
        assert_eq!(control.select(true, &[shield, punish]), Some(other));
        control.set_guard_threat(true);
        assert_eq!(control.select(true, &[shield, punish]), Some(other));
        assert_eq!(control.select(true, &[shield, punish, intent(Owner::Safety, false)]), Some(Owner::Safety));
        assert_eq!(control.current_owner(), None);
    }
}

#[test]
fn grab_wait_blocks_new_inputs_and_walk_requires_free_axes() {
    use kirby_assist_core::shared::controller::mode_rules::ModeRules;
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
    let mut control = ActionOwnership::new();
    control.set_l_mode_hold(Some(Owner::Spacing));
    control.set_grab_wait(true);
    for owner in [Owner::Spacing, Owner::Ledge, Owner::Reflect, Owner::RollRead, Owner::GrabDodge,
        Owner::Trip, Owner::OutOfShield, Owner::Posture, Owner::Turbo] {
        assert!(!control.allows(owner));
    }
    assert!(control.allows(Owner::Safety));
    assert!(control.allows(Owner::Defense));
    control.set_grab_wait(false);
    assert!(control.allows(Owner::RollRead));
    let mut output = ControllerOutput::NONE;
    assert!(!ModeRules::permits_walk(Some(Owner::Defense), output));
    for owner in [None, Some(Owner::Ledge), Some(Owner::Spacing)] {
        assert!(ModeRules::permits_walk(owner, output));
        output.stick = Some([0.; 2]);
        assert!(!ModeRules::permits_walk(owner, output));
        output.stick = None;
        output.owned = MAPPER_A;
        assert!(!ModeRules::permits_walk(owner, output));
        output.owned = 0;
    }
}

#[test]
fn passive_shield_tail_yields_but_a_real_shield_response_wins() {
    let tail = intent(Owner::OutOfShield, false);
    for owner in [Owner::RollRead, Owner::OptionRead, Owner::Counter] {
        let response = intent(owner, true);
        for pair in [[tail, response], [response, tail]] {
            let mut control = ActionOwnership::new();
            control.set_counter_watch(true);
            assert_eq!(control.select(true, &pair), Some(owner));
            assert_eq!(control.select(true, &pair), Some(owner));
            let grab = intent(Owner::OutOfShield, true);
            assert_eq!(control.select(true, &[response, grab]), Some(Owner::OutOfShield));
        }
    }
}
