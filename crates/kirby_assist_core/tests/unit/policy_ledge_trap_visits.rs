use super::*;
use crate::policies::ledge_trap::tests::context;
use crate::policies::ledge_trap::tests::enemy;
use crate::policies::ledge_trap::CLIFF_ATTACK;
use crate::policies::ledge_trap::CLIFF_CLIMB;
use crate::policies::ledge_trap::CLIFF_WAIT;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::shared::native_input::MAPPER_A;
use crate::sequence_config::Catalog;
/// Returns the current settings view.
fn settings() -> AssistSettings {
    let c = Catalog::parse("[kirby.neutral.test]\nstart_delay=0\nactions=a:1").unwrap();
    let mut s = AssistSettings {
        enabled: true,
        ..Default::default()
    };
    s.sequence_overrides[PresetSlot::Neutral as usize] = Some(c.entries()[0].sequence);
    s
}
/// Returns the `ctx` result.
fn ctx(frame: f32) -> GameplayContext {
    GameplayContext {
        motion_kind: 123,
        motion_frame: frame,
        ..context()
    }
}
#[test]
fn pending_response_requires_selected_option_and_does_not_consume_visit() {
    let mut visits = LedgeVisits::default();
    let getup = Opponent { previous_status: CLIFF_WAIT, ..enemy(CLIFF_CLIMB, true) };
    assert!(!visits.pending_response(settings(), ctx(0.), enemy(CLIFF_WAIT, true)));
    assert!(visits.pending_response(settings(), ctx(0.), getup));
    assert!(visits.pending_response(settings(), ctx(0.), getup));
    assert!(!visits.pending_response(AssistSettings::default(), ctx(0.), getup));
    let mut trap = LedgeTrap::default();
    trap.sample_with_visits(&mut visits, settings(), 0, ctx(0.), Some(getup));
    assert!(!visits.pending_response(settings(), ctx(0.), getup));
}

/// Regression test for `completed_visit_stays_consumed_after_release_reset_and_sticky_previous_status`.
#[test]
fn completed_visit_stays_consumed_after_release_reset_and_sticky_previous_status() {
    let mut v = LedgeVisits::default();
    v.set_owner(1, 6);
    let mut trap = LedgeTrap::default();
    let getup = Opponent {
        previous_status: CLIFF_WAIT,
        ..enemy(CLIFF_CLIMB, true)
    };
    assert_eq!(
        trap.sample_with_visits(&mut v, settings(), 0, ctx(0.0), Some(getup))
            .requested,
        MAPPER_A
    );
    trap.sample_with_visits(&mut v, settings(), 1, ctx(1.0), Some(getup));
    assert!(trap.complete);
    let standing = Opponent {
        previous_status: CLIFF_CLIMB,
        ..enemy(0, true)
    };
    trap.sample_with_visits(
        &mut v,
        settings(),
        2,
        GameplayContext {
            held: false,
            ..ctx(2.0)
        },
        Some(standing),
    );
    trap = LedgeTrap::default();
    for frame in 3..100 {
        assert_eq!(
            trap.sample_with_visits(&mut v, settings(), frame, ctx(frame as f32), Some(standing))
                .requested,
            0
        );
        trap = LedgeTrap::default(); // Also model another assist taking ownership.
    }
}
/// Regression test for `interrupting_an_active_response_does_not_restart_it_and_new_grab_rearms`.
#[test]
fn interrupting_an_active_response_does_not_restart_it_and_new_grab_rearms() {
    let mut v = LedgeVisits::default();
    let mut t = LedgeTrap::default();
    let getup = Opponent {
        previous_status: CLIFF_WAIT,
        ..enemy(CLIFF_CLIMB, true)
    };
    assert_eq!(
        t.sample_with_visits(&mut v, settings(), 0, ctx(0.0), Some(getup))
            .requested,
        MAPPER_A
    );
    t.sample_with_visits(
        &mut v,
        settings(),
        1,
        GameplayContext {
            held: false,
            ..ctx(1.0)
        },
        Some(getup),
    );
    assert_eq!(
        t.sample_with_visits(&mut v, settings(), 2, ctx(2.0), Some(getup))
            .requested,
        0
    );
    assert!(!t.reserves_response(Some(getup)));
    assert_eq!(t.action_name(), "await_new_ledge_visit");
    let hang = Opponent {
        cliff_position: Some([-10.0, 0.0]),
        ..enemy(CLIFF_WAIT, false)
    };
    t.sample_with_visits(&mut v, settings(), 3, ctx(3.0), Some(hang));
    assert_eq!(
        t.sample_with_visits(&mut v, settings(), 4, ctx(4.0), Some(getup))
            .requested,
        MAPPER_A
    );
}
#[test]
fn completed_getup_regrab_ignores_previous_option_until_a_fresh_option() {
    for hang_status in [super::super::CLIFF_CATCH_MOVE, CLIFF_WAIT] {
        let mut visits = LedgeVisits::default();
        let mut trap = LedgeTrap::default();
        let getup = Opponent {
            previous_status: CLIFF_WAIT,
            ..enemy(CLIFF_CLIMB, true)
        };
        assert_eq!(
            trap.sample_with_visits(&mut visits, settings(), 0, ctx(0.0), Some(getup)).requested,
            MAPPER_A
        );
        trap.sample_with_visits(&mut visits, settings(), 1, ctx(1.0), Some(getup));
        assert!(trap.complete);
        let previous_epoch = visits.visit_epoch();
        let regrab = Opponent {
            previous_status: CLIFF_CLIMB,
            situation: crate::fighters::native_states::situation::AIR,
            cliff_position: Some([5.0, 0.0]),
            ..enemy(hang_status, false)
        };
        for tick in 2..5 {
            let out = trap.sample_with_visits(
                &mut visits, settings(), tick, ctx(tick as f32), Some(regrab),
            );
            assert_eq!(out, ControllerOutput::default());
            assert!(!trap.file_timeline_active());
            assert_eq!(trap.slot, None);
            assert!(!trap.complete);
            assert_eq!(trap.target(), Some(regrab.id));
            assert_eq!(visits.visit_epoch(), previous_epoch + 1);
        }
        assert_eq!(
            trap.sample_with_visits(&mut visits, settings(), 5, ctx(5.0), Some(getup)).requested,
            MAPPER_A
        );
    }
}

#[test]
fn unreadable_status_does_not_rearm_a_claimed_getup() {
    let mut visits = LedgeVisits::default();
    let mut trap = LedgeTrap::default();
    let getup = enemy(CLIFF_CLIMB, true);
    assert_eq!(trap.sample_with_visits(&mut visits, settings(), 0, ctx(0.), Some(getup)).requested, MAPPER_A);
    trap.sample_with_visits(&mut visits, settings(), 1, ctx(1.), Some(getup));
    trap.sample_with_visits(&mut visits, settings(), 2, ctx(2.), Some(enemy(-1, false)));
    assert!(!visits.pending_response(settings(), ctx(3.), getup));
    assert_eq!(trap.sample_with_visits(&mut visits, settings(), 3, ctx(3.), Some(getup)).owned, 0);
}

#[test]
fn observed_hang_preserves_nonhanging_previous_option_catchup() {
    let mut visits = LedgeVisits::default();
    let mut trap = LedgeTrap::default();
    trap.sample_with_visits(
        &mut visits, settings(), 0, ctx(0.0), Some(enemy(CLIFF_WAIT, false)),
    );
    let standing = Opponent {
        previous_status: CLIFF_CLIMB,
        ..enemy(0, true)
    };
    assert_eq!(
        trap.sample_with_visits(&mut visits, settings(), 1, ctx(1.0), Some(standing)).requested,
        MAPPER_A
    );
}

#[test]
fn reliability_preempted_start_delay_is_one_attempt_per_visit() {
    let mut visits = LedgeVisits::default();
    let mut trap = LedgeTrap::default();
    let mut settings = settings();
    settings.sequence_overrides[PresetSlot::Neutral as usize].as_mut().unwrap().start_delay = 5;
    let getup = Opponent { previous_status: CLIFF_WAIT, ..enemy(CLIFF_CLIMB, true) };
    let out = trap.sample_with_visits(&mut visits, settings, 0, ctx(0.), Some(getup));
    assert_eq!(out.requested, 0);
    assert!(trap.file_timeline.is_some());
    trap = LedgeTrap::default();
    for frame in 1..10 {
        assert_eq!(trap.sample_with_visits(&mut visits, settings, frame, ctx(frame as f32), Some(getup)).owned, 0);
        assert!(!trap.file_timeline_active());
    }
    trap.sample_with_visits(&mut visits, settings, 10, ctx(10.), Some(enemy(CLIFF_WAIT, false)));
    trap.sample_with_visits(&mut visits, settings, 11, ctx(11.), Some(getup));
    assert!(trap.file_timeline_active());
}

#[test]
fn first_seen_previous_getup_catches_up_without_observed_hang() {
    let mut v = LedgeVisits::default();
    let mut t = LedgeTrap::default();
    let standing = Opponent {
        previous_status: CLIFF_CLIMB,
        ..enemy(0, true)
    };
    assert_eq!(
        t.sample_with_visits(&mut v, settings(), 0, ctx(0.0), Some(standing))
            .requested,
        MAPPER_A
    );
    assert!(t.file_timeline.is_some());
}
/// Regression test for `ledge_attack_seen_without_its_hang_is_still_a_response_visit`.
#[test]
fn ledge_attack_seen_without_its_hang_is_still_a_response_visit() {
    let c = Catalog::parse("[kirby.attack.test]\nstart_delay=0\nactions=y:1").unwrap();
    let mut s = settings();
    s.sequence_overrides[PresetSlot::Attack as usize] = Some(c.entries()[0].sequence);
    let attack = Opponent {
        previous_status: CLIFF_WAIT,
        ..enemy(CLIFF_ATTACK, true)
    };
    let mut v = LedgeVisits::default();
    let mut t = LedgeTrap::default();
    assert_eq!(
        t.sample_with_visits(&mut v, s, 0, ctx(0.0), Some(attack))
            .requested,
        crate::shared::native_input::MAPPER_Y
    );
    // The same attack continuing, or following its own hang, is one visit.
    let epoch = v.visit_epoch();
    assert!(!v.observe(attack, [0.0; 2]).new_visit);
    assert_eq!(v.visit_epoch(), epoch);
    let mut seen_hang = LedgeVisits::default();
    seen_hang.observe(enemy(CLIFF_WAIT, false), [0.0; 2]);
    let epoch = seen_hang.visit_epoch();
    assert!(!seen_hang.observe(attack, [0.0; 2]).new_visit);
    assert_eq!(seen_hang.visit_epoch(), epoch);
}
/// Regression test for `walking_anchor_only_comes_from_a_real_observed_hang_and_survives_input_release`.
#[test]
fn walking_anchor_only_comes_from_a_real_observed_hang_and_survives_input_release() {
    let mut v = LedgeVisits::default();
    v.set_owner(1, 6);
    let stand = Opponent {
        cliff_position: Some([99.0, 20.0]),
        ..enemy(0, true)
    };
    v.observe(stand, [0.0; 2]);
    assert!(v.walking_ledge().is_none());
    let hang = Opponent {
        cliff_position: Some([0.0; 2]),
        ..enemy(CLIFF_WAIT, false)
    };
    v.observe(hang, [10.0, 0.0]);
    assert_eq!(
        v.walking_ledge(),
        Some(LedgeSpot {
            edge: [0.0; 2],
            inward: 1.0
        })
    );
    v.observe(hang, [-2.0, 0.0]); // Never flip the ledge's inward direction at the boundary.
    assert_eq!(v.walking_ledge().unwrap().inward, 1.0);
    v.observe(enemy(0, true), [10.0, 0.0]);
    assert_eq!(v.walking_ledge().unwrap().edge, [0.0; 2]);
    v.set_owner(1, 6);
    assert!(v.walking_ledge().is_some());
    v.set_owner(4, 5);
    assert!(v.walking_ledge().is_none());
}
#[test]
fn opponent_regrab_does_not_restart_committed_side_special_sequence() {
    let mut visits = LedgeVisits::default();
    let mut trap = LedgeTrap::default();
    let mut settings = settings();
    settings.sequence_overrides[PresetSlot::Neutral as usize] = Some(
        Catalog::parse(
            "[kirby.neutral.test]\nstart_delay=0\nactions=side_special:1,wait:2,side_special:1",
        )
        .unwrap()
        .entries()[0]
            .sequence,
    );
    let getup = enemy(CLIFF_CLIMB, true);
    let statuses = [
        getup,
        enemy(0, true),
        enemy(CLIFF_WAIT, false),
        getup,
        getup,
    ];
    for (tick, opponent) in statuses.into_iter().enumerate() {
        let out = trap.sample_with_visits(
            &mut visits,
            settings,
            tick as i64,
            ctx(tick as f32),
            Some(opponent),
        );
        assert_eq!(
            out.requested,
            if tick == 0 || tick == 3 {
                crate::shared::native_input::MAPPER_B
            } else {
                0
            }
        );
    }
    assert!(trap.complete);
}
/// Regression test for `completed_engine_rearms_for_next_observed_hang_without_releasing_l`.
#[test]
fn completed_engine_rearms_for_next_observed_hang_without_releasing_l() {
    let mut v = LedgeVisits::default();
    let mut t = LedgeTrap::default();
    for base in [0, 10] {
        let hang = enemy(CLIFF_WAIT, false);
        t.sample_with_visits(&mut v, settings(), base, ctx(base as f32), Some(hang));
        let getup = Opponent {
            previous_status: CLIFF_WAIT,
            ..enemy(CLIFF_CLIMB, true)
        };
        assert_eq!(
            t.sample_with_visits(
                &mut v,
                settings(),
                base + 1,
                ctx((base + 1) as f32),
                Some(getup)
            )
            .requested,
            MAPPER_A
        );
        t.sample_with_visits(
            &mut v,
            settings(),
            base + 2,
            ctx((base + 2) as f32),
            Some(getup),
        );
        assert!(t.complete);
    }
}

#[test]
fn missed_hang_after_a_neutral_observation_can_acquire_a_fresh_ledge_drop() {
    let catalog = Catalog::parse("[kirby.drop.test]\nstart_delay=0\nactions=a:1").unwrap();
    let mut settings = settings();
    settings.sequence_overrides[PresetSlot::Drop as usize] = Some(catalog.entries()[0].sequence);
    let mut visits = LedgeVisits::default();
    let mut trap = LedgeTrap::default();
    let standing = enemy(0, true);
    assert_eq!(trap.sample_with_visits(&mut visits, settings, 0, ctx(0.), Some(standing)).owned, 0);
    let drop = Opponent { previous_status: CLIFF_WAIT,
        situation: crate::fighters::native_states::situation::AIR, ..standing };
    assert_eq!(trap.sample_with_visits(&mut visits, settings, 1, ctx(1.), Some(drop)).requested, MAPPER_A);
    trap.sample_with_visits(&mut visits, settings, 2, ctx(2.), Some(drop));
    trap = LedgeTrap::default();
    assert_eq!(trap.sample_with_visits(&mut visits, settings, 3, ctx(3.), Some(drop)).owned, 0);
}

#[test]
fn first_seen_roll_uses_follow_range_and_finishes_once_after_option_changes() {
    use crate::policies::ledge_trap::CLIFF_ESCAPE;
    use crate::shared::native_input::MAPPER_B;
    let catalog = Catalog::parse("[kirby.roll.test]\nstart_delay=0\nactions=a:2,b:1").unwrap();
    let mut settings = settings();


    settings.sequence_overrides[PresetSlot::Roll as usize] = Some(catalog.entries()[0].sequence);
    let rolled = Opponent { previous_status: CLIFF_ESCAPE, position: [20., 0.],
        ..enemy(0, true) };
    let mut visits = LedgeVisits::default();
    let mut trap = LedgeTrap::default();
    assert_eq!(trap.sample_with_visits(&mut visits, settings, 0, ctx(0.), Some(rolled)).requested, MAPPER_A);
    let changed = Opponent { position: [100., 0.], previous_status: 0, ..rolled };
    assert_eq!(trap.sample_with_visits(&mut visits, settings, 1, ctx(1.), Some(changed)).requested, MAPPER_A);
    assert_eq!(trap.sample_with_visits(&mut visits, settings, 2, ctx(2.), Some(changed)).requested, MAPPER_B);
    trap.sample_with_visits(&mut visits, settings, 3, ctx(3.), Some(changed));
    assert!(trap.complete);
    assert_eq!(trap.sample_with_visits(&mut visits, settings, 4, ctx(4.), Some(rolled)).owned, 0);
}

#[test]
fn committed_drop_finishes_on_landing_regrab_or_unrelated_target() {
    use crate::shared::native_input::MAPPER_B;
    let catalog = Catalog::parse("[kirby.drop.test]\nstart_delay=0\nactions=a:2,b:1").unwrap();
    for outcome in [0, CLIFF_WAIT] {
        let mut settings = settings();
        settings.sequence_overrides[PresetSlot::Drop as usize] = Some(catalog.entries()[0].sequence);
        let drop = Opponent { previous_status: CLIFF_WAIT,
            situation: crate::fighters::native_states::situation::AIR, ..enemy(0, false) };
        let mut visits = LedgeVisits::default();
        let mut trap = LedgeTrap::default();
        assert_eq!(trap.sample_with_visits(&mut visits, settings, 0, ctx(0.), Some(drop)).requested, MAPPER_A);
        let unrelated = Opponent { id: drop.id + 1, ..enemy(CLIFF_WAIT, false) };
        assert_eq!(trap.sample_with_visits(&mut visits, settings, 1, ctx(1.), Some(unrelated)).requested, MAPPER_A);
        let changed = Opponent { status: outcome, ..enemy(outcome, true) };
        assert_eq!(trap.sample_with_visits(&mut visits, settings, 2, ctx(2.), Some(changed)).requested, MAPPER_B);
        trap.sample_with_visits(&mut visits, settings, 3, ctx(3.), Some(changed));
        assert!(trap.complete);
        assert_eq!(trap.action_name(), "file_complete");
    }
}

#[test]
fn claimed_options_survive_a_full_roster_rotation() {
    let mut visits = LedgeVisits::default();
    for id in 1..FIGHTER_CAPACITY as u32 {
        let option = Opponent { id, ..enemy(CLIFF_CLIMB, true) };
        assert!(visits.observe(option, [0.; 2]).allowed);
        visits.claim(id);
    }
    let first = Opponent { id: 1, ..enemy(CLIFF_CLIMB, true) };
    assert!(!visits.observe(first, [0.; 2]).allowed);
}
