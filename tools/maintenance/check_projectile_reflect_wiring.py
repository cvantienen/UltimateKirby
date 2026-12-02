#!/usr/bin/env python3
"""Check live reflector wiring and native adapter regressions on the host."""

from live_contract_checks import require_order, run_targets, source_section


def main():
    publication = source_section("src/live/observation.rs", "fn sample_reflect(")
    require_order(publication, "state.action_owner.allows(Owner::Reflect)",
                  "!state.oos.grab_delivery_pending()", "state.counter_output.owned == 0",
                  ".sample(allowed, Some(configured), context, threat)")
    cancellation = source_section("src/live/state.rs", "fn cancel_non_owner(", "if keep != Some(Owner::Counter)")
    require_order(cancellation, "if keep != Some(Owner::Reflect)", "self.reflector.cancel()",
                  "self.reflect_output = ControllerOutput::default()")
    receipt = source_section("src/live/mapper.rs", "fn record_mapped_reflector(", "fn record_mapped_grabs(")
    require_order(receipt, "mapped.buttons & kirby_assist_core::native_input::MAPPED_SPECIAL != 0",
                  "mapped.left_y < -63", "state.reflector.mapped(tick)",
                  "state.reflector.poll_receipt(tick)", "state.action_owner.release(Owner::Reflect)")
    run_targets("projectile_reflect", "projectile_reflect_native", "projectile_reflect_rearm")


if __name__ == "__main__":
    main()
