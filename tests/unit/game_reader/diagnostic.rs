use super::*;
use kirby_assist_core::assistance::controller::action_owner::Owner;
use kirby_assist_core::shared::{
    observations::observation::SnapshotId,
    reliability::{ActionPhase, ClockDomain},
};

#[test]
fn repeated_polls_and_route_loss_preserve_recent_distinct_outcomes() {
    let mut window = Window::default();
    for tick in 1..=10 {
        let record = DecisionRecord {
            snapshot: SnapshotId { generation: 303, update: 58000 + tick, local: 0 },
            input_tick: tick as i64, owner: Some(Owner::OutOfShield), target: Some(65536),
            phase: ActionPhase::Cancelled, clock: ClockDomain::DeliveryPoll,
            requested: 0xa00, observed: 0x18, rejection: Some(Rejection::OwnerChanged),
            proposed: 0x900, blocked: 0, grab_blocked: 0, tech_reason: Default::default(), tech_cooldown: 0,
        };
        for _ in 0..3 {
            window.observe_trace(Trace {
                outcome: Some((record, Some(ExpectedAction::UpSpecial), None)), ..Default::default()
            });
        }
    }
    window.observe_trace(Trace::default());
    assert_eq!(window.outcome_count, 10);
    assert!(window.recent_outcomes().map(|event| event.0.input_tick).eq(3..=10));
    assert!(window.trace.unwrap().outcome.is_none());
}

#[test]
fn stage_times_partition_non_native_work() {
    let stages = Stages { capture: 100, sampled: 150, prepared: 420 };
    assert_eq!(stages.split(490), [100, 50, 270, 70]);
}
