# Troubleshooting in offline Training

1. [Check the installation](INTEGRATION.md). Restart Smash with one matching Standard pair, NRO Hook and the ImGui host. Press **Minus** on the selected local controller.
2. On **TCP**, check that the reader is on. TCP is not required for assistance. Check the runtime switch, active fighter, saved rule and [controller bindings](CONTROLS.md#controller-layouts) before testing one input.
3. If input sticks, disconnect and reconnect the selected pad. Check that physical control returns without replaying the previous action. Repeat after a rematch. For Training shortcuts, check [handoff controls](CONTROLS.md#training-modpack).

## Late or missing assistance

With decision tracing enabled, check **Diagnostics** in offline Training. Test one assist first, then the competing pair. Compare the last request, target object ID, conflict winner, blocked owners and the last skipped poll. The skip total counts traced skips, not missed game frames. Poll and reader update numbers are separate counters, not animation frames.

- `StatusChanging` means the native status is transitioning. `Stale` means timing or observation identity did not validate. `DuplicateObservation` rejects repeated or out-of-order observations.
- `StateBusy` means observation setup or publication could not acquire state. `CaptureFailed` means the requested facts could not be validated. `SessionChanged` indicates a route, session or publication mismatch.
- Mapper average and maximum are measured in microseconds in the assist callback, excluding the original mapping call. They do not include earlier reader work. Outcome counts cover retained terminal records, not every feature activation. Only grab, spot dodge and up special currently have explicit startup confirmation.

### Checking timing and competing assists

- Compare Auto Shield alone with Auto React enabled. A new, actionable threat should outrank an undelivered reaction on that observation; a lingering shield tail should not. Already delivered sequences retain their protection.
- When two measured threats arrive together, the lower known object ID breaks the tie. Compare target IDs rather than roster positions.
- For a delayed shield response, compare the same recipe with and without input delay. Only the initial wait is shortened. Range checks use the playback clock and authored timeout. Duplicate samples and hitstop do not advance that wait. Mapper delivery budgets are separate safeguards, not simulated game frames.

## Arena spectator disconnects

Ready-Go alone does not establish local participation. Without a verified local route, the reader skips assist combat sampling. Outside Training, a running battle without established local participation leaves spectator controls to the game. An established match can retain menu state through respawn.

For a disconnect, record the exact communication error, whether other spectators dropped, and whether it happened during play or a round transition. Compare with both plugins disabled and the same network setup. Keep TCP logging and Live Editor off during comparison. A disconnect alone does not establish a plugin crash.

## No live data

Use a trusted private LAN. Enable TCP on **TCP**, then connect one receiver to the Switch’s private IPv4 address on port `42420`. Disconnect any other receiver first. In [Workbench](WORKBENCH.md#game-logger), compare the match generation, sequence, drops and native failures during play. Disable TCP when finished.

A mapped input does not prove a move started. Record the fighter, mode, controller, exact input and observed result when reporting a problem.
