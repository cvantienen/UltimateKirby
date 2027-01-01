# Troubleshooting in offline Training

1. [Check the installation](INTEGRATION.md). Restart Smash with one matching Standard pair, NRO Hook and the ImGui host. Press **Minus** on the selected local controller.
2. On **Connections**, check that **Assist sampling** is on. TCP can stay off for assistance. Check the runtime switch, active fighter, saved rule and [controller bindings](CONTROLS.md#controller-layouts) before testing one input.
3. If input sticks, disconnect and reconnect the selected pad. Check that physical control returns without replaying the previous action. Repeat after a rematch. For Training shortcuts, check [handoff controls](CONTROLS.md#training-modpack).

## Late or missing assistance

With decision tracing enabled, check **Diagnostics** in offline Training. Test one assist first, then the competing pair. Compare the last request, target object ID, conflict winner, blocked owners and the last skipped poll. The skip total counts traced skips, not missed game frames. Poll and reader update numbers are separate counters, not animation frames.

For Auto Counter, hold physical Y on a supported fighter and compare an in-range attack with the same move facing away. Check the target and the DownSpecial outcome. A mapping mismatch means the final controller report failed the Down+B check. A confirmed startup means the fighter entered down-special. It does not establish that the attack triggered a counterattack.

- `StatusChanging` means the native status is transitioning. `Stale` means timing or observation identity did not validate. `DuplicateObservation` rejects repeated or out-of-order observations.
- `StateBusy` means observation setup or publication could not acquire state. `CaptureFailed` means the requested facts could not be validated. `SessionChanged` indicates a route, session or publication mismatch.
- Mapper average and maximum are measured in microseconds in the assist callback, excluding the original mapping call. They do not include earlier reader work. Outcome counts cover retained terminal records, not every feature activation. Only grab, spot dodge and up special currently have explicit startup confirmation.

### Checking timing and competing assists

- Compare Auto Shield alone with Auto React enabled. A new, actionable threat should outrank an undelivered reaction on that observation; a lingering shield tail should not. Already delivered sequences retain their protection.
- When two measured threats arrive together, the lower known object ID breaks the tie. Compare target IDs rather than roster positions.
- For a delayed shield response, compare the same recipe with and without input delay. Only the initial wait is shortened. Range checks use the playback clock and authored timeout. Duplicate samples and hitstop do not advance that wait. Mapper delivery budgets are separate safeguards, not simulated game frames.

## Arena spectator disconnects

Ready-Go alone does not establish local participation. Dedicated Spectate mode excludes local assistance even if a fighter has the same controller index. Battle Arenas share a mode across the queue, play and spectating. The reader still requires a matching local controller and a unique current human fighter. A retained menu can stay visible through respawn or a transition to watching. Outside Training, fallback menu navigation during play leaves physical inputs with the game.

### Isolate a conflict

1. In offline Training, verify manual shield, normal movement, menu navigation and controller switching. Check that L needs a fresh press after closing the menu and that releasing ZL or ZR after changing pages cannot start a gameplay action.
2. In a private Arena with consenting participants, compare the same stage and controllers with both plugins removed, Reader alone, then the matched pair with Assistance off. Fully close the game between installs. Keep other mods and network conditions consistent.
3. Watch a round, join the next, lose a stock, then return to watching. Check Minus, shoulder inputs and spectator controls at each transition. Record when ownership changes, especially if no lobby screen appeared.
4. Test TCP recording and Live Editor separately after the baseline. For TCP, disconnect and reconnect the receiver, then toggle TCP off and back on. Check that the new session has no inputs from the previous one. Stop if the game shows a communication error.

For a disconnect, record the exact communication error, whether other spectators dropped, and whether it happened during play or a round transition. Compare with both plugins disabled and the same network setup. Keep TCP logging and Live Editor off during comparison. A disconnect alone does not establish a plugin crash.

## No live data

Use a trusted private LAN. Select **Connections → Toggle TCP telemetry**, then connect one receiver to the Switch’s private IPv4 address on port `42420`. Disconnect any other receiver first. In [Workbench](WORKBENCH.md#game-logger), compare the match generation, sequence, drops and native failures during play. Disable TCP when finished.

A mapped input does not prove a move started. Record the fighter, mode, controller, exact input and observed result when reporting a problem.
