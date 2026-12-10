# Training handoff and honest monitoring

Current source supports controller handoff and Training recipe editing/testing,
**not native UDP telemetry, diagnostic log streams or calibration-result delivery**.
Desktop Workbench dashboards/protocols are separate tooling, not evidence that
this plugin publishes data. See [networking status](UNIFIED_NETWORKING.md).
No documentation update installs a monitor, renderer fix or Switch artifact.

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

Historical diagnostic controls/streams are not implemented in the current native
plugin. Do not expect a Perf menu, RAM log subscription or automatic evidence card.
For a repeatable manual trial:

1. Fix stage, fighter, opponent, positions, damage, recipe and enabled helpers.
2. Compare OFF/ON using the actual trigger; idle standing does not exercise delivery.
3. Change one range/delay/flag at a time; separate editing from gameplay trials.
4. Record requested behavior and observed native result separately. Neither a
   menu selection nor a parser/save success proves native acceptance or a hit.
5. If using external monitoring, label its overhead and configuration.

## Unified diagnostic stream

The former Switch UDP 4244 / desktop UDP 4245 stream description is historical.
No native transport/logger implementation is present in current source; desktop
receivers and archived protocol data do not enable a Switch publisher.
[Networking status](UNIFIED_NETWORKING.md) documents the boundary.

## Network round-trip measurements

A desktop network measurement is not game-frame timing, one-way latency or
native input acceptance. Current plugin source exposes no diagnostic echo listener.

## Read-only telemetry dashboard

Workbench may display archived/external data and desktop receiver status. Opening
it does not make this plugin emit telemetry. Interpret wire fields only against
the verified producer/schema; unavailable values are not zero. See
[Workbench](WORKBENCH.md), not historical plugin activation instructions.

## Centralized stream views

Receiver-ready, capture, frozen display, archive source and receipt age describe
desktop state, not a live Switch publisher or assistance enablement. Freeze/filter/
clear/export controls must not be confused with stopping the game or authorizing
remote edits. Historical freshness, chart and queue limits are not current plugin guarantees.

## What measurements mean

- 1000 microseconds = 1 ms; a nominal 60 FPS frame is about 16.67 ms shared system-wide.
- Inclusive sampled timings can overlap; adding them double-counts work.
- Draw-callback gaps include pauses/loading; they are not verified game FPS.
- Payload estimates are not total RAM; growth alone does not prove a leak.
- Queue/drop metrics require an actual producer, not assumptions from old docs.
- External delay settings are trial metadata, not automatically measured compensation.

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
and session timestamps when changing handoff. Keep file I/O/logging out of gameplay
callbacks. Source files are physically grouped; public Rust module APIs remain stable.

For a report, provide installed package/hash, controller layout, fighter, mode/
binding, exact trigger, expected behavior and observed native result. Retain original
crash reports locally and protect private data. Current plugin cannot supply the old
telemetry/calibration streams. Host checks cannot certify installed ABI, online timing,
renderer stability or a resolved hardware crash. Build/deploy requires a separate request.
