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

## Snapshot-only decision boundary

The capture transaction finishes native collection before constructing a
`BattleSnapshot`: copied contexts, bounded candidate facts, known statuses and an
optional guard-progress clock. `src/live/decisions.rs` evaluates all five policy
families from this read-only snapshot. The decision context contains no native
accessor or `FrameReads`; status and guard-clock consumers cannot initiate reads.
The native query layer rejects auxiliary acquisition while the scoped
`SnapshotOnlyLease` is active, including nested evaluation and unwind.

Publication still checks the session ticket, settings/observation sequence,
selected object and exact mapper tick before changing policy state. Capture and
mapped delivery are separate phases; mapped receipts are not native acceptance.
No simulation-frame identity, cross-frame dirty-value reuse or atomic engine
snapshot is implied. Live baseline and decision snapshots do not require a
recording buffer or successful file save. The fixed independent capture profile
collects supported baseline surfaces, stocks and attack-observed weapon/item
snapshots regardless of assistance or recording switches. File storage remains
optional. Weapon/item snapshots carry matching generation/update/time and are
revoked by a nonblocking atomic invalidation fence.
Recent baseline reuse revalidates local lifecycle status and identity rather than
allowing a pre-death sample to authorize assistance. This adds a status check,
not a second combat capture.

Capture copies counter/reflector admission, follow targets, DI geometry cache,
tech enablement and pending follow-up demand once before native collection.
Collectors no longer reacquire the assistance mutex independently for those
values; publication fences still reject settings/session changes afterward.

## Independent bounded capture profile

`src/game_reader/capture_profile.rs` defines fixed acquisition scope.
`src/game_reader/capture.rs` prefetches common facts inside the selected mapper's
sample lease, before assistance admission: clatter, hit status, motion metadata,
applicable movement parameters, consumed guard states, damage launch/work values,
capture links and grounded support rays. These reads do not depend on enabled
assistance modes. Missing motion, invalid lifecycle or expired leases do not
authorize additional reads. Baseline scheduling retains its existing approximate
60 Hz reuse interval; auxiliary capture runs per accepted mapper lease. Neither
is a verified simulation-frame clock or a background timer.

`CaptureLease` limits auxiliary acquisition to 512 native reads, including at
most 128 ray queries, 32 attack-geometry getters and 64 joint probes. Exact cached
scalar/ray queries do not spend another acquisition slot. Identity/lifecycle
validation and baseline reads are outside these auxiliary counts. Exhaustion
marks the capture incomplete and prevents fresh assistance publication; it is
not evidence of a safe floor or an absent attack. Scoped metrics expose actual
acquisition counts and exhaustion; profile-added baseline/object reads have a
separate counter. These are read counts, not measured CPU timings.

Support rays retain exact origin, displacement and passable arguments, matching
the existing two-sided momentum-aware ground checks. Parameterized collision
forecasts still run within the same bounded capture transaction. Their arguments
and configured thresholds cannot be replaced by one universal floor-safe value.

The independent profile adds work when modes/logging are OFF. It does not yet
replace all feature-conditioned collection: specialized forecasts, selected
follow targets and tuning-dependent geometry remain demanded by copied policy
state. Those remaining paths share the acquisition budget and never run during
decision evaluation. Do not claim a fully mode-independent raw geometry snapshot,
complete object enumeration, dirty-frame optimization or device-certified timing.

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
