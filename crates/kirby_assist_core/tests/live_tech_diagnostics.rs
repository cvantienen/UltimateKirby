use kirby_assist_core::tech_input::{TechContext, TechDiagnostic, TechInput, TechReason};
use std::sync::OnceLock;

struct Config {
    controls: Controls,
}
struct Controls {
    tech_debug: bool,
}
static CONFIG: OnceLock<Config> = OnceLock::new();
mod logging {
    pub fn session() -> u64 {
        1
    }
}
#[derive(Default)]
struct State {
    observed_object: Option<u32>,
    tech_input: Option<TechInput>,
    last_mapped_guard: bool,
    last_tech_lifecycle: Option<(u64, u32, TechDiagnostic)>,
    pending_tech_lifecycle: Option<(u64, u32, TechDiagnostic)>,
}

#[path = "../../../src/live/tech_diagnostics.rs"]
mod production;

#[test]
fn production_tech_collection_fences_dedupes_and_records_immediate_receipts() {
    CONFIG
        .set(Config {
            controls: Controls { tech_debug: true },
        })
        .ok()
        .unwrap();
    let mut state = State {
        observed_object: Some(1),
        tech_input: Some(TechInput::default()),
        ..State::default()
    };
    assert!(state.collect_tech_lifecycle(1, true).is_some());
    assert!(state.collect_tech_lifecycle(1, true).is_none());
    assert!(state.collect_tech_lifecycle(3, true).is_some());
    state.observed_object = Some(2);
    assert!(state.collect_tech_lifecycle(3, true).is_some());
    state.tech_input = None;
    let event = state.collect_tech_lifecycle(3, true).unwrap();
    assert_eq!(event.2.reason, TechReason::Cancelled);
    assert!(state.collect_tech_lifecycle(3, true).is_none());
    state.pending_tech_lifecycle = Some(event);
    assert!(state.collect_tech_lifecycle(3, false).is_none());
    assert!(state.last_tech_lifecycle.is_none());
    assert!(state.pending_tech_lifecycle.is_none());
    state.tech_input = Some(TechInput::default());
    assert!(state.collect_tech_lifecycle(0, true).is_none());
    assert!(state.collect_tech_lifecycle(5, true).is_some());

    let context = TechContext {
        object: 2,
        status: kirby_assist_core::native_states::status::DAMAGE_FLY,
        motion: 1,
        frame: 1.0,
        rate: 1.0,
        stopped: false,
        remaining_stop: 0,
        contact_in: Some(3.0),
        input_delay: 0.0,
        previous_guard: false,
        prepare_guard: true,
    };
    state
        .tech_input
        .as_mut()
        .unwrap()
        .sample_with_native_delivery(true, true, 40, context, None, 12, 8, false);
    state.collect_tech_lifecycle(1, true).unwrap();
    let mut messages = Vec::new();
    production::record_mapped_tech(&mut state, true, true, 1, &mut messages);
    assert_eq!(messages.len(), 1);
    assert!(messages[0].contains("reason=Mapped"));
    assert!(messages[0].contains("awaiting_native=true"));
    assert!(messages[0].contains("not native tech success"));
    production::record_mapped_tech(&mut state, true, true, 1, &mut messages);
    assert_eq!(messages.len(), 1);
    state.last_mapped_guard = true;
    production::record_mapped_tech(&mut state, true, true, 1, &mut messages);
    assert_eq!(messages.len(), 1);
    state.last_mapped_guard = false;
    production::record_mapped_tech(&mut state, true, false, 3, &mut messages);
    assert_eq!(messages.len(), 1);
    assert_eq!(
        state.tech_input.as_ref().unwrap().diagnostic().reason,
        TechReason::HumanGuard
    );
    production::record_mapped_tech(&mut state, true, false, 1, &mut messages);
    assert_eq!(messages.len(), 2);
    assert!(messages[1].contains("reason=HumanGuard"));
}
