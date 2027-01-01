use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};
use kirby_assist_core::fighters::kirby::{TripContext, TripFollowup, TripTarget};
use kirby_assist_core::manual_controls::{ManualOverlay, TurboOutput};
use kirby_assist_core::shared::native_input::{ButtonTrace, MAPPER_A};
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
        (Owner::AutoReact, 1),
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
    use kirby_assist_core::assistance::controller::action_owner::MovementProposals;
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
fn rejected_shield_proposal_cannot_veto_held_movement() {
    use kirby_assist_core::assistance::controller::action_owner::MovementProposals;
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
    for mode in [Owner::Spacing, Owner::Ledge] {
        let mut ownership = ActionOwnership::new();
        ownership.set_l_mode_hold(Some(mode));
        let [ledge, spacing] = ownership.movement_intents(MovementProposals {
            eligible: true,
            ledge_active: mode == Owner::Ledge,
            ledge: ControllerOutput { stick: Some([0.2, 0.]), ..ControllerOutput::NONE },
            spacing_held: mode == Owner::Spacing,
            spacing_requested: true,
            out_of_shield_owns_buttons: true,
            ..Default::default()
        });
        let shield = intent(Owner::OutOfShield, true);
        assert_eq!(ownership.select(true, &[ledge, spacing, shield]), Some(mode));
    }
}

#[test]
fn safety_overlap_replays_button_ownership_from_the_selected_phase() {
    use kirby_assist_core::assistance::controller::action_owner::safety_output_with_deadline;
    use kirby_assist_core::shared::native_input::{
        MAPPER_RIGHT_STICK_DIRECTIONS, MAPPER_STICK_CLICKS, MAPPER_ZR, SEQUENCE_GUARD_INPUTS,
    };
    use kirby_assist_core::assistance::survival::tech_input::TechOutput;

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
fn delivered_sequences_survive_mode_changes_and_new_defense() {
    use Owner::*;
    for owner in [Ledge, OutOfShield, AutoReact, OptionRead, Trip, Fair, Trump] {
        for interrupt in [Safety, GrabDodge] {
            let mut control = ActionOwnership::new();
            let tape = intent(owner, true);
            assert_eq!(control.select(true, &[tape]), Some(owner));
            control.acknowledge_action(owner);
            assert_eq!(control.set_l_mode_hold(Some(Spacing)), None);
            for competitor in [OutOfShield, OptionRead, AutoReact, Defense, Spacing] {
                assert_eq!(control.select(true, &[tape, intent(competitor, true)]), Some(owner));
            }
            assert_eq!(control.select(true, &[tape, intent(interrupt, true)]), Some(owner));
            assert!(control.protected(owner));
            assert_eq!(control.select(true, &[intent(interrupt, true)]), Some(interrupt));
            assert!(!control.protected(owner));
        }
    }
}

#[test]
fn l_modes_preempt_unsubmitted_scripts_switch_cleanly_and_preserve_safety() {
    for mode in [Owner::Ledge, Owner::Spacing] {
        for previous in [Owner::AutoReact, Owner::OutOfShield, Owner::GrabDodge, Owner::OptionRead,
            Owner::Trip, Owner::Fair, Owner::Trump, Owner::Ledge, Owner::Spacing, Owner::Safety] {
            let mut control = ActionOwnership::new();
            control.select(true, &[intent(previous, true)]);
            let retained = matches!(previous, Owner::GrabDodge | Owner::Safety)
                || mode == Owner::Spacing && matches!(previous,
                    Owner::AutoReact | Owner::OptionRead | Owner::OutOfShield | Owner::Trip | Owner::Fair);
            assert_eq!(control.set_l_mode_hold(Some(mode)), (previous != mode && !retained).then_some(previous));
            assert_eq!(control.allows(mode), !retained);
            control.release(previous);
            assert_eq!(control.select(true, &[intent(mode, true)]), Some(mode));
        }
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
    assert!(control.allows(Owner::AutoReact), "automatic reactions resume after L release");
}

#[test]
fn held_spacing_reserves_modes_even_without_an_attack_packet() {
    let mut control = ActionOwnership::new();
    control.set_automatic_suspended(true);
    let spacing = intent(Owner::Spacing, true);
    assert_eq!(control.select(true, &[spacing, intent(Owner::Posture, true)]), Some(Owner::Spacing));
    for owner in [Owner::Ledge, Owner::Turbo, Owner::Posture, Owner::Trump] {
        assert!(!control.allows(owner));
    }
    assert!(control.allows(Owner::Safety));
    control.release(Owner::Spacing);
    control.set_automatic_suspended(false);
    assert!(control.allows(Owner::AutoReact));
}

#[test]
fn native_survival_preempts_reactions_without_acknowledging_losing_tech() {
    use kirby_assist_core::assistance::controller::action_owner::safety_output_with_deadline;
    use kirby_assist_core::assistance::survival::tech_input::TechOutput;
    for (mash, di, sdi) in [
        (Some([1., 0.]), None, None),
        (None, Some([-1., 0.]), None),
        (None, None, Some([0., 1.])),
    ] {
        let mut control = ActionOwnership::new();
        let reaction = intent(Owner::AutoReact, true);
        assert_eq!(control.select(true, &[reaction]), Some(Owner::AutoReact));
        assert!(control.allows(Owner::Safety));
        let tech = TechOutput { press: di.is_some(), ..Default::default() };
        let (output, receipt) = safety_output_with_deadline(tech, mash, di, sdi, false);
        assert_eq!(output.stick, mash.or(di).or(sdi));
        assert!(receipt.is_none());
        assert_eq!(control.select(true, &[reaction, intent(Owner::Safety, false)]),
            Some(Owner::Safety));
        assert_eq!(control.current_owner(), None);
        assert_eq!(control.select(true, &[reaction]), Some(Owner::AutoReact));
        assert_eq!(control.select(false, &[intent(Owner::Safety, false)]), None);
    }
    let mut control = ActionOwnership::new();
    let reaction = intent(Owner::AutoReact, true);
    control.select(true, &[reaction]);
    let tech = TechOutput { press: true, ..Default::default() };
    let (_, receipt) = safety_output_with_deadline(tech, None, None, None, false);
    assert!(receipt.unwrap().press);
    assert_eq!(control.select(true, &[reaction, intent(Owner::Safety, false)]),
        Some(Owner::Safety));
    assert_eq!(control.select(true, &[reaction, Intent { owner: Owner::Safety,
        present: false, committed: false }]), Some(Owner::AutoReact));
}

#[test]
fn acquired_ledge_visit_reserves_new_work_without_replacing_committed_reads() {
    for read in [Owner::OptionRead, Owner::AutoReact] {
        let mut control = ActionOwnership::new();
        control.select(true, &[intent(read, true)]);
        control.acknowledge_action(read);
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
                Some(Owner::Ledge)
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
        Owner::AutoReact,
        Owner::GrabDodge,
        Owner::OutOfShield,
        Owner::OptionRead,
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
fn safety_can_preempt_a_selected_reaction_before_its_first_delivery() {
    let mut control = ActionOwnership::new();
    let reaction = intent(Owner::AutoReact, true);
    let idle = Intent::passive(Owner::Safety, false);
    assert_eq!(control.select(true, &[reaction]), Some(Owner::AutoReact));
    assert_eq!(control.select(true, &[reaction, idle]), Some(Owner::AutoReact));
    assert_eq!(control.select(true, &[reaction, intent(Owner::Safety, false)]), Some(Owner::Safety));
    assert_eq!(control.select(true, &[reaction, idle]), Some(Owner::AutoReact));
    assert!(!control.allows(Owner::Ledge));
    assert!(!control.allows(Owner::Defense));
    assert_eq!(
        control.select(
            true,
            &[intent(Owner::AutoReact, true), intent(Owner::Trip, true)]
        ),
        Some(Owner::AutoReact)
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
        "the pending trip follow-up has not sent any inputs"
    );
    assert_eq!(control.select(false, &[intent(Owner::Trip, true)]), None);
    assert!(control.allows(Owner::Ledge));
}
#[test]
fn explicit_manual_tools_yield_to_auto_react_and_confirmed_followups() {
    let manual = Owner::Trump;
    let mut control = ActionOwnership::new();
    control.select(true, &[intent(Owner::AutoReact, true)]);
    assert_eq!(
        control.select(true, &[intent(Owner::AutoReact, true), intent(manual, true)]),
        Some(Owner::AutoReact)
    );
    let mut control = ActionOwnership::new();
    control.select(true, &[intent(Owner::Trip, true)]);
    assert_eq!(
        control.select(true, &[intent(Owner::Trip, true), intent(manual, true)]),
        Some(Owner::Trip)
    );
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
            body_half_width: 0.,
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
    for punish in [Owner::Ledge, Owner::AutoReact] {
        for other in [
            Owner::Trip,
            Owner::Fair,
            Owner::Trump,
            Owner::Defense,
            Owner::Turbo,
            Owner::Posture,
        ] {
            for committed in [false, true] {
                let mut control = ActionOwnership::new();
                control.select(true, &[intent(other, committed)]);
                if committed && punish == Owner::Ledge { control.acknowledge_action(other); }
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
        (Owner::Ledge, Owner::AutoReact, true),
        (Owner::Ledge, Owner::OptionRead, true),
        (Owner::AutoReact, Owner::OptionRead, true),
        (Owner::OptionRead, Owner::AutoReact, false),
        (Owner::AutoReact, Owner::Ledge, false),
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
    for other in Owner::ALL.into_iter().filter(|&owner| owner != Owner::Posture) {
        let mut control = ActionOwnership::new();
        control.set_counter_watch(true);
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
        Owner::OptionRead, Owner::AutoReact,
        Owner::Ledge, Owner::Trip, Owner::Fair, Owner::Trump, Owner::Spacing];
    for (rank, &current) in order.iter().enumerate() {
        for (index, &other) in order[..5].iter().enumerate() {
            for reverse in [true, false] {
                let mut control = ActionOwnership::new();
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
    control.acknowledge_action(Owner::OutOfShield);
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
    use kirby_assist_core::assistance::controller::mode_rules::LifecycleModes;
    let modes = LifecycleModes { spacing_held: true, grab_dodge_enabled: true };
    let dodge = modes.preemption(Some(Owner::GrabDodge));
    assert!(!dodge.keep_spacing && dodge.keep_dodge_defense);
    assert!(!dodge.keep_ledge_defense && !dodge.keep_out_of_shield && !dodge.keep_dodge_response);
    let spacing = modes.preemption(Some(Owner::Spacing));
    assert!(spacing.keep_spacing && spacing.keep_ledge_defense && spacing.keep_out_of_shield);
    assert!(spacing.keep_dodge_defense);
    let response = modes.preemption(Some(Owner::OptionRead));
    assert!(response.keep_dodge_response);
    assert!(!response.keep_spacing && !response.keep_dodge_defense);
    for winner in [None, Some(Owner::Safety), Some(Owner::AutoReact)] {
        let plan = modes.preemption(winner);
        assert_eq!(plan.keep_guard_history, winner.is_none());
        assert_eq!(plan.keep_reaction, winner == Some(Owner::AutoReact));
        assert_eq!(plan.keep_turbo && plan.keep_posture, winner.is_none());
        assert!(!plan.keep_spacing && !plan.keep_ledge_defense
            && !plan.keep_out_of_shield && !plan.keep_dodge_response && !plan.keep_dodge_defense);
    }
    let disabled = LifecycleModes::default();
    assert!(!disabled.preemption(Some(Owner::GrabDodge)).keep_spacing);
    assert!(!disabled.preemption(Some(Owner::Spacing)).keep_out_of_shield);
}

#[test]
fn held_mode_resolution_preserves_spacing_and_custom_preview_precedence() {
    use kirby_assist_core::assistance::controller::mode_rules::HeldModes;
    for spacing in [false, true] {
        for ledge in [false, true] {
            for custom in [false, true] {
                for reserved in [false, true] {
                    let modes = HeldModes::resolve_controller(false, false,
                        spacing, ledge, custom, reserved);
                    let ledge_active = ledge && (!spacing || custom);
                    let expected_owner = if custom { None }
                        else if spacing { Some(Owner::Spacing) }
                        else { None };
                    assert_eq!(modes.ledge_active, ledge_active);
                    assert_eq!(modes.l_owner, expected_owner);
                    assert_eq!(modes.spacing_active, spacing && !custom);
                    assert_eq!(modes.automatic_suspended, custom || reserved);
                    let mut ownership = ActionOwnership::new();
                    ownership.set_l_mode_hold(modes.l_owner);
                    ownership.set_automatic_suspended(modes.automatic_suspended);
                    let rules = ownership.rules();
                    assert_eq!(rules.spacing_held, expected_owner == Some(Owner::Spacing));
                    assert_eq!(rules.ledge_priority, expected_owner == Some(Owner::Ledge));
                    ownership.select(false, &[]);
                    assert_eq!(ownership.rules(), Default::default());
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
    let mut output = kirby_assist_core::assistance::auto_spacing::Output::default();
    output.controller.stick = Some([0.2, 0.]);
    assert!(!ActionOwnership::spacing_requested(true, output));
    output.controller.owned = MAPPER_A;
    output.attack = true;
    assert!(ActionOwnership::spacing_requested(true, output));
    output.attack = false;
    assert!(ActionOwnership::spacing_requested(true, output));
    assert_eq!(control.select(true, &[intent(Owner::Posture, false)]), Some(Owner::Posture));

    control.set_l_mode_hold(None);
    let mut options = [intent(Owner::AutoReact, true), intent(Owner::OutOfShield, true)];
    for _ in 0..2 {
        let (winner, allowed) = control.select_with_mask(true, &options);
        assert_eq!(winner, Some(Owner::OutOfShield));
        assert_eq!(allowed, (1 << Owner::AutoReact as u8) | (1 << Owner::OutOfShield as u8));
        let (_, locked) = control.select_with_mask(true, &options);
        assert_eq!(locked, 1 << Owner::OutOfShield as u8);
        control.release(Owner::OutOfShield);
        options.reverse();
    }
}

#[test]
fn scripted_grabs_from_neutral_keep_their_owner_and_block_competing_inputs() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::assistance::grab_handoff::GrabHandoff;
    use kirby_assist_core::shared::native_input::MAPPER_R;
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;

    for owner in [Owner::Ledge, Owner::AutoReact, Owner::OptionRead] {
        let mut handoff = GrabHandoff::default();
        let mut control = ActionOwnership::new();
        let mut requests = [intent(owner, true), intent(Owner::Posture, false)];
        handoff.observe_native(true, Some(kirby_assist_core::shared::observations::gameplay::GameplayContext {
            status: status::WAIT, situation: situation::GROUND, ..Default::default()
        }));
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
        assert_eq!(handoff.restrict(&mut requests), 1 << Owner::Posture as u8);
        assert!(requests[0].present && !requests[1].present);
        handoff.observe_native(true, Some(kirby_assist_core::shared::observations::gameplay::GameplayContext {
            status: status::CATCH, situation: situation::GROUND, ..Default::default()
        }));
        assert!(!handoff.pending());
    }
}

#[test]
fn micro_steps_never_lock_reactions_or_share_a_guard_packet() {
    use kirby_assist_core::assistance::controller::action_owner::MovementProposals;
    for owner in [Owner::GrabDodge, Owner::AutoReact, Owner::OptionRead, Owner::OutOfShield,
        Owner::Defense, Owner::Safety] {
        let mut control = ActionOwnership::new();
        control.set_l_mode_hold(Some(Owner::Spacing));
        let request = MovementProposals { eligible: true, spacing_held: true,
            spacing_requested: true, ..Default::default() };
        let [_, step] = control.movement_intents(request);
        assert_eq!(control.select(true, &[step]), Some(Owner::Spacing));
        assert_eq!(control.current_owner(), None);
        let reaction = intent(owner, owner != Owner::Defense && owner != Owner::Safety);
        let expected = if owner == Owner::OutOfShield { Owner::Spacing } else { owner };
        assert_eq!(control.select(true, &[reaction, step]), Some(expected));
        let [ledge, blocked] = control.movement_intents(MovementProposals {
            auto_guarding: true, ledge_active: true, ..request
        });
        assert!(!blocked.present && !ledge.present);
    }
}

#[test]
fn movement_override_distinguishes_steering_from_c_stick_and_rearms_on_neutral() {
    let mut owner = ActionOwnership::new();
    owner.set_l_mode_hold(Some(Owner::Spacing));
    for (right, pause) in [(0., false), (0.8, true), (-0.7, true), (0., false)] {
        owner.observe_manual(0, [1., 0., right, 0.]);
        assert_eq!(owner.physical_inputs().movement_override(0), pause);
        assert_eq!(owner.status(0).contains("manual input"), pause);
    }
}

#[test]
fn spacing_yields_through_confirmed_dodge_followup_then_resumes() {
    let mut owner = ActionOwnership::new();
    owner.set_l_mode_hold(Some(Owner::Spacing));
    owner.select(true, &[intent(Owner::GrabDodge, true)]);
    assert!(owner.handoff(Owner::GrabDodge, Owner::OptionRead));
    assert_eq!(owner.current_owner(), Some(Owner::OptionRead));
    assert!(!owner.allows(Owner::Spacing));
    owner.release(Owner::OptionRead);
    assert!(owner.allows(Owner::Spacing));
}

#[test]
fn spacing_yields_to_reactions_while_dedicated_ledge_playback_reserves_offense() {
    use Owner::*;
    for mode in [Spacing, Ledge] {
        let mut control = ActionOwnership::new();
        control.set_l_mode_hold(Some(mode));
        control.set_shielding(true);
        for owner in [GrabDodge, Defense, Safety] { assert!(control.allows(owner)); }
        for owner in [AutoReact, OptionRead, OutOfShield, Trip, Fair] {
            assert_eq!(control.allows(owner), mode == Spacing);
            assert_eq!(control.select(true, &[intent(owner, true)]), (mode == Spacing).then_some(owner));
            control.release(owner);
        }
        control.set_l_mode_hold(None);
        assert!(control.allows(AutoReact));
    }
}

#[test]
fn committed_ledge_mode_survives_release_and_competing_holds_until_completion() {
    use kirby_assist_core::assistance::controller::mode_rules::HeldModes;
    let modes = HeldModes::resolve_controller(true, false,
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
    let released = HeldModes::resolve_controller(false, false, false, false, false, false);
    assert!(!released.ledge_active);
    ownership.set_l_mode_hold(released.l_owner);
    ownership.set_automatic_suspended(released.automatic_suspended);
    assert_eq!(ownership.select(true, &[intent(Owner::AutoReact, true)]), Some(Owner::AutoReact));
}

#[test]
fn every_subset_of_fresh_actions_has_the_same_winner_in_both_orders() {
    use Owner::*;
    // Exercise all 16,384 subsets with an incoming attack and with just
    // a shield tail. The expected order is independent of production ranks.
    for incoming in [false, true] {
        let mut order = [Safety, GrabDodge, Counter, Defense, OutOfShield, OptionRead, AutoReact,
            Trip, Fair, Trump, Ledge, Spacing, Turbo, Posture];
        if !incoming { order[3..=8].rotate_left(1); }
        assert_eq!(order.len(), Owner::ALL.len());
        assert!(Owner::ALL.iter().all(|owner| order.contains(owner)));
        for subset in 0u16..1 << order.len() {
            let mut inputs = Owner::ALL.map(|owner| Intent::passive(owner, false));
            let mut mask = 0u16;
            for (index, input) in inputs.iter_mut().enumerate() {
                if subset & (1 << index) == 0 { continue; }
                input.present = true;
                input.committed = !matches!(input.owner, Safety | Defense | Counter | Turbo | Posture);
                mask |= 1 << input.owner as u8;
            }
            let expected = order.iter().copied().find(|&owner| mask & (1 << owner as u8) != 0);
            for _ in 0..2 {
                let mut control = ActionOwnership::new();
                control.set_guard_threat(incoming);
                control.set_counter_watch(true);
                let (winner, admitted) = control.select_with_mask(true, &inputs);
                assert_eq!(admitted, mask);
                assert_eq!(winner, expected, "incoming={incoming}, mask={mask:#06x}");
                assert_eq!(control.current_owner(), winner.filter(|&owner|
                    inputs.iter().any(|i| i.owner == owner && i.committed)));
                inputs.reverse();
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
        control.acknowledge_action(other);
        control.set_guard_threat(true);
        assert_eq!(control.select(true, &[shield, punish]), Some(other));
        assert_eq!(control.select(true, &[shield, punish, intent(Owner::Safety, false)]), Some(other));
        assert_eq!(control.select(true, &[shield, intent(Owner::Safety, false)]), Some(Owner::Safety));
        assert_eq!(control.current_owner(), None);
    }
}

#[test]
fn grab_wait_blocks_new_inputs() {
    let mut control = ActionOwnership::new();
    control.set_l_mode_hold(Some(Owner::Spacing));
    control.set_grab_wait(true);
    for owner in Owner::ALL {
        assert_eq!(control.allows(owner), matches!(owner, Owner::Safety | Owner::Defense), "{owner:?}");
    }
    control.set_grab_wait(false);
    assert!(control.allows(Owner::AutoReact));
    assert_eq!(control.select(true, &[intent(Owner::Spacing, true), intent(Owner::AutoReact, true)]),
        Some(Owner::AutoReact));
}

#[test]
fn passive_shield_tail_yields_but_a_real_shield_response_wins() {
    let tail = intent(Owner::OutOfShield, false);
    for owner in [Owner::AutoReact, Owner::OptionRead] {
        let response = intent(owner, true);
        for pair in [[tail, response], [response, tail]] {
            let mut control = ActionOwnership::new();
            assert_eq!(control.select(true, &pair), Some(owner));
            assert_eq!(control.select(true, &pair), Some(owner));
            let grab = intent(Owner::OutOfShield, true);
            let expected = Owner::OutOfShield;
            assert_eq!(control.select(true, &[response, grab]), Some(expected));
        }
    }
}
