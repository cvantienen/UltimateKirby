# Core developer guide

The core contains portable configuration, copied observations, policy state and
logical controller decisions. It installs no Skyline hooks and owns no native
pointers. Repository paths below distinguish physical files from public modules;
[Development](../../../docs/DEVELOPMENT.md) owns the change workflow.

## Rust/API essentials

- A module is a namespace, not a thread. `#[path]` selects a physical file without
  changing the declared public path; no legacy crate-root aliases remain.
- Structs group facts/state; enums distinguish outcomes. `Default` does not mean
  enabled, valid or available.
- `Option` preserves absence: stick `None` means no override, `Some([0,0])`
  requests neutral; unknown deadlines are not due-now zero.
- `Result` preserves failure context. Locks and parsing can fail; do not panic
  or substitute enabled defaults in callbacks.
- `Copy` retains plain values, not native lifetime validity. `Clone` can allocate.
  `&mut` is exclusive borrowing; action ownership is a separate gameplay contract.
- `unsafe`/`repr(C)`/offset assertions document source assumptions, not executable
  compatibility or permission to change native fighter state.

## Current layout

| Physical group under `src/` | Public path / contract |
| --- | --- |
| `policies/{movement,defense,ledge,execution,reactions,generic}/` | Existing `policies::<feature>` declarations |
| `shared/input/live_input.rs`, `manual_controls.rs` | `live_input`, `manual_controls` |
| `shared/input/native_input.rs` | `shared::native_input` |
| `shared/controller/{action_owner,mode_rules,fighter_capabilities}.rs` | `shared::controller::<child>` |
| `shared/observations/`, `shared/timing.rs`, `shared/survival/` | Copied facts, clocks and survival policy |
| `fighters/` | Exact-kind data, tuning/statuses and unique policies, including `ganondorf.rs` |
| `config/`, `sequence_config/`, `settings_menu/`, `runtime/` | Settings, authored tapes, editor and generic runner |

`NativeFighterPose`, explicit opponent predictions and separated tech facts
clarify native/configuration/derived provenance. Some compatibility contexts still
mix fields. Feature Runtime wrappers co-locate policy/output/receipt; they do not
create isolated execution, new locks or universal delivery semantics.

## Execution and extension

The generic `AssistRuntime` reads human input, context and observation, evaluates
`AssistEngine` and writes a decision. Missing human input means no write; retaining
adapters need a watchdog. Missing context/observation with human input writes
physical input. The native plugin instead uses separate observation/mapper
callbacks and shared retained state.

Never feed assisted output back as next physical input. Propose `ControllerOutput`
and submit an admissible `shared::controller::action_owner::Intent`; matching
mapper delivery and native startup are different evidence. New work needs
admission, reset/cancellation, ownership, handback and receipt wiring. A scenario,
tuning key or parser token alone is not an active feature.

Reuse `shared::timing` with explicit duplicate, stop, transition and invalid-clock
behavior. `simulation_elapsed` requires a supplied real simulation counter.
Use the existing `shared::survival::tech_input::TechInput` scheduler, not an
educational Guard-deadline helper as live tech.

Profiles supply identity/reference facts, not compiled recipes. Parse/validate
catalogs at startup/save time. `[universal.settings]`, fighter overrides and Rust
fallbacks differ; `config.txt` is not read. Saved tapes are feature-specific;
there is no universal confirmed-combo backend.

## Checks and maintenance

```sh
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml --offline --test shared_observations
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml --offline --test action_ownership
```

Reference commands only: pick the existing target/filter matching the task.
Private `tests/unit/` bodies are included library tests, not standalone integration
targets. Native exact-source harnesses supply stubs and retain menu suite ownership
through `owned_menu_tests!`; do not duplicate suites or publicize private helpers.

Save work runs on the serialized worker, not rendering/input callbacks. SD writes
use allocation/verification/rollback contracts, but host fixtures cannot certify
Skyline filesystem behavior. Menu dimensions/appearance and save controls belong
in their user guides, not this API overview.

No checks/builds ran for this refresh. Existing host/build evidence does not prove
device ABI, timing, performance or perfect parity. See
[Code map](../../../docs/CODE_MAP.md), [safety](../../../docs/RUNTIME_SAFETY.md)
and [telemetry](TELEMETRY.md).
