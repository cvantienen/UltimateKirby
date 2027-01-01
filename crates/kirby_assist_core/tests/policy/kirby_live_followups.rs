use kirby_assist_core::fighters::kirby as followups;

use kirby_assist_core::fighters::fighter_kinds;

use kirby_assist_core::shared::observations::gameplay::ControllerOutput;

use kirby_assist_core::fighters::kirby::FairContext;

use kirby_assist_core::fighters::kirby::TripContext;

use kirby_assist_core::fighters::kirby::{TripTarget, trip_hit_confirmed};

use kirby_assist_core::fighters::native_states::situation;

use kirby_assist_core::fighters::native_states::status;

use kirby_assist_core::shared::timing::motion_hash;

use kirby_assist_core::shared::timing::MOTION_ATTACK_AIR_F;

#[test]
fn trip_hit_corroboration_requires_a_fresh_hit_and_valid_matching_entry() {
    assert!(trip_hit_confirmed(true, 0, || 0));
    assert!(trip_hit_confirmed(true, 7, || 7));
    assert!(!trip_hit_confirmed(true, 2, || 3));
    for (hit, own) in [(false, 0), (true, -1), (true, 8)] {
        assert!(!trip_hit_confirmed(hit, own, || panic!("unneeded attacker read")));
    }
}

#[test]
fn contexts_preserve_fighter_gates_and_only_query_hits_in_the_fair_window() {
    let observation = followups::Observation {
        object: 1,
        kind: fighter_kinds::KIRBY,
        status: status::ATTACK_LW3,
        situation: situation::GROUND,
        motion: 7,
        frame: 2.0,
        rate: 1.0,
        stopped: false,
        facing: -1.0,
    };
    assert!(followups::supports_fair_followup(observation.kind));
    assert!(followups::trip_enabled(false, true, observation.kind));
    assert!(!followups::trip_enabled(true, true, observation.kind));
    assert!(!followups::trip_enabled(false, true, fighter_kinds::YOSHI));
    assert!(followups::trip_watch(true, status::ATTACK_LW3, false));
    assert!(followups::trip_watch(true, status::WAIT, true));
    assert!(!followups::trip_watch(false, status::ATTACK_LW3, true));
    assert!(!followups::watching(&None));
    assert!(!followups::fair_active(&None));
    let trip = followups::trip_context(&observation, true, Default::default());
    assert!(trip.kirby && trip.grounded);
    assert_eq!(
        (trip.object, trip.status, trip.motion, trip.facing),
        (1, status::ATTACK_LW3, 7, -1.0)
    );
    let fair = followups::fair_context(&observation, false, || panic!("hit read outside window"));
    assert!(fair.kirby && fair.grounded && !fair.hit_now);
    assert!(followups::fair_context(&observation, true, || true).hit_now);
}

#[test]
fn fair_hit_window_requires_kirby_enabled_and_matching_motion() {
    for (status, motion) in [
        (status::ATTACK_AIR, MOTION_ATTACK_AIR_F),
        (status::LANDING_ATTACK_AIR, motion_hash("landing_air_f")),
    ] {
        assert!(followups::fair_hit_window(
            false, fighter_kinds::KIRBY, true, status, motion
        ));
        assert!(!followups::fair_hit_window(
            true, fighter_kinds::KIRBY, true, status, motion
        ));
        assert!(!followups::fair_hit_window(
            false, fighter_kinds::YOSHI, true, status, motion
        ));
        assert!(!followups::fair_hit_window(
            false, fighter_kinds::KIRBY, false, status, motion
        ));
        assert!(!followups::fair_hit_window(false, fighter_kinds::KIRBY, true, status, 0));
    }
    assert!(!followups::fair_hit_window(
        false,
        fighter_kinds::KIRBY,
        true,
        status::WAIT,
        MOTION_ATTACK_AIR_F
    ));
}

#[test]
fn disabling_or_disallowing_followups_releases_state_and_inputs() {
    let fair = FairContext {
        object: 1,
        kirby: true,
        status: status::ATTACK_AIR,
        motion: MOTION_ATTACK_AIR_F,
        frame: 10.0,
        rate: 1.0,
        grounded: false,
        stopped: false,
        facing: 1.0,
        hit_now: true,
    };
    let mut fair_state = None;
    followups::fair(&mut fair_state, true, true, fair, -1.0);
    assert!(fair_state.as_ref().unwrap().active());
    assert_eq!(
        followups::fair(&mut fair_state, true, false, fair, -1.0),
        ControllerOutput::default()
    );
    assert!(!fair_state.as_ref().unwrap().active());
    followups::fair(&mut fair_state, true, true, fair, -1.0);
    assert_eq!(
        followups::fair(&mut fair_state, false, true, fair, -1.0),
        ControllerOutput::default()
    );
    assert!(fair_state.is_none());

    let mut targets = kirby_assist_core::fighters::kirby::TripTargets::default();
    targets[0] = Some(TripTarget {
        id: 2,
        status: status::SLIP,
        relative_position: [8.0, 0.0],
        body_half_width: 0.,
        grounded: true,
        hit_confirmed: true,
    });
    let trip = TripContext {
        smash_buffer_open: true,
        object: 1,
        kirby: true,
        status: status::ATTACK_LW3,
        motion: 1,
        frame: 1.0,
        grounded: true,
        facing: 1.0,
        stopped: false,
        targets,
    };
    let mut trip_state = None;
    let mut before = trip;
    before.frame = 0.0;
    before.targets[0].as_mut().unwrap().status = status::WAIT;
    before.targets[0].as_mut().unwrap().hit_confirmed = false;
    assert_eq!(followups::trip(&mut trip_state, true, true, before).owned, 0);
    assert_ne!(followups::trip(&mut trip_state, true, true, trip).owned, 0);
    assert!(trip_state.as_ref().unwrap().watching());
    assert_eq!(
        followups::trip(&mut trip_state, true, false, trip),
        ControllerOutput::default()
    );
    assert!(!trip_state.as_ref().unwrap().watching());
    assert_eq!(followups::trip(&mut trip_state, true, true, trip).owned, 0);
    assert_eq!(
        followups::trip(&mut trip_state, false, true, trip),
        ControllerOutput::default()
    );
    assert!(trip_state.is_none());
}

#[test]
fn replay_rewound_fair_does_not_inherit_an_old_hit() {
    let mut fair = FairContext {
        object: 1, kirby: true, status: status::ATTACK_AIR, motion: MOTION_ATTACK_AIR_F,
        frame: 10., rate: 1., grounded: false, stopped: false, facing: 1., hit_now: true,
    };
    let mut state = None;
    followups::fair(&mut state, true, true, fair, -1.);
    fair.frame = 1.;
    fair.hit_now = false;
    assert_eq!(followups::fair(&mut state, true, true, fair, -1.).owned, 0);
    assert!(!followups::fair_active(&state));
}

#[test]
fn foreign_fighters_cannot_query_or_retain_kirby_followups() {
    let observation = followups::Observation {
        object: 1, kind: fighter_kinds::YOSHI, status: status::ATTACK_AIR,
        situation: situation::AIR, motion: MOTION_ATTACK_AIR_F,
        frame: 10., rate: 1., stopped: false, facing: 1.,
    };
    let fair = followups::fair_context(&observation, true, || panic!("foreign hit query"));
    let trip = followups::trip_context(&observation, true, Default::default());
    assert!(!fair.kirby && !trip.kirby);
    let mut fair_state = Some(Default::default());
    let mut trip_state = Some(Default::default());
    assert_eq!(followups::fair(&mut fair_state, true, true, fair, -1.), ControllerOutput::NONE);
    assert_eq!(followups::trip(&mut trip_state, true, true, trip), ControllerOutput::NONE);
    assert!(fair_state.is_none() && trip_state.is_none());
    let mut runtime = followups::Runtime::new();
    runtime.fair_output = ControllerOutput { requested: 1, owned: 1, ..ControllerOutput::NONE };
    runtime.trip_output = runtime.fair_output;
    let claimed_fair = FairContext { kirby: true, ..fair };
    let claimed_trip = TripContext { kirby: true, ..trip };
    runtime.sample(followups::FollowupSample {
        kind: fighter_kinds::YOSHI,
        combo_enabled: true,
        fair_enabled: true,
        trip_enabled: true,
        allow_fair: true,
        allow_trip: true,
        fair: claimed_fair,
        velocity_y: -1.,
        trip: claimed_trip,
    });
    assert_eq!(runtime.fair_output, ControllerOutput::NONE);
    assert_eq!(runtime.trip_output, ControllerOutput::NONE);
    assert!(runtime.fair_followup.is_none() && runtime.trip_followup.is_none());
}

#[test]
fn competing_owner_cancels_a_queued_trip_during_stop() {
    use kirby_assist_core::assistance::controller::action_owner::Owner;
    let mut targets = kirby_assist_core::fighters::kirby::TripTargets::default();
    targets[0] = Some(TripTarget {
        id: 2, status: status::WAIT, relative_position: [8., 0.], body_half_width: 0.,
        grounded: true, hit_confirmed: false,
    });
    let mut context = TripContext {
        smash_buffer_open: true,
        object: 1, kirby: true, status: status::ATTACK_LW3, motion: 1,
        frame: 0., grounded: true, facing: 1., stopped: false, targets,
    };
    let mut runtime = followups::Runtime::new();
    runtime.trip_output = followups::trip(&mut runtime.trip_followup, true, true, context);
    context.frame = 1.;
    context.targets[0].as_mut().unwrap().status = status::SLIP;
    context.targets[0].as_mut().unwrap().hit_confirmed = true;
    runtime.trip_output = followups::trip(&mut runtime.trip_followup, true, true, context);
    assert!(followups::watching(&runtime.trip_followup));
    context.stopped = true;
    runtime.trip_output = followups::trip(&mut runtime.trip_followup, true, true, context);
    assert_eq!(runtime.trip_output.requested, 0);
    assert_ne!(runtime.trip_output.owned, 0);
    runtime.cancel_non_owner(Some(Owner::Safety));
    assert!(!followups::watching(&runtime.trip_followup));
    assert_eq!(runtime.trip_output, ControllerOutput::NONE);
}
