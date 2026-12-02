#!/usr/bin/env python3
"""Check live publication fences and host regressions without a Switch build."""

from live_contract_checks import require_order, run_targets, source_section


def main():
    ticket = source_section("src/live/observation.rs", "fn accepts_at(", "/// Refreshes the observation roster")
    require_order(ticket, "state.session.accepts(self.session_ticket)",
                  "state.mapping_index == Some(self.index)", "observation_inputs_current(",
                  "sequence,", "state.observation_sequence,", "self.tick,", "state.raw_tick,",
                  "RUNTIME_ENABLED.load(Ordering::Acquire)")
    publication = source_section("src/live/observation.rs", "fn publish_observation(", "    observe_grab_handoff_clock(")
    require_order(publication, "!publication.accepts_at(state, observation_sequence)",
                  "state.associated_object != Some(object_id)", "return None;")
    freshness = source_section("src/live/mapper.rs", "fn poll_gate(", "    let manual_scope =")
    require_order(freshness, "input_update_current(state.evaluated_tick, state.raw_tick)",
                  "now.duration_since(seen) < REQUEST_LIFETIME")
    run_targets("runtime_shutdown", "shared_observations", "lag_input_handoffs")


if __name__ == "__main__":
    main()
