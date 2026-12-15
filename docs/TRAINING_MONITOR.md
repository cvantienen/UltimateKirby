# Training handoff and honest monitoring

Current source supports controller handoff, Training recipe editing/testing and
bounded native v8 Battle Logs, **not native UDP telemetry or calibration-result
streams**. Workbench imports/retrieves recorded files rather than monitoring a
live publisher. See [Workbench](WORKBENCH.md),
[recording coverage](WORKBENCH.md#battle-recordings) and
[networking status](WORKBENCH.md#networking-limitation).

## Menu versus Training passthrough

Every battle starts with the unified menu hidden; Minus opens/closes it.
Training enables edit/save/test tools, not universal X/Y hop/finisher bindings.
Selected fighter recipes determine hidden-button behavior.

With Training Modpack detected in Training, recognized ZL+Up load / ZL+Down save
shortcuts pass physical input through while held and resume on release. Menu/
recording handoffs are sticky until the external interaction ends and a fresh
Minus press resumes assistance. Arbitrary custom shortcuts are not detected;
leave Minus unassigned. OS overlays can prevent delivery before Smash sees input.
See [compatibility](INTEGRATION.md#training-modpack) and [controls](CONTROLS.md).

`src/live/session/training.rs::enter_passthrough` cancels pending assistance once
and maintains association/timestamps. `finish_passthrough` resumes or requests
the menu after modal handoff; neither rearms consumed recipes nor forces native moves.

## Enable diagnostic observation, not a physics experiment

Historical diagnostic controls/streams are not implemented. The current battle
recorder uses one fixed 18 MiB buffer when enabled, followed by worker saving at
observed idle; it is not a Perf menu, RAM subscription or automatic evidence card.
Auxiliary query/controller/loss extensions add no new native scans, but neither
complete capture nor negligible workload is established.
For a repeatable manual trial:

1. Fix stage, fighter, opponent, positions, damage, recipe and enabled helpers.
2. Compare OFF/ON using the actual trigger; idle standing does not exercise delivery.
3. Change one range/delay/flag at a time; separate editing from gameplay trials.
4. Record requested behavior and observed native result separately. Neither a
   menu selection nor a parser/save success proves native acceptance or a hit.
5. If using external monitoring, label its overhead and configuration.

## Monitoring boundaries

The old Switch UDP 4244 / desktop UDP 4245 streams and diagnostic echo listener
are not implemented. Workbench live monitor, telemetry dashboard, event-feed and
raw stream capture views are removed; recorded Battle Logs import/playback remain.
See [networking](WORKBENCH.md#networking-limitation) and [Workbench](WORKBENCH.md).

Recorded times are measured microseconds (1000 = 1 ms), not verified FPS or
network delay. Draw gaps include pauses/loading; inclusive timings can overlap.
Payload size is not total RAM, and growth alone does not prove a leak. External
delay settings remain trial metadata, not automatic compensation.

## Labelled latency and workload trials

Keep stage/fighters/recipe/helpers fixed. Record successes and failures and separate
setup from gameplay. Fixed Training delay does not reproduce online jitter/load.
Mapper acknowledgment is not final engine consumption or ping. External temperature,
fan and CPU/GPU displays measure the system; CPU-side timings cannot identify GPU
command-lifetime faults. Change one component at a time when isolating a problem.

## Freshness and ordering when investigating missed input

Controller proposals are scoped and freshness-checked before mapping; raw physical
storage is restored afterward. Native progress and repeated polls are different
clocks. Safety, ownership and readiness can correctly suppress a request; inputs
already queued by the game cannot be undone. See [tech](AUTO_TECH.md),
[DI/SDI](DI_SDI.md) and [OOS](OUT_OF_SHIELD.md) for distinct handoff lifecycles.
Do not infer live logging availability from explanatory source comments.

## Rust extension and useful evidence

Preserve first-entry cancellation, sticky fresh-Minus exit, controller identity
and session timestamps when changing handoff. Keep filesystem I/O and allocating
log work out of gameplay callbacks; the existing recorder appends bounded copied
bytes there and saves on its worker. The root menu's cache/input/completion
children preserve edit and snapshot
contracts; physical grouping does not create new switches or independent locks.

For a report, provide installed package/hash, controller layout, fighter, mode/
binding, exact trigger, expected behavior and observed native result. Retain original
crash reports locally and protect private data. Current plugin cannot supply the old
telemetry/calibration streams; v8 files can provide only their recorded observations
and loss/coverage evidence. Host checks cannot certify installed ABI, online timing,
renderer stability or a resolved hardware crash. Build/deploy requires a separate request.
