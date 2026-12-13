# Runtime safety and feature limits

## Layered admission

Live work requires a validated active fighter/accessor, selected human controller,
current route and session ticket. Cross-callback state retains copied facts/IDs,
not native pointers. Session epochs, settings fences, observation sequence,
mapper tick and request age answer different questions; no one gate replaces
another. Software epochs are wrapping identifiers, not universal allocation IDs.

Current owners are `src/live/session/{state,runtime,training,master_switch}.rs`,
`src/game_reader/live/observation.rs`, `src/live/mapper.rs` and the hook in `src/live.rs`.
Runtime disable revokes participation and cancels pending work; a failed reset
lock cannot authorize re-enabling. Training passthrough cancels active policies;
handback evaluates fresh facts, not the old tape.

## Freshness and restoration

A request must match the mapper tick and bounded 35 ms lifetime. The separate
250 ms fighter-callback lease cannot be renewed by mapper polling alone.
Preparation and finalization revalidate route, controller, session and publication.

`src/game_reader/controller.rs` pins the declared ABI and coherent button history.
The overlay surrounds the original mapper call; physical fields are explicitly
restored afterward. `ControllerRestore` has no automatic crash-safe `Drop`
rollback. A rejected post-map receipt cannot undo the original mapper call.
Mutexes can wait or fail; this is not a wholly lock-free/nonblocking runtime.

## Bounded native handoffs

`policies::grab_handoff::GrabHandoff` reserves bounded Grab delivery/acceptance
and releases on native startup, invalid state, cancellation or exhaustion.
Pending receipt is not a native throw command or proof of capture. Automatic
grab is shield-only; native catch/throw remains manual. Up-B and tech receipts
likewise distinguish proposal, matching delivery and observed native startup.
See the actual exceptions in [ownership](ACTION_OWNERSHIP.md).

## Wired features versus reusable models

Saved tapes and feature policies need explicit trigger, configuration, state,
reset/cancellation, ownership and mapping. There is no universal confirmed-combo
player or target/attribution ledger. `InputSequence` is a logical sampler;
`ScenarioAction::PlaybackSlot` remains reserved and preserves physical input.
Removed universal held-defense/shield-pressure/confirmed-playback implementations
must not be described as active merely because shared helpers remain.

Native pose and prediction structures separate facts from estimates, but mixed
compatibility contexts and shared orchestration remain. Runtime wrappers group
feature state/output/receipt without fully isolated execution or perfect parity.
Unknown geometry/clocks withhold action; they do not imply safety or frame zero.

The generic runner does not write when human input is unavailable; a retaining
adapter needs its own stale-output watchdog. With human input but missing context
or observation it writes physical input to release prior assistance. It is not
the entire live callback lifecycle.

## Recording safety and coverage

The battle recorder owns one preallocated buffer sized by `battle_log_max_mib`
(1–24 MiB, default 18), independent of policy admission. Append/finish do not allocate or perform native reads/file I/O;
saving belongs to the worker after observed idle and grace. Saturation truncates,
not full reconstruction. Auxiliary query/loss extensions introduce no new native
scans, but existing sampling and controller callbacks still have workload.
Missing callbacks, query/controller drops, excluded geometry/direct reads and
unavailable mapped triggers remain explicit limitations. Recorded mapped input
is not native acceptance. See the
[recording contract](WORKBENCH.md#battle-recordings).

## Evidence boundary

FFI declarations, offset assertions, host stubs and successful compilation verify
only their source/host contracts. They do not certify the executable, device ABI,
crash handling, acceptance, online compatibility, frame time or temperature.
Existing host/build evidence is not device evidence. See
[architecture](ARCHITECTURE.md) and
[timing](OBSERVATIONS_AND_TIMING.md).
