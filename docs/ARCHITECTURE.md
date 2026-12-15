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
observation and delivery pipelines. The native runtime uses separate observation and mapper callbacks; no generic
adapter loop represents that lifecycle.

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

See the [source map](#source-map) below for physical files versus public module paths.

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

Startup reads `sd:/ultimate/kirby_assist/configs.toml` and independent
`fighters/<name>.toml` files. Missing fighter files leave empty menus, not
compiled response recipes. `[settings]`, fighter overrides and Rust
setting defaults are distinct; legacy combined files are not runtime fallbacks.
The central document owns only `[settings]`, `[menu]` and `[template.id]`;
fighter sections remain independently owned. Menu appearance saves merge only
`[menu]`, preserve settings/templates and refuse malformed existing TOML. Old
`config.toml`, `config.txt` and `menu.json` are not read or migrated.
External edits require restarting Smash. Explicit Training saves use a serialized
worker and a separately consumed live result, not an all-files/disk/runtime transaction.

The root menu delegates derived settings/rules to
`src/live/settings_menu/cache.rs`, controller edits/save requests to `input.rs`,
and snapshot-aware worker result
reconciliation to `completion.rs`. Rendering and persistence remain separate.
A successful save of an earlier snapshot does not mark newer edits saved.

`src/game_reader/` owns baseline sampling, callback-local leases, auxiliary
queries, controller copies and the bounded v8 battle logger. Recording is separate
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

## Source map

Paths here are repository-relative. Physical folders organize responsibility;
Rust `#[path]` declarations can preserve a different public module path.

### Native adapter

| Physical file/group | Responsibility |
| --- | --- |
| `src/lib.rs`, `src/live.rs` | Entry point, hook setup and mapper transaction |
| `src/game_reader/{mod,baseline,coordinator,cached,queries}.rs` | Native facade, bounded baseline sampling and synchronous read leases |
| `src/game_reader/{sampling,objects,recording,recorder}.rs` | Copied sample schemas, bounded objects, v8 wire format and single-buffer writer |
| `src/game_reader/live/observation.rs`, `observation/` | Admission, collection, evaluation and publication |
| `src/live/mapper.rs`, `mapper/` | Fresh input, proposals, ownership, overlay and acknowledgment |
| `src/game_reader/live/game_reads/frame.rs` | Callback-local `FrameReads` cache |
| `src/game_reader/live/game_reads/observations.rs` | Facade preserving observation entry points |
| `src/game_reader/live/game_reads/observations/{identity,opponents,stage,threats}.rs` | Scoped read-only queries |
| `src/game_reader/live/game_reads/fighter_roster.rs` | Bounded identities, local human/controller route |
| `src/live/session/{config,state,runtime,training,master_switch}.rs` | Startup, retained groups, lifecycle and gates |
| `src/game_reader/controller.rs` | Native controller ABI, input history and explicit restoration |
| `src/game_reader/live/defense/{counter,reflect,hitboxes,attack_sources}.rs` | Native defensive observations and source tracker |
| `src/game_reader/live/survival/{damage,tech}.rs` | Launch facts and bounded contact prediction |
| `src/live/fighters/kirby_followups.rs` | Native Kirby-to-core follow-up contexts |
| `src/live/settings_menu.rs` | Per-fighter selections and menu orchestration |
| `src/live/settings_menu/{cache,input,completion}.rs` | Derived settings/rules, edit/save routing and identity/snapshot-aware results |
| `src/live/settings_menu/{menu,save,preferences}.rs`, `menu/` | Rendering, serialized persistence and appearance preferences |
| `src/game_reader/native.rs` | Native declarations/ABI boundary |

`live::frame`, `live::state`, `live::controller` and other existing native
module names remain; moving a file does not add hooks or change callback order.

### Portable core

All paths below start at `crates/kirby_assist_core/src/`.

| Physical owner | Public module examples |
| --- | --- |
| `policies/movement/` | `policies::{auto_spacing,posture}` |
| `policies/defense/` | `policies::{autopilot_guard,defense_response,out_of_shield,spot_dodge}` |
| `policies/ledge/` | `policies::{ledge_trap,ledge_trump}` |
| `policies/execution/` | `policies::{grab_handoff,move_input}` |
| `policies/reaction_rules.rs`, `policies/reaction_rules/` | `policies::reaction_rules` |
| `shared/input/{live_input,manual_controls,native_input}.rs` | `live_input`, `manual_controls`, `shared::native_input` |
| `shared/controller/{action_owner,mode_rules,fighter_capabilities}.rs` | `shared::controller::{action_owner,mode_rules,fighter_capabilities}` |
| `shared/observations/`, `shared/timing.rs`, `shared/survival/` | Copied facts, progress and survival policy |
| `fighters/` | Exact-kind data/profiles/statuses and character-specific policies |
| `config.rs`, `sequence_config/` | Settings/schema validation, split TOML catalogs and authored tapes |
| `settings_menu.rs`, `settings_menu/` | Portable choices, bindings, pages, panel and editor state |
| `runtime.rs`, `runtime/` | Master gestures, session fences and Training tests |

`LedgeSpot` is owned by `policies/ledge/ledge_trap.rs`; the former standalone
`ledge_position.rs` is removed. Contact handling is folded into
`policies/defense/out_of_shield.rs`, not a separate `contact.rs`. Sequence action
parsing lives in `sequence_config/actions.rs`.
Settings-menu publication remains in `src/live/settings_menu/publish.rs`. The
shared production publisher is included directly by `tests/menu_render/publisher.rs`;
retaining it avoids duplicating tests or requiring a larger native harness. Recording wire types belong to root `game_reader`, not
a core telemetry service.

There are no legacy crate-root compatibility aliases. Preserved paths such as
`live_input` are explicit declarations, not duplicated implementations.
Prediction and native-pose structures make fact provenance clearer, but retained
compatibility contexts are not completely separated. Runtime wrappers co-locate
feature state/output/receipts without making all features independent.

### Reading and tests

Follow one trigger through configuration → observation → policy → state/reset
→ ownership → mapping/receipt. Start with [Development](DEVELOPMENT.md) and the
core guide `crates/kirby_assist_core/docs/DEVELOPER_GUIDE.md`;
avoid treating a declared module as live wiring.

Private tests under each package's `tests/unit/` are included in production
module test scopes. Use a library name filter, not `--test` for a nested unit
file. Public integration targets live directly under `tests/`; native harnesses
provide stubs rather than running Switch hooks.

<a id="loader-stack-headroom"></a>
### Loader stack headroom

The native loader has a 64 KiB stack. Full startup configuration loading uses
one joined 2 MiB-stack worker before hook installation, with boxed publication.
Failure leaves the plugin uninstalled; the worker/temporary storage then exits.
Profiles are constructed individually, not as a bulk array of full profiles.
These bounds are startup protections, not ongoing workers or device certification.
