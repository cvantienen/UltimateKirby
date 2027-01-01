use super::*;

fn ready() -> Eligibility {
    Eligibility { current: true, recovery: Some(0.), transition: Some(true),
        resource: Some(true), ownership: true, ..Default::default() }
}

#[test]
fn acquisition_preserves_unknown_and_native_restrictions() {
    assert_eq!(ready().acquisition(), Ok(()));
    for recovery in [None, Some(f32::NAN), Some(f32::INFINITY), Some(-1.)] {
        assert_eq!(Eligibility { recovery, ..ready() }.acquisition(), Err(Rejection::Unknown));
    }
    assert_eq!(Eligibility { recovery: Some(1.), ..ready() }.acquisition(), Err(Rejection::Recovering));
    assert_eq!(Eligibility { stopped: true, ..ready() }.acquisition(), Err(Rejection::Stopped));
    assert_eq!(Eligibility { resource: None, ..ready() }.acquisition(), Err(Rejection::Unknown));
    assert_eq!(Eligibility { resource: Some(false), ..ready() }.acquisition(), Err(Rejection::ResourceUnavailable));
    assert_eq!(Eligibility { transition: Some(false), ..ready() }.acquisition(), Err(Rejection::TransitionDisabled));
    assert_eq!(Eligibility { ownership: false, ..ready() }.acquisition(), Err(Rejection::Ownership));
    assert_eq!(Eligibility { current: false, ..ready() }.acquisition(), Err(Rejection::Stale));
    assert_eq!(Eligibility { interrupted: true, ..ready() }.acquisition(), Err(Rejection::Interrupted));
}

#[test]
fn mapped_feedback_cannot_confirm_or_revive_stale_actions() {
    let snapshot = SnapshotId { generation: 1, update: 2, local: 3 };
    let other = SnapshotId { update: 3, ..snapshot };
    let mut action = ActionLifecycle::default();
    action.select(snapshot);
    assert!(!action.mapped(snapshot));
    assert!(action.submit(snapshot));
    assert!(!action.mapped(other));
    assert!(action.mapped(snapshot));
    assert!(!action.confirm(snapshot, false));
    assert!(action.confirm(snapshot, true));
    action.cancel();
    assert!(!action.confirm(snapshot, true));
}

#[test]
fn disabled_and_saturated_trace_never_invent_records() {
    let record = DecisionRecord { snapshot: SnapshotId { generation: 1, update: 2, local: 3 },
        input_tick: 4, owner: Some(Owner::Ledge), target: Some(5), phase: ActionPhase::Mapped,
        clock: ClockDomain::DeliveryPoll, requested: 1, observed: 2, rejection: None, proposed: 0, blocked: 0, grab_blocked: 0, tech_reason: Default::default(), tech_cooldown: 0 };
    let competition = DecisionRecord {
        proposed: (1 << Owner::Ledge as u8) | (1 << Owner::Spacing as u8) | (1 << Owner::Turbo as u8),
        blocked: 1 << Owner::Spacing as u8,
        ..record
    };
    assert_eq!(competition.blocked_reason(Owner::Spacing), Some(Rejection::Ownership));
    let grab = DecisionRecord { owner: Some(Owner::Safety), grab_blocked: competition.blocked, ..competition };
    assert_eq!(grab.blocked_reason(Owner::Spacing), Some(Rejection::GrabWait));
    assert_eq!(grab.blocked_reason(Owner::Turbo), Some(Rejection::Priority));
    assert_eq!(competition.blocked_reason(Owner::Turbo), Some(Rejection::Priority));
    assert_eq!(competition.priority_lost(), 1 << Owner::Turbo as u8);
    assert_eq!(competition.blocked_reason(Owner::Ledge), None);
    assert_eq!(competition.blocked_reason(Owner::Counter), None);
    let mut trace = DecisionTrace::<2>::new();
    trace.push(record);
    assert_eq!(trace.records().count(), 0);
    trace.set_enabled(true);
    for _ in 0..4 { trace.push(record); }
    assert_eq!(trace.records().copied().collect::<Vec<_>>(), vec![record; 2]);
    assert_eq!(trace.dropped(), 2);
    assert!(trace.records().all(|r| r.phase != ActionPhase::Confirmed));
    for input_tick in 5..=9 {
        trace.push(DecisionRecord { input_tick, ..record });
    }
    assert_eq!(trace.records().map(|r| r.input_tick).collect::<Vec<_>>(), [8, 9]);
    assert_eq!(trace.records().next_back().unwrap().input_tick, 9);
    trace.set_enabled(false);
    trace.push(record);
    assert_eq!(trace.dropped(), 7);
    let mut empty = DecisionTrace::<0>::new();
    empty.set_enabled(true);
    empty.push(record);
    assert_eq!(empty.records().count(), 0);
    assert_eq!(empty.dropped(), 1);
    trace.clear();
    assert_eq!(trace.records().count(), 0);
    assert_eq!(trace.dropped(), 0);
}

#[test]
fn preselection_waits_preserve_distinct_owners_without_inventing_rejections() {
    let mut trace = DecisionTrace::<1>::new();
    trace.note_wait(Owner::Defense, "disabled");
    assert_eq!(trace.training.waits, [None; 3]);
    trace.set_enabled(true);
    trace.note_wait(Owner::Counter, "first");
    trace.note_wait(Owner::Defense, "shield not ready");
    trace.note_wait(Owner::OutOfShield, "hitstop");
    trace.note_wait(Owner::Defense, "ledge reserved");
    trace.note_wait(Owner::AutoReact, "outside range");
    let report = trace.report(Latency::default());
    assert_eq!(report.training.waits, [
        Some((Owner::AutoReact, "outside range")),
        Some((Owner::Defense, "ledge reserved")),
        Some((Owner::OutOfShield, "hitstop")),
    ]);
    assert_eq!(report.outcomes, [0; 3]);
    assert!(report.last.is_none() && report.training.conflict.is_none());
    trace.set_enabled(false);
    assert_eq!(trace.training.waits, [None; 3]);
}

#[test]
fn diagnostic_outcome_survives_new_proposals_only_while_retained() {
    let rejected = DecisionRecord {
        snapshot: SnapshotId { generation: 1, update: 2, local: 3 },
        input_tick: 4, owner: Some(Owner::Ledge), target: None,
        phase: ActionPhase::Rejected, rejection: Some(Rejection::MappingMismatch),
        clock: ClockDomain::DeliveryPoll, requested: 1, observed: 0,
        proposed: 0, blocked: 0, grab_blocked: 0, tech_reason: Default::default(), tech_cooldown: 0,
    };
    let mut trace = DecisionTrace::<6>::new();
    trace.set_enabled(true);
    trace.push(rejected);
    trace.skip(Rejection::Stale);
    assert_eq!(trace.skips(), (1, Some(Rejection::Stale)));
    for input_tick in 5..=10 {
        trace.push(DecisionRecord { phase: ActionPhase::Selected, rejection: None, input_tick, ..rejected });
        assert_eq!(trace.last_outcome(), (input_tick < 10).then_some(rejected));
        assert_eq!(trace.last_outcome(), trace.report(Latency::default()).last_outcome);
    }
    trace.push(rejected);
    assert_eq!(trace.last_outcome(), Some(rejected));
    trace.clear();
    assert_eq!(trace.last_outcome(), None);
    assert_eq!(trace.skips(), (0, None));
    let mut empty = DecisionTrace::<0>::new();
    empty.set_enabled(true);
    empty.push(rejected);
    assert_eq!(empty.last_outcome(), None);
}

#[test]
fn trace_requires_a_new_matching_native_observation_and_preserves_delivery_identity() {
    use crate::fighters::native_states as native;
    let snapshot = SnapshotId { generation: 4, update: 12, local: 7 };
    let next = SnapshotId { update: 13, ..snapshot };
    let record = DecisionRecord {
        snapshot, input_tick: 20, owner: Some(Owner::GrabDodge), target: Some(2),
        phase: ActionPhase::Mapped, clock: ClockDomain::DeliveryPoll, requested: 1,
        observed: 2, rejection: None, proposed: 2, blocked: 0, grab_blocked: 0,
        tech_reason: Default::default(), tech_cooldown: 0,
    };
    let mut trace = DecisionTrace::<4>::new();
    trace.skip(Rejection::Unknown);
    trace.set_enabled(true);
    trace.skip(Rejection::Stale);
    trace.expect(record, ExpectedAction::SpotDodge, false);
    trace.observe_startup(next, 6, native::ESCAPE);
    let report = trace.report(Latency::default());
    assert_eq!(report.skipped, 1);
    assert_eq!(report.last_skip, Some(Rejection::Stale));
    assert_eq!(report.rejected, Some(Rejection::MappingMismatch));
    assert_eq!(report.last_outcome.unwrap().phase, ActionPhase::Rejected);
    trace.expect(record, ExpectedAction::SpotDodge, true);
    trace.observe_startup(snapshot, 6, native::ESCAPE);
    trace.observe_startup(next, 6, native::ESCAPE_F);
    trace.observe_startup(next, 6, native::ESCAPE);
    assert_eq!(trace.records().count(), 1);
    trace.observe_startup(SnapshotId { update: 14, ..next }, 6, native::ESCAPE);
    assert_eq!(trace.records().next_back().copied(),
        Some(DecisionRecord { phase: ActionPhase::Confirmed, ..record }));
    let (_, expected, status) = trace.outcome_details().unwrap();
    assert_eq!((expected, status), (Some(ExpectedAction::SpotDodge), Some(native::ESCAPE)));
    let counter = DecisionRecord { owner: Some(Owner::Counter), ..record };
    trace.expect(counter, ExpectedAction::DownSpecial, true);
    trace.observe_startup(next, 6, native::status::SPECIAL_S);
    assert_eq!(trace.report(Latency::default()).pending_action, Some(ExpectedAction::DownSpecial));
    trace.observe_startup(SnapshotId { update: 14, ..next }, 6, native::status::SPECIAL_LW);
    let (outcome, expected, status) = trace.outcome_details().unwrap();
    assert_eq!((outcome.phase, expected, status), (ActionPhase::Confirmed,
        Some(ExpectedAction::DownSpecial), Some(native::status::SPECIAL_LW)));
    for reason in [Rejection::Unknown, Rejection::Interrupted] {
        trace.expect(record, ExpectedAction::Grab, true);
        trace.skip(reason);
        trace.observe_startup(next, 6, native::CATCH);
        assert_eq!(trace.records().next_back().unwrap().phase, ActionPhase::Cancelled);
    }
    for changed in [SnapshotId { local: 8, ..next }, SnapshotId { generation: 5, ..next }] {
        trace.expect(record, ExpectedAction::Grab, true);
        trace.observe_startup(changed, 6, native::CATCH);
        assert_eq!(trace.records().next_back().unwrap().phase, ActionPhase::Cancelled);
    }
    trace.expect(record, ExpectedAction::UpSpecial, true);
    trace.retain_owner(record.owner, Some(3));
    trace.observe_startup(next, 6, native::status::SPECIAL_HI);
    assert_eq!(trace.last_outcome().unwrap().rejection, Some(Rejection::TargetChanged));
    trace.expect(record, ExpectedAction::UpSpecial, true);
    trace.retain_owner(Some(Owner::Safety), None);
    assert_eq!(trace.last_outcome().unwrap().rejection, Some(Rejection::OwnerChanged));
    trace.expect(record, ExpectedAction::UpSpecial, true);
    trace.skip(Rejection::SessionChanged);
    trace.observe_startup(next, 6, native::status::SPECIAL_HI);
    assert_eq!(trace.last_outcome().unwrap().rejection, Some(Rejection::SessionChanged));
}

#[test]
fn delayed_unrelated_startup_cannot_confirm_an_old_request() {
    let snapshot = SnapshotId { generation: 1, update: 10, local: 1 };
    let record = DecisionRecord {
        snapshot, input_tick: 1, owner: Some(Owner::GrabDodge), target: Some(2),
        phase: ActionPhase::Mapped, clock: ClockDomain::DeliveryPoll,
        requested: 1, observed: 1, rejection: None, proposed: 1, blocked: 0, grab_blocked: 0,
        tech_reason: Default::default(), tech_cooldown: 0,
    };
    let mut trace = DecisionTrace::<4>::new();
    trace.set_enabled(true);
    trace.expect(record, ExpectedAction::SpotDodge, true);
    trace.observe_startup(SnapshotId { update: 35, ..snapshot }, 6,
        crate::fighters::native_states::ESCAPE);
    let outcome = trace.records().next_back().unwrap();
    assert_eq!(outcome.phase, ActionPhase::Rejected);
    assert_eq!(outcome.rejection, Some(Rejection::Unknown));
    trace.observe_startup(SnapshotId { update: 36, ..snapshot }, 6,
        crate::fighters::native_states::ESCAPE);
    assert_eq!(trace.records().count(), 1);
}
