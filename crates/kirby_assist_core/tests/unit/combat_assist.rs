// Regression cases for damage-hitstop SDI.
use super::*;
use crate::assistance::survival::auto_di::BlastZone;

fn sample(sdi: &mut SdiState, ctx: SdiContext, previous: [f32; 2]) -> Option<[f32; 2]> {
    let bounds = BlastZone { left: -200., right: 200., bottom: -120., top: 180. };
    sdi.sample_exclusive_with_previous(true, ctx, Some(([0.; 2], bounds)), previous)
}

#[test]
fn sdi_accepts_high_damage_but_releases_on_invalid_damage() {
    let ctx = SdiContext {
        object: 1,
        damage_stop: true,
        damage_percent: 60.0,
        remaining: 8,
        outward: -1.0,
        input_delay: 0.0,
    };
    for damage_percent in [60.01, 100., 999.] {
        let high = SdiContext { damage_percent, ..ctx };
        let mut sdi = SdiState::default();
        assert_eq!(sdi.sample_exclusive(true, high), Some([-1., 0.]));
        assert_eq!(sdi.sample_exclusive(true, SdiContext { remaining: 3, ..high }), None);
    }
    for damage_percent in [f32::NAN, f32::INFINITY, -1.0] {
        let mut sdi = SdiState::default();
        assert_eq!(sdi.sample_exclusive(true, ctx), Some([-1., 0.]));
        let blocked = SdiContext {
            damage_percent,
            ..ctx
        };
        assert_eq!(sdi.sample_exclusive(true, blocked), None);
        assert_eq!(
            sdi.sample_exclusive_with_previous(true, blocked, None, [1., 0.]),
            None
        );
        assert_eq!(sdi.sample_exclusive(true, ctx), Some([-1., 0.]));
        assert_eq!(
            sdi.sample_exclusive(
                true,
                SdiContext {
                    remaining: 7,
                    ..ctx
                }
            ),
            Some([0.; 2])
        );
        assert_eq!(sdi.sample_exclusive(true, blocked), None);
        assert_eq!(sdi.sample_exclusive(true, ctx), Some([-1., 0.]));
    }
}

#[test]
fn sdi_repeats_one_flick_until_hitstop_advances_then_releases() {
    let mut sdi = SdiState::default();
    let ctx = SdiContext {
        object: 1, damage_stop: true, damage_percent: 0., remaining: 8, outward: 1., input_delay: 0.,
    };
    for _ in 0..30 {
        assert_eq!(sample(&mut sdi, ctx, [0.; 2]), Some([1., 0.]));
    }
    let next = SdiContext { remaining: 7, ..ctx };
    assert_eq!(sample(&mut sdi, next, [1., 0.]), Some([0.; 2]));
    assert_eq!(sample(&mut sdi, SdiContext { damage_stop: false, ..next }, [1., 0.]), None);
}

#[test]
fn sdi_uses_shared_stick_overlay_without_changing_buttons_and_restores_physical_input() {
    use crate::manual_controls::{ManualOverlay, TurboOutput};
    use crate::shared::native_input::{ButtonTrace, MAPPER_ZR};
    let mut overlay = ManualOverlay::default();
    let mut sdi = SdiState::default();
    let human = ButtonTrace {
        held: MAPPER_ZR,
        previous: MAPPER_ZR,
        ..ButtonTrace::default()
    };
    let context = SdiContext {
        object: 1,
        damage_stop: true,
        damage_percent: 0.0,
        remaining: 8,
        outward: -1.0,
        input_delay: 0.0,
    };
    let stick = sdi.sample_exclusive(true, context);
    let mapped = overlay.apply_controls(human, [0.0; 2], TurboOutput { stick }, 0, 0, 0);
    assert_eq!(mapped.stick, [-1.0, 0.0]);
    assert_eq!(mapped.buttons.held & MAPPER_ZR, MAPPER_ZR);
    let physical = [0.3, -0.4];
    let stick = sample(
        &mut sdi,
        SdiContext {
            damage_stop: false,
            ..context
        },
        physical,
    );
    let restored = overlay.apply_controls(human, physical, TurboOutput { stick }, 0, 0, 0);
    assert_eq!(restored.stick, physical);
    assert_eq!(restored.buttons.held & MAPPER_ZR, MAPPER_ZR);
}
#[test]
fn sdi_stops_early_enough_for_known_delayed_inputs_to_clear_hitstop() {
    let mut sdi = SdiState::default();
    let ctx = SdiContext {
        object: 1,
        damage_stop: true,
        damage_percent: 0.0,
        remaining: 8,
        outward: -1.0,
        input_delay: 5.0,
    };
    assert_eq!(sdi.sample_exclusive(true, ctx), Some([-1.0, 0.0]));
    assert_eq!(
        sample(
            &mut sdi,
            SdiContext {
                remaining: 5,
                ..ctx
            },
            [0.0; 2]
        ),
        None
    );
}

#[test]
fn sdi_releases_a_preheld_stick_once_before_a_flick() {
    let ctx = SdiContext {
        object: 1, damage_stop: true, damage_percent: 0., remaining: 8, outward: 1., input_delay: 0.,
    };
    for previous in [[-1., 0.], [1., 0.], [0., 0.3]] {
        let mut sdi = SdiState::default();
        assert_eq!(sample(&mut sdi, ctx, previous), Some([0.; 2]));
        assert_eq!(sample(&mut sdi, ctx, [0.; 2]), Some([0.; 2]));
        assert_eq!(sample(&mut sdi, SdiContext { remaining: 7, ..ctx }, [0.; 2]), Some([1., 0.]));
    }
}

#[test]
fn sdi_does_not_guess_a_direction_when_attacker_or_previous_stick_is_unknown() {
    let ctx = SdiContext {
        object: 1, damage_stop: true, damage_percent: 0., remaining: 8, input_delay: 0., outward: 0.,
    };
    let mut sdi = SdiState::default();
    assert_eq!(sample(&mut sdi, ctx, [0.; 2]), None);
    assert_eq!(sample(&mut sdi, ctx, [0.8, 0.]), None);
    assert_eq!(sample(&mut sdi, SdiContext { outward: 1., ..ctx }, [f32::NAN, 0.]), None);
}
