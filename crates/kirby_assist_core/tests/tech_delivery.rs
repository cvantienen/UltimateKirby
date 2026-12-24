use kirby_assist_core::fighters::native_states::{situation, status};
use kirby_assist_core::assistance::survival::tech_input::native_contact_due;
use kirby_assist_core as core_api;
#[path = "unit/mapper_model.rs"]
mod mapper_model;
use mapper_model::{mapped_guard};
use kirby_assist_core::assistance::controller::action_owner::{Owner, exclusive_output, safety_output_with_deadline};
use kirby_assist_core::shared::native_input::{MAPPED_GUARD, MAPPER_ZR};
use kirby_assist_core::assistance::survival::tech_input::{TechContext, TechInput, TechOutput};
fn context() -> TechContext {
    TechContext {
        object: 1,
        status: kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
        motion: 1,
        frame: 0.,
        rate: 1.,
        stopped: false,
        remaining_stop: 0,
        contact_in: Some(1.),
        input_delay: 0.,
        previous_guard: false,
        prepare_guard: true,
    }
}
fn sample(input: &mut TechInput, c: TechContext, native_guard: bool) -> TechOutput {
    input.sample_with_native_delivery(true, true, 28, c, None, 12, native_guard)
}
#[test]
fn native_held_guard_must_release_even_when_the_last_mapped_packet_was_neutral() {
    let mut input = TechInput::default();
    let c = context();
    for _ in 0..12 {
        assert_eq!(
            sample(&mut input, c, true),
            TechOutput {
                press: false,
                owns_guard: true
            }
        );
    }
    assert!(sample(&mut input, c, false).press);
    assert_eq!(input.cooldown_remaining(), 0.);
}
#[test]
fn mapped_press_and_consumed_guard_release_remain_neutral_and_owned() {
    let mut input = TechInput::default();
    let c = context();
    let first = sample(&mut input, c, false);
    assert!(first.press);
    input.mapped_press();
    for _ in 0..40 {
        let held = sample(&mut input, c, false);
        assert!(held.press && held.owns_guard);
        assert!(input.urgent_press());
        let (packet, ack) = safety_output_with_deadline(
            held,
            None,
            Some([-1., 0.]),
            Some([1., 0.]),
            input.urgent_press(),
        );
        let packet = exclusive_output(Some(Owner::Safety), true, packet);
        assert_eq!(packet.requested, MAPPER_ZR);
        assert_eq!(packet.stick, Some([0.; 2]));
        assert_eq!(mapped_guard(0, ack.unwrap()) & MAPPED_GUARD, MAPPED_GUARD);
        input.mapped_press(); // Repeated output is not a second fresh edge.
        assert_eq!(input.cooldown_remaining(), 28.);
    }
    let release = sample(&mut input, c, true);
    assert!(!release.press);
    assert!(!input.urgent_press());
    let (packet, ack) = safety_output_with_deadline(
        release,
        None,
        Some([-1., 0.]),
        Some([1., 0.]),
        input.urgent_press(),
    );
    assert_eq!(packet.requested, 0);
    assert_eq!(packet.stick, Some([0.; 2]));
    assert_eq!(ack, Some(release));
}
#[test]
fn an_unconsumed_mapped_press_expires_on_native_progress_instead_of_mapper_poll_count() {
    let mut input = TechInput::default();
    let c = context();
    assert!(sample(&mut input, c, false).press);
    input.mapped_press();
    for frame in 0..4 {
        for _ in 0..30 {
            assert!(
                sample(
                    &mut input,
                    TechContext {
                        frame: frame as f32,
                        ..c
                    },
                    false
                )
                .press
            );
        }
    }
    let expired = sample(&mut input, TechContext { frame: 4., ..c }, false);
    assert!(!expired.press);
    assert!(!input.urgent_press());
    assert_eq!(input.cooldown_remaining(), 24.);
}
#[test]
fn a_deadline_displaces_di_and_keeps_tech_release_neutral() {
    let mut input = TechInput::default();
    let c = context();
    for (contact, urgent) in [(7., false), (3.25, true)] {
        let out = sample(
            &mut input,
            TechContext {
                stopped: true,
                remaining_stop: 2,
                contact_in: Some(contact),
                ..c
            },
            false,
        );
        assert!(out.press);
        assert_eq!(input.urgent_press(), urgent);
        let (packet, ack) =
            safety_output_with_deadline(out, None, Some([-1., 0.]), Some([1., 0.]), urgent);
        if urgent {
            assert_eq!(packet.requested, MAPPER_ZR);
            assert_eq!(packet.stick, Some([0.; 2]));
            assert_eq!(ack, Some(out));
        } else {
            assert_eq!(packet.requested, 0);
            assert_eq!(packet.stick, Some([-1., 0.]));
            assert_eq!(ack, None);
        }
    }
    let (packet, ack) = safety_output_with_deadline(
        TechOutput {
            press: false,
            owns_guard: true,
        },
        None,
        Some([-1., 0.]),
        Some([1., 0.]),
        true,
    );
    assert_eq!(packet.requested, 0);
    assert_eq!(packet.stick, Some([0.; 2]));
    assert_eq!(
        ack,
        Some(TechOutput {
            press: false,
            owns_guard: true,
        })
    );
}
#[test]
fn additive_tech_release_does_not_displace_di_or_own_guard() {
    let (packet, ack) = safety_output_with_deadline(
        TechOutput { press: false, owns_guard: false },
        None,
        Some([-1., 0.]),
        Some([1., 0.]),
        true,
    );
    assert_eq!(packet.requested, 0);
    assert_eq!(packet.stick, Some([-1., 0.]));
    assert_eq!(ack, None);
}

#[test]
fn no_contact_recovery_disable_and_cancel_invalidate_the_delivery_receipt() {
    let c = context();
    for next in [
        TechContext {
            contact_in: None,
            ..c
        },
        TechContext {
            status: kirby_assist_core::fighters::native_states::status::FALL,
            ..c
        },
        TechContext {
            prepare_guard: false,
            contact_in: None,
            ..c
        },
    ] {
        let mut input = TechInput::default();
        assert!(sample(&mut input, c, false).press);
        input.mapped_press();
        let out = sample(&mut input, next, false);
        assert!(!out.press && !out.owns_guard);
        assert!(
            !sample(&mut input, c, false).press,
            "old request must not resume after a cancellation"
        );
    }
    let mut input = TechInput::default();
    sample(&mut input, c, false);
    input.mapped_press();
    input.cancel_request();
    assert!(!input.urgent_press());
    assert!(!sample(&mut input, c, false).press);
    assert_eq!(input.cooldown_remaining(), 28.);
    let mut input = TechInput::default();
    sample(&mut input, c, false);
    input.mapped_press();
    assert_eq!(
        input.sample_with_native_delivery(false, true, 28, c, None, 12, false),
        TechOutput::default()
    );
    assert!(!sample(&mut input, c, false).press);
}
#[test]
fn confirmed_native_guard_prevents_replayed_edges_across_frozen_poses_and_hitlag_exit() {
    let mut input = TechInput::default();
    let c = TechContext {
        stopped: true,
        remaining_stop: 0,
        motion: kirby_assist_core::shared::timing::NO_MOTION_KIND,
        frame: f32::NAN,
        rate: 0.,
        ..context()
    };
    assert!(sample(&mut input, c, false).press);
    input.mapped_press();
    for _ in 0..30 {
        assert!(sample(&mut input, c, false).press);
    }
    assert!(!sample(&mut input, c, true).press);
    let flight = TechContext {
        motion: 2,
        frame: 0.,
        rate: 1.,
        stopped: false,
        ..context()
    };
    assert!(!sample(&mut input, flight, true).press);
    assert!(!sample(&mut input, flight, false).press);
}
#[test]
fn capture_mash_remains_exclusive_even_at_an_imminent_tech_deadline() {
    let (packet, ack) = safety_output_with_deadline(
        TechOutput {
            press: true,
            owns_guard: true,
        },
        Some([0., 1.]),
        Some([-1., 0.]),
        Some([1., 0.]),
        true,
    );
    assert_eq!(packet.requested, 0);
    assert_eq!(packet.stick, Some([0., 1.]));
    assert_eq!(ack, None);
}
#[test]
fn an_unconsumed_tech_receipt_survives_a_di_only_arbitration_poll() {
    let c = context();
    let mut input = TechInput::default();
    assert!(sample(&mut input, c, false).press);
    input.mapped_press();

    let output = sample(&mut input, c, false);
    let (packet, acknowledgement) =
        safety_output_with_deadline(output, None, Some([-1., 0.]), None, false);
    assert_eq!(packet.requested, 0);
    assert_eq!(acknowledgement, None);
    assert!(sample(&mut input, c, false).press);
    assert_eq!(input.cooldown_remaining(), 28.);

    // Losing this poll is not native cancellation. Erasing the receipt instead
    // strands the already-started lockout before the engine consumes Guard.
    input.cancel_request();
    let cancelled = sample(&mut input, c, false);
    assert!(!cancelled.press);
    assert!(cancelled.owns_guard);
    assert_eq!(input.cooldown_remaining(), 28.);
}

#[test]
fn missing_reaction_clock_does_not_spend_an_unconsumed_tech_receipt() {
    let mut input = TechInput::default();
    let poll = |input: &mut TechInput, remaining| {
        input.sample_with_native_delivery(true, true, 28, context(), remaining, 12, false)
    };
    assert!(poll(&mut input, Some(12.)).press);
    input.mapped_press();
    for remaining in [None, Some(12.), None, Some(12.), Some(f32::NAN), Some(12.)] {
        assert!(poll(&mut input, remaining).press);
    }
    for frame in 1..=4 {
        assert_eq!(sample(&mut input, TechContext { frame: frame as f32, ..context() }, false).press,
            frame < 4);
    }
}

#[test]
fn lockout_is_synchronized_to_native_consumption_even_after_a_delayed_mapper_edge() {
    let mut input = TechInput::default();
    let c = context();
    sample(&mut input, c, false);
    input.mapped_press();
    assert!(sample(&mut input, TechContext { frame: 1., ..c }, false).press);
    assert_eq!(input.cooldown_remaining(), 27.);
    assert!(!sample(&mut input, TechContext { frame: 2., ..c }, true).press);
    assert_eq!(
        input.cooldown_remaining(),
        28.,
        "native consumption starts the real input interval"
    );
    sample(&mut input, TechContext { frame: 3., ..c }, false);
    assert_eq!(input.cooldown_remaining(), 27.);
}

#[test]
fn replay_invalid_delay_cancels_tech_without_erasing_a_mapped_lockout() {
    let mut input = TechInput::default();
    let mut c = context();
    assert!(sample(&mut input, c, false).press);
    input.mapped_press();
    for delay in [f32::NAN, -1., 121.] {
        c.input_delay = delay;
        assert_eq!(sample(&mut input, c, false), TechOutput::default());
        assert!(input.cooldown_remaining() > 0.);
    }
}

#[test]
fn invalid_situations_cannot_trigger_surface_contacts() {
    for status in [status::STOP_WALL, status::STOP_CEIL] {
        for situation in [-1, situation::CLIFF] {
            assert!(!native_contact_due(status, situation, false, true, true, true));
        }
    }
}

#[test]
fn native_surface_contact_can_trigger_without_a_ray_forecast() {
    for (status, situation, stopped, floor, wall, ceiling, expected) in [
        (status::DAMAGE_FLY, situation::GROUND, false, true, false, false, true),
        (status::STOP_WALL, situation::AIR, false, false, true, false, true),
        (status::STOP_CEIL, situation::AIR, false, false, false, true, true),
        (status::DAMAGE_FLY, situation::AIR, false, true, false, false, false),
        (status::DAMAGE_FLY, situation::GROUND, true, true, false, false, false),
        (status::STOP_WALL, situation::AIR, false, false, false, false, false),
    ] {
        assert_eq!(native_contact_due(status, situation, stopped, floor, wall, ceiling), expected,
            "status={status} situation={situation} stopped={stopped}");
    }
}

#[test]
fn live_scheduler_releases_held_guard_and_stops_on_native_success() {
    let mut input = TechInput::default();
    let mut ctx = TechContext {
        object: 1, status: status::DAMAGE_FLY, motion: 1, frame: 2., rate: 1.,
        stopped: false, remaining_stop: 0, contact_in: Some(1.), input_delay: 1.,
        previous_guard: true, prepare_guard: true,
    };
    let mut sample = |c| input.sample_with_native_delivery(true, true, 40, c, None, 12, false);
    assert_eq!(sample(ctx), TechOutput { press: false, owns_guard: true });
    ctx.previous_guard = false;
    assert!(sample(ctx).press);
    assert!(sample(ctx).press);
    for success in [status::PASSIVE, status::PASSIVE_FB, status::PASSIVE_WALL,
        status::PASSIVE_WALL_JUMP, status::PASSIVE_CEIL] {
        assert_eq!(sample(TechContext {status: success, ..ctx}), TechOutput::default());
    }
}

#[test]
fn release_phase_keeps_full_neutral_ownership_instead_of_di() {
    let release = TechOutput {
        press: false,
        owns_guard: true,
    };
    let (packet, applied) =
        safety_output_with_deadline(release, None, Some([0.5, 1.0]), None, false);
    assert_eq!(applied, Some(release));
    assert_eq!(packet.stick, Some([0.; 2]));
    assert_eq!(packet.requested, 0);
}
