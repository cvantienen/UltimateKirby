# Skyline diagnostics

Use the [Diagnostic build](BUILD.md#diagnostic-build) for an offline Training session. Start the listener before launching Smash. Replace `SWITCH_IP` with the console's address.

```sh
cargo skyline listen --ip SWITCH_IP
```

## First checks

1. Find `[diag] [kirby_assist]`. Check the build, `player_index`, configuration warnings and **requested** assistance and recording settings.
2. Look for **active** after the common module loads. If setup stops earlier, keep the last startup line and any error.
3. Reproduce one problem. Compare the intervals before, during and after it. Keep the fighter, mode, controller and exact input with the relevant lines.

The listener reports about every two seconds. `interval_ms` gives the actual window. Counts describe callbacks, not game frames. No battle recording or separate status file is required.

## Offline Training regression checks

- With `enabled = false`, check that Custom buttons and Mode status show disabled, not a missing fighter. Failed shared-file recovery also disables assistance and recording until a successful restart. Preserve recovery files before repairing the configuration.
- With assistance enabled, disconnect and reconnect the selected pad during a sequence. Verify physical control returns without replaying the previous action. Repeat during hitstop and after a rematch; compare mapper timing and mapped requests with observed startup.
- Record two matches with streaming enabled. Check both recordings in Workbench for correct generation, ordered chunks and reported omissions. Repeat with streaming off and wait for idle before checking files. Simulate storage failures in the host tests, not by removing a live SD card.

## Reading the output

| Symptom or field | What to check |
| --- | --- |
| No prefix | Check the console address, listener connection and installed NRO. Restart Smash with the listener running. |
| Requested assistance is inactive | Check `enabled`, configuration errors and mapper resolution. The runtime master switch is separate. |
| Menu missing | Check `draw_callbacks` and `cards_drawn`. Zero draw callbacks points to the ImGui host. Repeated `hid_unavailable` means the scene menu cannot read the selected controller. |
| `sampled=0` during play | Check `player_index`, `disconnected` and `scene_not_ready`. Other controllers also increment `unselected_or_invalid`. `read_failed` or `stale_or_changed` means the sample could not be validated. |
| Inputs pass through | Check `runtime`, `local_active` and `training_passthrough`. For a sticky Training handoff, close the Training tool and press Minus. |
| `fallback` | `delivery_busy` defers feedback. `admission_failed` means the selected route could not be admitted. `monitor_chord` yields to the overlay. `abandoned` includes polls with no usable overlay. |
| `reader` | Counts fighter samples across reads, including reused data. `identity_only` includes respawns. `missing_fighters` counts known IDs without a sample. `unresolved_entries` counts manager entries without a validated identity. `item_errors` counts rejected item lists. |
| `recorder` | Check used bytes, capacity, skipped ticks, missing details and capture or save errors. `Truncated` means the buffer filled. |
| Timing spikes | Compare mean, maximum and counts over 250 and 750 µs. Timing excludes the original mapper. `busy` counts bypassed callbacks. `missed_stats` counts lost reports. |

## Decision details

Set `decision_trace_enabled = true` under `[settings]` and restart. Match records by generation, update and input tick. The last decision and outcome sampled in an interval survive a match reset. Intermediate events can be missed.

- `requested` and `mapped` use different button masks. `Mapped` reports mapper feedback. Only `Confirmed` records observed startup for a tracked action.
- `MappingMismatch` means the expected input failed its mapping check. Check the [controller layout](CONTROLS.md#controller-layouts). `SessionChanged` means feedback no longer matched the active session.
- `clock` identifies the tick source. `tech` and `tech_cooldown` show the tech scheduler's reason and remaining cooldown frames when the decision was selected.
- `skipped_total` and `last_skip` belong to the current trace. `trace_busy` counts missed state reads in this interval.

Use [Battle Logs](TELEMETRY.md) for recorded observations. Keep device timing and native move acceptance separate from offline checks.
