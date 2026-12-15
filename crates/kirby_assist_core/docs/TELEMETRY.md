# Battle recording and telemetry boundaries

The current native plugin implements bounded v8 binary Battle Logs, not the
historical UDP telemetry/remote editor/calibration-result streams. The portable
core remains an input-policy library; the logger lives in root
`src/game_reader/{sampling,queries,recording,recorder}.rs`.

The [Workbench recording contract](../../../docs/WORKBENCH.md#battle-recordings)
provides activation and retrieval context. Current native code uses a configurable
bounded buffer, a 128-byte header, scalar queries through ID 50, controller/coverage
TLVs, geometry details and loss payloads. The local decoder accepts versions 1–8;
no recording format version bump is introduced by these additional scalar IDs.

## Additional verified scalar declarations

Fresh recording leases capture kinetic type (query 46), global slow rate (47),
world-move seed (48), current contact mask (49), and current-status contact latch
(50). These reuse the existing scalar TLV and preserve integer precision. Global
values are associated with the selected local object's lease, not per-fighter
measurements. The updated decoder accepts these IDs for format 8 only.

A status contact latch may retain HIT/SHIELD evidence between sampled callbacks,
but has no event count, order, location or target identity. It must never replace
fresh hit confirmation in combat policies. Slow rate is not a simulation clock;
world-move seed is not complete RNG state; kinetic type is not individual energy
state. These declarations still require on-device compatibility verification.

## Recorder retention and loss accounting

`battle_log_max_mib` sets the single preallocated payload budget, including the
128-byte header: 1–24 MiB, default 18. Full recordings truncate without wrapping;
append and enrichment never allocate. The wire format remains version 8.

Only the first detail attachment to a callback sample is retained. Later mapper
polls reusing that sample report rejected query/controller/geometry observations
as explicit losses, rather than silently skipping them. Failed geometry detail
attachments include scope-domain loss counts and copied observation times when
valid; geometry queue drops and unavailable details remain explicit. Ending a
session drains queued local packets; if the queue lock is contended, it marks
incomplete controller loss and discards the old queue on its next acquisition,
never charging those packets to the next match.

## Native-read safety and workload

Attack records are copied only through the pinned 0x54-byte geometry prefix.
The unverified reflectable/absorbable/direct tail is not dereferenced and is
zeroed in copied facts; capability-dependent automatic reflection consequently
remains inactive until that ABI is verified. Geometry-based guard/counter checks
still operate on the prefix.

Identical guard scans share results within one observation, not between game
updates. Guard geometry copies are capped at 32 and counter copies at 64;
counters prioritize nearer fighter roots before spending the bounded budget.
Crowded scenes can therefore remain partially observed rather than performing
hundreds of native transforms/contact solves. Recording-only surface enrichment
is skipped when logging is disabled. These are safety/workload mitigations, not
proof of the cause of any Switch crash or measured on-device frame-time gains.

## Research boundaries

The [pinned skyline-smash bindings](https://github.com/ultimate-research/skyline-smash/blob/d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435/src/cpp.rs)
provide opaque `u64` declarations for grab size/center and hurtbox size/center.
No verified shape layout or selector enumeration was established; they are not
reinterpreted as float/vector data.

The exported collision notification has conflicting return declarations between
binding families. [HDR's notification example](https://github.com/HDR-Development/HewDraw-Remix/blob/8b547ab3378fbe029539402edea2539fe3e8f3ed/fighters/common/src/function_hooks/attack.rs#L373-L417)
hooks a different offset-selected signature and does not prove exhaustive event
coverage. No guessed hook is installed.

[smash-rs clock candidates](https://github.com/WuBoytH/smash-rs/blob/ddacc5e19ccf8616783b6ad29265a99afd59e83b/src/app/sv_information.rs)
include delta frame and remaining time, not a verified simulation-update ID.
[HDR's update integration](https://github.com/HDR-Development/HewDraw-Remix/blob/8b547ab3378fbe029539402edea2539fe3e8f3ed/fighters/common/src/opff/mod.rs#L127-L153)
notes repeated fighter callbacks during status transitions. Callback counters
therefore remain explicitly distinct from simulation frames.

These are bounded callback observations, not full-game reconstruction or complete
controller/native API capture. Missing facts and unknown loss locations remain
unknown; mapped output does not prove ownership, acceptance or attribution.
Source/host checks do not establish Switch ABI, performance or online compatibility.
See [networking](../../../docs/WORKBENCH.md#networking-limitation),
[timing](../../../docs/OBSERVATIONS_AND_TIMING.md) and
[Developer guide](DEVELOPER_GUIDE.md).
