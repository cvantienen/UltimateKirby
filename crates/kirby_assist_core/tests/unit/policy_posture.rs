use super::*;
use crate::fighters::native_states::situation;
use crate::fighters::native_states::status;

fn grounded(facing: f32) -> ManualContext {
    ManualContext {
        status: status::WAIT,
        situation: situation::GROUND,
        motion: 0,
        frame: 0.0,
        rate: 1.0,
        stopped: false,
        facing,
    }
}

#[test]
fn hitstop_corrects_tilt_inputs_only_during_grounded_tilt_states() {
    let settings = TiltSettings { down: true, forward: true, up: true };
    for status in [status::WAIT, status::ATTACK_LW3, status::ATTACK_S3, status::ATTACK_HI3] {
        let c = ManualContext { status, stopped: true, ..grounded(1.) };
        for (right, corrected) in [([0., -1.], [-0.5_f32, -0.8]),
            ([1., 0.], [-1., 0.]), ([0., 1.], [-0.2, 0.8])] {
            let expected = (status != status::WAIT).then_some(([corrected[0].clamp(-0.5, 0.5), 0.], corrected));
            assert_eq!(Posture::configured_c_stick(settings, 0, [0.; 2], right, Some(-1.), c), expected);
            assert_eq!(Posture::configured_c_stick(settings, 0, [0.; 2], right, Some(-1.),
                ManualContext { situation: situation::AIR, ..c }), None);
        }
    }
}

#[test]
fn physical_gate_requires_tilt_mapping_and_rejects_new_a_flicks() {
    use crate::shared::native_input::MAPPER_LEFT_STICK_RIGHT;
    let stable = ButtonTrace { held: MAPPER_A | MAPPER_LEFT_STICK_RIGHT,
        previous: MAPPER_LEFT_STICK_RIGHT, pressed: MAPPER_A, released: 0 };
    assert!(Posture::physical_tilt_allowed(false, stable, [0.; 2], grounded(1.)));
    let flick = ButtonTrace { previous: 0, pressed: stable.held, ..stable };
    assert!(!Posture::physical_tilt_allowed(false, flick, [0.; 2], grounded(1.)));
    assert!(Posture::physical_tilt_allowed(false, flick, [0.; 2],
        ManualContext { status: status::ATTACK_S3, ..grounded(1.) }));
    for right in [[1., 0.], [0., 1.], [0., -1.]] {
        assert!(!Posture::physical_tilt_allowed(false, ButtonTrace::default(), right, grounded(1.)));
        assert!(Posture::physical_tilt_allowed(true, ButtonTrace::default(), right, grounded(1.)));
    }
    assert!(!Posture::physical_tilt_allowed(false,
        ButtonTrace { held: MAPPER_RIGHT_STICK_DOWN, ..Default::default() }, [0.; 2], grounded(1.)));
}

#[test]
fn aimed_manual_tilts_use_physical_intent_and_keep_the_requested_attack_direction() {
    use crate::shared::native_input::MAPPER_LEFT_STICK_DOWN;
    let c = grounded(1.);
    let settings = TiltSettings { down: true, forward: true, up: true };
    let attack = ButtonTrace { held: MAPPER_A, pressed: MAPPER_A, ..Default::default() };
    for (left, expected) in [([0., -0.6], [-0.2, -0.6]), ([0.6, 0.], [-0.6, 0.]), ([0., 0.6], [-0.2, 0.6])] {
        let tilt = Posture::aim_tilt(settings, false, attack, left, [0.; 2], Some(-1.), c);
        assert_eq!(tilt, Some(TiltInput { left: expected, right: None }));
    }

    let flick = ButtonTrace {
        held: MAPPER_A | MAPPER_LEFT_STICK_DOWN,
        pressed: MAPPER_A | MAPPER_LEFT_STICK_DOWN,
        ..Default::default()
    };
    let right = [0., -1.];
    assert_eq!(Posture::aim_tilt(settings, false, flick, [0., -0.6], [0.; 2], Some(-1.), c), None);
    assert_eq!(Posture::aim_tilt(settings, false, attack, [0., -1.], [0.; 2], Some(-1.), c), None);
    assert_eq!(Posture::aim_tilt(settings, false, ButtonTrace::default(), [0.; 2], right, Some(-1.), c), None);
    assert_eq!(
        Posture::aim_tilt(settings, true, ButtonTrace::default(), [0.; 2], right, Some(-1.), c),
        Some(TiltInput { left: [-0.5, 0.], right: Some([-0.5, -0.8]) }),
    );
}

#[test]
fn moderate_a_tilts_aim_immediately_without_changing_buttons_or_move_axis() {
    let settings = TiltSettings { down: true, forward: true, up: true };
    for target in [-1., 1.] {
        for (stick, expected) in [([0.6, 0.1], [target * 0.6, 0.1]),
            ([0., 0.6], [target * 0.2, 0.6]), ([0., -0.6], [target * 0.2, -0.6])] {
            let output = Posture::default().sample_configured(true, false, true,
                settings, MAPPER_A, stick, [0.; 2], Some(target), grounded(-target));
            assert_eq!(output.stick, Some(expected));
            assert_eq!((output.requested, output.owned), (0, 0));
            assert_eq!(Posture::configured_a_stick(settings, MAPPER_A, stick, [0.; 2],
                None, grounded(-target)), None);
            assert_eq!(Posture::configured_a_stick(settings, MAPPER_A, stick, [0.; 2],
                Some(target), ManualContext { situation: situation::AIR, ..grounded(-target) }), None);
            assert_eq!(Posture::configured_a_stick(settings, MAPPER_A, stick, [0.; 2],
                Some(target), ManualContext { status: status::ATTACK_S4, ..grounded(-target) }), None);
            assert_eq!(Posture::configured_a_stick(settings, MAPPER_A, stick, [0.; 2],
                Some(target), ManualContext { stopped: true, ..grounded(-target) }), None);
            assert_eq!(Posture::configured_a_stick(settings, MAPPER_A | crate::shared::native_input::MAPPER_B,
                stick, [0.; 2], Some(target), grounded(-target)), None);
        }
    }
}

#[test]
fn confirmed_tilts_allow_full_axis_but_never_change_other_tilt_types() {
    let settings = TiltSettings { down: true, forward: true, up: true };
    for (status, stick, expected) in [(status::ATTACK_S3, [1., 0.], [-1., 0.]),
        (status::ATTACK_HI3, [0., 1.], [-0.2, 1.]),
        (status::ATTACK_LW3, [0., -1.], [-0.2, -1.])] {
        let c = ManualContext { status, stopped: true, ..grounded(1.) };
        assert_eq!(Posture::configured_a_stick(settings, MAPPER_A, stick, [0.; 2], Some(-1.), c), Some(expected));
        assert_eq!(Posture::configured_a_stick(settings, MAPPER_A, [0.; 2], [0.; 2], Some(-1.), c), None);
        assert_eq!(Posture::configured_a_stick(TiltSettings::default(), MAPPER_A, stick, [0.; 2], Some(-1.), c), None);
    }
}

#[test]
fn configured_forward_a_tilt_aims_without_a_smash_flick() {
    let settings = TiltSettings {
        forward: true,
        ..TiltSettings::default()
    };
    let mut posture = Posture::default();
    let output = posture.sample_configured(
        true,
        false,
        true,
        settings,
        MAPPER_A,
        [-1.0, 0.0],
        [0.0; 2],
        Some(1.0),
        grounded(-1.0),
    );
    assert_eq!(output.stick, None);
    assert_eq!(output.requested, 0);
    let reverse = posture.sample_configured(
        true,
        false,
        true,
        settings,
        MAPPER_A,
        [1.0, 0.0],
        [0.0; 2],
        Some(-1.0),
        grounded(1.0),
    );
    assert_eq!(reverse.stick, None);
}

#[test]
fn configured_up_a_tilt_and_down_c_stick_keep_their_attack_directions() {
    let mut posture = Posture::default();
    let up = TiltSettings {
        up: true,
        ..TiltSettings::default()
    };
    for (facing, target, physical) in [
        (1.0, -1.0, [0.0, 1.0]),
        (-1.0, 1.0, [0.4, 0.9]),
        (1.0, 1.0, [0.0, 1.0]),
    ] {
        let output = posture.sample_configured(
            true,
            false,
            true,
            up,
            MAPPER_A,
            physical,
            [0.0; 2],
            Some(target),
            grounded(facing),
        );
        assert_eq!(output.stick, None);
        assert_eq!(output.requested, 0);
    }
    let down = TiltSettings {
        down: true,
        ..TiltSettings::default()
    };
    assert_eq!(
        Posture::configured_c_stick(down, 0, [0.0; 2], [0.0, -1.0], Some(-1.0), grounded(1.0),),
        Some(([-0.5, 0.0], [-0.5, -0.8]))
    );
}

#[test]
fn configured_up_c_stick_never_combines_attack_with_sideways_turn() {
    let settings = TiltSettings {
        up: true,
        ..TiltSettings::default()
    };
    assert_eq!(
        Posture::configured_c_stick(settings, 0, [0.0; 2], [0.0, 1.0], Some(-1.0), grounded(1.0),),
        Some(([-0.2, 0.0], [-0.2, 0.8]))
    );
    assert_eq!(
        Posture::configured_c_stick(settings, 0, [0.0; 2], [0.0, 1.0], Some(1.0), grounded(1.0),),
        Some(([0.2, 0.0], [0.2, 0.8]))
    );
}
