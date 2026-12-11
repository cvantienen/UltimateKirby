# Source map

Paths here are repository-relative. Physical folders organize responsibility;
Rust `#[path]` declarations can preserve a different public module path.

## Native adapter

| Physical file/group | Responsibility |
| --- | --- |
| `src/lib.rs`, `src/live.rs` | Entry point, hook setup and mapper transaction |
| `src/game_reader/{mod,baseline,coordinator,cached,queries}.rs` | Native facade, bounded baseline sampling and synchronous read leases |
| `src/game_reader/{sampling,objects,recording,recorder}.rs` | Copied sample schemas, bounded objects, v5 wire format and single-buffer writer |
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

## Portable core

All paths below start at `crates/kirby_assist_core/src/`.

| Physical owner | Public module examples |
| --- | --- |
| `policies/movement/` | `policies::{auto_spacing,posture}` |
| `policies/defense/` | `policies::{autopilot_guard,defense_response,out_of_shield,spot_dodge}` |
| `policies/ledge/` | `policies::{ledge_position,ledge_trap,ledge_trump}` |
| `policies/execution/` | `policies::{grab_handoff,move_input}` |
| `policies/reactions/` | `policies::reaction_rules` |
| `policies/generic/` | `policies::{assist,tools}` |
| `shared/input/{live_input,manual_controls,native_input}.rs` | `live_input`, `manual_controls`, `shared::native_input` |
| `shared/controller/{action_owner,mode_rules,fighter_capabilities}.rs` | `shared::controller::{action_owner,mode_rules,fighter_capabilities}` |
| `shared/observations/`, `shared/timing.rs`, `shared/survival/` | Copied facts, progress and survival policy |
| `fighters/` | Exact-kind data/profiles/statuses and character-specific policies |
| `fighters/ganondorf.rs` | Grounded Flame Choke release/contact helpers |
| `config/`, `sequence_config/` | Settings/schema validation, split TOML catalogs and authored tapes |
| `settings_menu.rs`, `settings_menu/` | Portable choices, bindings, pages, panel and editor state |
| `runtime.rs`, `runtime/` | Master gestures, session fences and Training tests |

The generic `AssistRuntime` belongs to `policies::assist`; it is not the native
callback coordinator. Recording wire types belong to root `game_reader`, not a
core telemetry service.

There are no legacy crate-root compatibility aliases. Preserved paths such as
`live_input` are explicit declarations, not duplicated implementations.
Prediction and native-pose structures make fact provenance clearer, but retained
compatibility contexts are not completely separated. Runtime wrappers co-locate
feature state/output/receipts without making all features independent.

## Reading and tests

Follow one trigger through configuration → observation → policy → state/reset
→ ownership → mapping/receipt. Start with [Development](DEVELOPMENT.md) and the
core guide `crates/kirby_assist_core/docs/DEVELOPER_GUIDE.md`;
avoid treating a declared module as live wiring.

Private tests under each package's `tests/unit/` are included in production
module test scopes. Use a library name filter, not `--test` for a nested unit
file. Public integration targets live directly under `tests/`; native harnesses
provide stubs rather than running Switch hooks.

<a id="loader-stack-headroom"></a>
## Loader stack headroom

The native loader has a 64 KiB stack. Full startup configuration loading uses
one joined 2 MiB-stack worker before hook installation, with boxed publication.
Failure leaves the plugin uninstalled; the worker/temporary storage then exits.
Profiles are constructed individually, not as a bulk array of full profiles.
These bounds are startup protections, not ongoing workers or device certification.
