# Troubleshooting in offline Training

1. [Check the installation](INTEGRATION.md). Restart Smash with one matching Standard pair, NRO Hook and the ImGui host. Press **Minus** on the selected local controller.
2. On **TCP**, check that the reader is on. TCP is not required for assistance. Check the runtime switch, active fighter, saved rule and [controller bindings](CONTROLS.md#controller-layouts) before testing one input.
3. If input sticks, disconnect and reconnect the selected pad. Check that physical control returns without replaying the previous action. Repeat after a rematch. For Training shortcuts, check [handoff controls](CONTROLS.md#training-modpack).

## Arena spectator disconnects

Ready-Go alone does not establish local participation. Without a verified local route, the reader skips assist combat sampling. Outside Training, a running battle without established local participation leaves spectator controls to the game. An established match can retain menu state through respawn.

For a disconnect, record the exact communication error, whether other spectators dropped, and whether it happened during play or a round transition. Compare with both plugins disabled and the same network setup. Keep TCP logging and Live Editor off during comparison. A disconnect alone does not establish a plugin crash.

## No live data

Use a trusted private LAN. Enable TCP on **TCP**, then connect one receiver to the Switch’s private IPv4 address on port `42420`. Disconnect any other receiver first. In [Workbench](WORKBENCH.md#game-logger), compare the match generation, sequence, drops and native failures during play. Disable TCP when finished.

A mapped input does not prove a move started. Record the fighter, mode, controller, exact input and observed result when reporting a problem.
