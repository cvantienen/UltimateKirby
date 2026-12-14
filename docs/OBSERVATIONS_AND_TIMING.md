# Observations and timing

## Native collection

`src/game_reader/live/game_reads/frame.rs::FrameReads` lazily reuses copied facts within one
validated callback. It can seed status/motion clocks and roster from the current
`game_reader` sample lease; otherwise queries use callback-local caching/read-through.
It is not retained as a later callback's cache. Its bounded identity cache retains
no native pointers and does not make sequential engine reads atomic. Extra
identities read through rather than silently replacing cached fighters.

`src/game_reader/live/game_reads/observations.rs` is the facade over `observations/{identity,opponents,
stage,threats}.rs` and `fighter_roster.rs`. Readiness, contact, transition and
hit-confirmation queries remain demand-driven; do not cache permissions across
callbacks. Resolve active objects and validate identity/team before native reads.
Reaction metadata can remain demanded during a held-mode boundary so a neutral
ledge completion or an admitted spacing reaction can use the same observation's
copied facts. Collection does not grant attack admission: publication still checks
ownership, capture, stop and session fences. No second native scan is added for
handoff, and unknown contact/terrain/multiplier evidence stays unknown.

## Facts versus estimates

Native pose, configuration, derived pose and tech values have distinct structures;
`NativeFighterPose` and `OpponentPredictions` make provenance explicit. Retained
compatibility contexts still contain mixed fields. A prediction is not an
observed future pose, exact hurtbox or successful action.

Current indexed attack records are copied immediately and transformed by the
shared native `defense/hitboxes.rs` adapter. Existing endpoint-sentinel, radius
scaling and capability-byte assumptions are not executable-certified facts.
Configured body bounds, linear sweeps, catalog active windows and root grab
reach remain estimates. Unknown/invalid geometry is not harmless empty space.

The bounded ATTACK source tracker sees observed weapon/item attacks, not every
object allocation. Its software generation cannot identify all same-ID reuse or
ownership transfers. Counter, reflection and guard retain distinct admission and
scan budgets; sharing conversion does not make their scans atomic or equivalent.
No verified per-part hurtbox enumeration or read-only future-pose evaluator is
claimed. Never advance native motion to predict geometry.

## Clock reference

| Clock/fence | Use | Not proof of |
| --- | --- | --- |
| Native motion frame/rate | Motion-local deadlines and progress | Every simulation update |
| Scenario-active age | Generic rule delay/pulse | Native acceptance |
| Mapper tick | Exact publication/delivery identity | Game time |
| Wall time | Request expiry and route leases | Frame-perfect/online delay |
| Session ticket/settings epoch/observation sequence | Reject stale work | Native allocation generation |

`motion_progress` divides same-motion delta by the previous rate and distinguishes
initial, duplicate, advanced, transition, rewind and invalid samples. Callers own
initial/transition allowances, stop handling and timeout policy. Do not add own
and opponent clock deltas; a permitted locked-opponent fallback replaces the
clock. Missing/changed/stopped samples rebase or cancel according to the feature.
`simulation_elapsed` needs a genuinely supplied simulation counter.

Input requests retain the 35 ms lifetime plus exact-tick checks; the 250 ms
fighter/controller lease is separate. Neither wall-time bound is a gameplay
clock. Tapes do not backfill missed taps or learn network-delay offsets.

## Tech and diagnostics

`src/game_reader/live/survival/tech.rs` supplies bounded floor/wall/ceiling forecasts;
core `shared/survival/tech_input.rs::TechInput` schedules Guard release/press and
matching mapper acknowledgment. Reserved launch is pending movement during
hitstop, not actual displacement. Airborne motion alone does not authorize tech.

The native v5 battle logger retains bounded callback observations, typed auxiliary
query results, physical/final mapped controller copies where available, and loss/
coverage metadata. It is not a UDP stream, result-card service or simulation-frame
recorder. Query/controller timestamps are observation times; loss ranges do not
synthesize missing frames. Controller mapping is not native acceptance, and a
whole-body hit status or attacker-entry read is not an attribution ledger.

For calibration, distinguish requested, mapped and observed native behavior.
Missing facts remain unknown: recordings cannot establish exact collision, system
heat or every reason Smash rejected input. See the
[wire/coverage contract](WORKBENCH.md#battle-recordings),
[Workbench](WORKBENCH.md), [Calibration](CALIBRATION_CARD.md) and
[safety](RUNTIME_SAFETY.md).

## Evidence and extensions

Use the callback-local cache for new reusable facts; keep argument-dependent
queries scoped. Test duplicates, hitstop, changed rates/motions, invalid clocks,
identity loss, budget exhaustion and rejected delivery at the owning boundary.
Historical test counts/failures are not a current baseline. Host/build
verification is not Switch compatibility, native timing or perfect behavior-parity
certification.
