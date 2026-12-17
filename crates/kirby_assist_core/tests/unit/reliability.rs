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
        clock: ClockDomain::DeliveryPoll, requested: 1, observed: 2, rejection: None, proposed: 0, blocked: 0, tech_reason: Default::default(), tech_cooldown: 0 };
    let competition = DecisionRecord {
        proposed: (1 << Owner::Ledge as u8) | (1 << Owner::Spacing as u8) | (1 << Owner::Turbo as u8),
        blocked: 1 << Owner::Spacing as u8,
        ..record
    };
    assert_eq!(competition.blocked_reason(Owner::Spacing), Some(Rejection::Ownership));
    assert_eq!(competition.blocked_reason(Owner::Turbo), Some(Rejection::Priority));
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
    trace.clear();
    assert_eq!(trace.records().count(), 0);
    assert_eq!(trace.dropped(), 0);
}
