#!/usr/bin/env python3
"""Check live owner arbitration and host regressions without a Switch build."""

from live_contract_checks import require_order, run_targets, source_section


def main():
    arbitration = source_section("src/live/mapper.rs", "fn arbitrate_owner(", "fn winner_left_stick(")
    require_order(arbitration, "mapper_action_intents(", "state.grab_handoff.restrict(&mut intents)",
                  ".select(fresh && manual_scope && !native_grab, &intents)",
                  "selected_owner_output(", "state.grab_handoff.permits(",
                  "safety_output_with_deadline(", "action_owner::exclusive_output(")
    composition = source_section("src/live/mapper.rs", "unsafe fn compose_overlay(", "struct PollGate")
    require_order(composition, "arbitrate_owner(", "state.cancel_non_owner(arbitration.winner)",
                  "compose_native_request(", "commit_overlay(")
    run_targets("action_ownership", "punish_grab_handoff", "shield_handoff")


if __name__ == "__main__":
    main()
