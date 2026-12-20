use kirby_assist_core as core_api;
#[path = "unit/mapper_model.rs"]
mod mapper_model;
use mapper_model::{mapped_automatic_actions, mapped_short_hop, mapped_literal_buttons};
use kirby_assist_core::shared::native_input::MAPPER_R;
use kirby_assist_core::shared::native_input::MAPPER_X;
use kirby_assist_core::shared::native_input::MAPPED_ATTACK;
use kirby_assist_core::shared::native_input::MAPPED_JUMP;
use kirby_assist_core::shared::native_input::MAPPED_ATTACK_RAW;
use kirby_assist_core::shared::native_input::MAPPED_CATCH;
use kirby_assist_core::shared::native_input::MAPPED_JUMP_MINI;

#[test]
fn configured_short_hop_marks_only_an_existing_jump() {
    assert_eq!(
        mapped_short_hop(MAPPED_JUMP, true),
        MAPPED_JUMP | MAPPED_JUMP_MINI
    );
    assert_eq!(mapped_short_hop(MAPPED_JUMP, false), MAPPED_JUMP);
    assert_eq!(mapped_short_hop(0, true), 0);
    assert_eq!(mapped_short_hop(MAPPED_ATTACK, true), MAPPED_ATTACK);
}

#[test]
fn explicit_sequence_jump_survives_a_one_frame_native_pulse() {
    let jump = mapped_automatic_actions(0, MAPPER_X);
    assert_eq!(jump, MAPPED_JUMP);
    assert_eq!(mapped_short_hop(jump, true), MAPPED_JUMP | MAPPED_JUMP_MINI);
    assert_eq!(mapped_short_hop(jump, false), MAPPED_JUMP);
}

#[test]
fn controller_and_tap_jump_packets_preserve_short_hop_and_release_metadata() {
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    use kirby_assist_core::policies::ledge_trap::InputTimeline;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::config::settings::AssistSettings;
    for (actions, short) in [
        ("input:x:0:0:1,wait:2", true),
        ("controller_input:x:0:0:0:0:1,wait:2", true),
        ("controller_input:x:0:0:0:0:4,wait:2", false),
        ("controller_input:x+a:0:0:0:0:4,wait:2", true),
        ("tap:x:0:0:1:2:3", true),
        ("tap:x:0:0:2:2:4", false),
    ] {
        let catalog = Catalog::parse(&format!("[bowser.roll.test]\nstart_delay=0\nactions={actions}\n")).unwrap();
        let mut tape = InputTimeline::new(catalog.entries()[0].sequence, Default::default());
        let c = GameplayContext { gameplay: true, held: true, can_act: true,
            situation: situation::GROUND, status: status::WAIT, facing: 1.,
            motion_kind: 1, motion_rate: 1., ..Default::default() };
        let out = tape.sample(AssistSettings::default(), c, None, None, 0.);
        assert_eq!(out.native_short_hop, short, "{actions}");
        let mapped = mapped_automatic_actions(0, out.requested);
        assert_ne!(mapped & MAPPED_JUMP, 0, "{actions}");
        assert_eq!(mapped_short_hop(mapped, out.native_short_hop) & MAPPED_JUMP_MINI != 0, short);
        let release = tape.sample(AssistSettings::default(), GameplayContext { motion_frame: 4., ..c }, None, None, 0.);
        assert!(!release.native_short_hop, "{actions}");
    }
}

#[test]
fn full_hop_does_not_inherit_native_mini_from_paired_buttons_or_history() {
    use kirby_assist_core::shared::native_input::MAPPER_Y;
    use kirby_assist_core::shared::native_input::MAPPER_ZL;
    // Y is a grab alias, so it must clear stale jump flags.
    assert_eq!(mapped_automatic_actions(MAPPED_JUMP | MAPPED_JUMP_MINI, MAPPER_Y), 0);
    for requested in [MAPPER_X, MAPPER_ZL, MAPPER_X | MAPPER_ZL] {
        let jump = mapped_automatic_actions(MAPPED_JUMP | MAPPED_JUMP_MINI, requested);
        assert_eq!(mapped_short_hop(jump, false), MAPPED_JUMP);
        assert_eq!(mapped_short_hop(jump, true), MAPPED_JUMP | MAPPED_JUMP_MINI);
        assert_eq!(mapped_automatic_actions(jump, 0), 0);
    }
}

#[test]
fn partial_owner_release_cannot_be_repressed_by_a_competing_request() {
    use kirby_assist_core::shared::native_input::selected_requests;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    assert_eq!(selected_requests(MAPPER_X, 0, MAPPER_X | MAPPER_B), MAPPER_B);
    assert_eq!(selected_requests(MAPPER_X, MAPPER_X, MAPPER_B), MAPPER_X | MAPPER_B);
    assert_eq!(selected_requests(MAPPER_ZR, 0, MAPPER_ZR), 0);
}

#[test]
fn consumed_vertical_stick_directions_stay_out_of_raw_mapper_history() {
    use kirby_assist_core::manual_controls::ManualOverlay;
    use kirby_assist_core::manual_controls::TurboOutput;
    use kirby_assist_core::shared::native_input::ButtonTrace;
    use kirby_assist_core::shared::native_input::MAPPER_LEFT_STICK_DOWN;
    use kirby_assist_core::shared::native_input::MAPPER_LEFT_STICK_UP;
    for (y, direction) in [(1., MAPPER_LEFT_STICK_UP), (-1., MAPPER_LEFT_STICK_DOWN)] {
        let human = ButtonTrace { held: direction, previous: direction, ..Default::default() };
        let frame = ManualOverlay::default().apply_controls(
            human, [0., y], TurboOutput { stick: Some([0., y]) }, direction, 0, 0,
        );
        assert_eq!(frame.stick, [0., y]);
        assert_eq!(frame.buttons.held & direction, 0);
        assert_eq!(frame.buttons.previous & direction, 0);
        assert_eq!(frame.buttons.pressed & direction, 0);
        assert_eq!(frame.buttons.released & direction, 0);
    }
}

#[test]
fn explicit_grab_clears_stale_attack_bits() {
    let stale = MAPPED_ATTACK | MAPPED_ATTACK_RAW;
    assert_eq!(
        mapped_literal_buttons(stale, MAPPER_R),
        MAPPED_CATCH | kirby_assist_core::shared::native_input::MAPPED_GUARD
    );
}

#[allow(dead_code)] // This replay samples the queue every frame, including gaps.
#[path = "support/delay.rs"]
mod delay;

#[test]
fn queued_button_tapes_preserve_short_and_full_hop_edges() {
    use kirby_assist_core::config::settings::AssistSettings;
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::policies::ledge_trap::InputTimeline;
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    use std::collections::VecDeque;

    for (duration, short) in [(1u8, true), (4, false)] {
        let text = format!("[bowser.roll.replay]\nstart_delay=20\nactions=controller_input:x:0:0:0:0:{duration},wait:2");
        let seq = Catalog::parse(&text).unwrap().entries()[0].sequence;
        for link in delay::links() {
            let mut tape = InputTimeline::new(seq, Default::default());
            let mut queue = VecDeque::from(vec![0; usize::from(link.delay)]);
            // Strict tapes must cancel if the press deadline went unobserved.
            // A missed release can only be delivered on the next actual poll.
            let press = 20 - link.delay;
            let missed = link.poll_count(press) == 0;
            let release = (press + duration..=26)
                .find(|&n| link.poll_count(n) != 0)
                .unwrap();
            let mut last = 0;
            for frame in 0..=26 {
                // A missed read holds the previous report. A stall can sample
                // it repeatedly, but the queue advances once per native step.
                for _ in 0..link.poll_count(frame) {
                    let ctx = GameplayContext {
                        gameplay: true,
                        held: true,
                        can_act: true,
                        facing: 1.,
                        situation: situation::GROUND,
                        status: status::WAIT,
                        motion_kind: 1,
                        motion_rate: 1.,
                        motion_frame: frame.into(),
                        sequence_input_delay: link.delay.into(),
                        ..Default::default()
                    };
                    let out = tape.sample(AssistSettings::default(), ctx, None, None, 0.);
                    last = mapped_short_hop(
                        mapped_automatic_actions(0, out.requested),
                        out.native_short_hop,
                    );
                }
                queue.push_back(last);
                let delivered = queue.pop_front().unwrap();
                let active = !missed && (20..release + link.delay).contains(&frame);
                assert_eq!(
                    delivered & MAPPED_JUMP != 0,
                    active,
                    "{link:?} frame {frame}"
                );
                assert_eq!(delivered & MAPPED_JUMP_MINI != 0, active && short);
            }
            if missed {
                assert_eq!(tape.completion_reason(), Some("native_clock_gap"));
            }
        }
    }
}
