# Runtime architecture

Kirby Assist converts read-only match observations into simulated controller
inputs for the selected local human fighter. It never changes native status,
physics, hitboxes, move definitions or animation rates.

## One update

```text
startup catalog/settings → actor/controller/session admission
→ callback-local native reads → copied facts and feature proposals
→ freshness/publication fences → ownership arbitration
→ temporary input overlay → original native mapper → restore physical memory
→ matching delivery acknowledgment
```

`src/live.rs` installs hooks and coordinates the native mapper transaction.
`src/game_reader/live/observation.rs` and `src/live/mapper.rs` retain the ordered
observation and delivery pipelines. The portable `AssistRuntime` is an example/host adapter
loop, not a complete model of those separate live callbacks.

## Boundaries and current owners

| Boundary | Physical source location |
| --- | --- |
| Callback-local `FrameReads`, observation facade and roster | `src/game_reader/live/game_reads/` |
| Identity, opponents, stage and threats | `src/game_reader/live/game_reads/observations/` |
| Configuration, retained state, reset, Training and master switch | `src/live/session/` |
| Native controller layout/history/restoration | `src/game_reader/controller.rs` |
| Counter, reflection, hitboxes and ATTACK source tracking | `src/game_reader/live/defense/` |
| Damage and native tech prediction | `src/game_reader/live/survival/` |
| Kirby native follow-up adapter | `src/live/fighters/kirby_followups.rs` |
| Portable policy, configuration, observations and decisions | `crates/kirby_assist_core/src/` |

See [Code map](CODE_MAP.md) for physical files versus public module paths.

<a id="3-publish-through-the-shared-state-boundary"></a>
## Retained state and publication

`src/live/session/state.rs::State` has explicit `session_route`, `delivery`, `combat`,
`survival` and `presentation` groups under one shared mutex. Feature `Runtime`
wrappers group policy state, current output and associated receipt bookkeeping;
they do not introduce independent locks or fully isolated feature execution.

Observation setup copies settings and fences, releases the lock for native
reads, then revalidates before publishing. Session tickets, settings epochs,
observation sequences, mapper ticks and request age reject different stale-work
cases. Native reads can re-enter hooks: the mutex is not an atomic engine snapshot.
Atomics carry narrow gates; startup `OnceLock` data can contain deliberately
mutable synchronized catalogs.

## Configuration and output

Startup reads `sd:/ultimate/kirby_assist/config.toml` and independent
`fighters/<name>.toml` files. Missing fighter files leave empty menus, not
compiled response recipes. `[universal.settings]`, fighter overrides and Rust
setting defaults are distinct; legacy combined files are not runtime fallbacks.
External edits require restarting Smash. Explicit Training saves use a serialized
worker and a separately consumed live result, not an all-files/disk/runtime transaction.

The root menu delegates derived settings/rules to
`src/live/settings_menu/cache.rs`, controller edits/save requests to `input.rs`,
and snapshot-aware worker result
reconciliation to `completion.rs`. Rendering and persistence remain separate.
A successful save of an earlier snapshot does not mark newer edits saved.

`src/game_reader/` owns baseline sampling, callback-local leases, auxiliary
queries, controller copies and the bounded v5 battle logger. Recording is separate
from assistance admission and adds no native scans for its query/loss extensions.
It retains observations, not a full game reconstruction; see the
[recording contract](WORKBENCH.md#battle-recordings).

Policies propose controller output; [ownership](ACTION_OWNERSHIP.md) selects
admissible work. The mapper temporarily updates coherent physical-input fields,
runs the original mapper outside the composing lock, restores those fields and
fences post-map adjustments/receipts. Restoration is explicit, not crash-safe
`Drop` rollback. Rejecting a receipt cannot undo a mapper call already made.

## Limits

Native/configuration/derived pose and tech values are separated, with explicit
prediction structures; compatibility contexts still mix some responsibilities.
Physical regrouping preserves public paths and lifecycle contracts, not proof
of perfect behavioral parity. Host checks and compilation are not device
verification. See [timing](OBSERVATIONS_AND_TIMING.md),
[safety](RUNTIME_SAFETY.md) and [development](DEVELOPMENT.md).
