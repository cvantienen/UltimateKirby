# Troubleshooting in offline Training

1. [Check the installation](INTEGRATION.md). Restart Smash with one matching Standard pair, NRO Hook and the ImGui host. Press **Minus** on the selected local controller.
2. On **Telemetry**, check that the reader is on. TCP is not required for assistance. Check the runtime switch, active fighter, saved rule and [controller bindings](CONTROLS.md#controller-layouts) before testing one input.
3. If input sticks, disconnect and reconnect the selected pad. Check that physical control returns without replaying the previous action. Repeat after a rematch. For Training shortcuts, check [handoff controls](CONTROLS.md#training-modpack).

## No live data

Use a trusted private LAN. Enable TCP on **Telemetry**, then connect one receiver to the Switch’s private IPv4 address on port `42420`. Disconnect any other receiver first. In [Workbench](WORKBENCH.md#battle-logs), compare the match generation, sequence, drops and native failures during play. Disable TCP when finished.

A mapped input does not prove a move started. Record the fighter, mode, controller, exact input and observed result when reporting a problem.
