# Development

Kirby Assist uses copied native observations to decide which controller inputs to request. It leaves moves, hitboxes, animation rates, physics, and fighter status to Smash.

## Runtime flow

```text
startup catalog → admit local controller and session → collect native facts
→ evaluate policies → choose one input owner → overlay physical input
→ call the native mapper → restore physical input → reconcile delivery
```

The mapper reads the roster and validates the selected controller. Command callbacks report scene presence and can feed the recorder. `src/game_reader/reader.rs` owns baseline acquisition, callback-local snapshot reuse, and selected-controller publication. Recorder and assistance reuse the same fighter facts when their callback or verified tick matches; their update counters still identify separate observations, not guaranteed simulation frames.

Reader publication and recorder acquisition state are callback-thread-local. Other threads cannot read or invalidate that state; the save worker receives copied recordings and atomic lifecycle signals only. Each admitted observation lazily copies its own spatial facts once, sharing them across collectors without querying inactive features or carrying values into another observation. Native reads can re-enter hooks. Copy facts into local contexts, release shared state before native calls, and revalidate identity, scene, and configuration before publishing.

| Responsibility | Source |
| --- | --- |
| Hooks, callback admission, and mapper transaction | `src/live.rs` and `src/live/mapper.rs` |
| Proposal selection, physical overlay, and delivery receipts | `src/live/mapper/{proposals,overlay,delivery}.rs` |
| Native controller layout and restoration | `src/game_reader/controller.rs` |
| Native reads and copied observations | `src/game_reader/` |
| Recording buffers and wire encoding | `src/game_reader/{recording,recording_encoding}.rs` |
| Observation assembly and lazy shared spatial facts | `src/game_reader/acquisition/{snapshot,collection}.rs` |
| Battle update order and cross-feature gates | `src/game_reader/acquisition/decisions.rs` → `evaluate` |
| Fighter-specific observation adapters, policy state and proposals | Core `fighters/{kirby,lucina,game_and_watch}.rs` → `Runtime` |
| Shield timing, manual handback and guard input | Core `assistance/autopilot_guard.rs` → `Runtime::sample_guard` |
| Ledge-trump movement, cancellation and current proposal | Core `assistance/ledge_trump.rs` → `LedgeTrump` |
| Admission, shared state, reset, and Training handoff | `src/live/{config,runtime,state,training}.rs` |
| Policy, shared input, and fighter-specific logic | `crates/kirby_assist_core/src/{assistance,shared,fighters}/` |
| TOML, recipes, and editor state | `crates/kirby_assist_core/src/sequence_config.rs` and `settings_menu/` |
| Menu input routing, resolved settings, and worker results | `src/live/settings_menu.rs` and `src/live/settings_menu/persistence.rs` |
| Menu layout/style and cached presentation | `src/live/settings_menu/{style,presentation,presentation_cache,view}.rs` |
| File worker and appearance preferences | `src/live/settings_menu/{save,preferences}.rs` |
| [Skyline diagnostics](DIAGNOSTICS.md) and trace storage | `src/live/diagnostic.rs` and core `shared/reliability.rs` |
| Fighter IDs, section boundaries and independent TOML validation | `tools/sequences/sequence_sources.py` |
| Draft editing, transfer previews and confirmed writes | `tools/sequences/{fighter_editor,sequence_transfer}.py` |
| Workbench and maintenance tools | `tools/workbench.py`, `tools/workbench_app/`, `tools/workbench_ui/` and `tools/maintenance/` |

Controller-route lookup is owned by `shared/input/native_input.rs` in the core. The menu action dispatcher lives beside the other settings modules in `settings_menu/action_menu.rs`.

## Ownership and delivery

The mapper lifecycle is admission → collect copied tool proposals → select one owner → cancel incompatible work → compose and validate a physical report → run the original mapper → restore physical state → acknowledge copied mapped feedback. Fighter admission and rollback are colocated in `src/live/mapper.rs`; `src/live/mapper/physical_menu.rs` owns controller-only fallback and cannot authorize fighter assistance. A pending delivery slot is reserved before applying a report, and contended feedback is retried before the next poll advances policies. One owner-proposal resolver supplies the selected output, analog metadata, target, and receipt requirements. Post-map feedback carries those requirements with one submission tick; action-specific acknowledgement still distinguishes grab, dodge, up-special, reflector, and counter delivery.

Match replacement and explicit runtime resets share the allocation-preserving reaction reset in `State::reset_reusing_reactions`. Their callers still choose which session, route, and menu fields to retain; reset and temporary preemption are not interchangeable.

Keep native status ownership in `data/fighter_states.tsv` and read-only ground masks, transition terms and work IDs in `data/native_ids.tsv`. The core build script validates these tables and emits typed constants; combat never opens a TSV. Check changes against the pinned skyline-smash revision. These IDs describe observations, not actions.

`recipe_buttons!` in `shared/input/native_input.rs` defines the gameplay button order, HID conversion, saved chord tokens and editor labels together. Keep menu-only controls outside that list. In `settings_menu.rs`, `menu_rows!` lists assists in display order; preserve their explicit IDs when reordering.

Import policies from `kirby_assist_core::assistance`, including `assistance::controller` and `assistance::survival`. Use `config::document` for the shared configuration file. The former `policies`, `shared::{controller, survival}` and `central_config` re-exports have been removed.

`assistance/controller.rs` owns admission, ranking and delivered-sequence protection. `fighters::capabilities` is the registry for specialized policies. Keep fighter-specific decisions in `fighters/`, with per-fighter switches in `data/fighter_settings.tsv`. Resolve tuning from the current fighter only. Held L modes block fresh offensive reactions. Spacing and Turbo yield to deliberate manual actions except for release obligations. Only safety, imminent grab avoidance or invalidation may end delivered playback early. A queued proposal is not proof of delivery.

Reaction event acquisition and action delivery are separate. Preemption may release an acquired event only when its response delivered no action; reconsideration builds a new plan from current native facts, not a resumed old tape. Mapped action delivery or completed playback consumes the event, even if native move acceptance is not confirmed. Deferred delivery feedback must be reconciled before another policy update so contention cannot permit duplicate replay.

Capture mash, tech, DI, and SDI share safety arbitration. Only the selected output gets delivery accounting. A delivered grab that awaits native Catch has special protection. Native Catch, hold, pummel, and throw return control to the player.

A controller request defines pressed buttons, owned/released buttons, and optional stick overrides. An omitted stick keeps physical input available. Verify mapped delivery against a matching session and request. Move startup and contact need separate evidence. Retain physical edge history on cancellation so a held input does not replay.

## Clocks and lifecycle

| Clock or fence | Use |
| --- | --- |
| Session, fighter identity, and settings epoch | Reject work for stale routes, stocks, or configuration |
| Observation sequence and age | Admit only fresh copied snapshots |
| Mapper poll and mapped receipt | Account for delivery on the selected controller |
| Native motion progress and rate | Spend authored input duration as motion advances |
| Hitstop and control readiness | Preserve or cancel according to the active policy; duplicate observations spend no frames |

A callback need not equal a simulation frame. Keep deadlines and freshness distinct. Unknown scope, stale facts, interrupted state, or invalid timing should hand control back conservatively. Avoid blocking, synchronous file I/O, or steady-state allocation during combat processing.

## Change workflow

1. Reproduce with a specific fighter, controller, mode, configuration, and input sequence.
2. Locate the owning layer and separate observation, admission, ownership, mapped delivery, and native acceptance.
3. Change the smallest owning path. For a new proposal, wire eligibility, expiration, cancellation, handback, and delivery confirmation together.
4. Preserve save identities, parser limits, defaults, and held-input release behavior. Menu persistence reconciles the submitted snapshot. Later drafts remain dirty.
5. Run the relevant offline check. Leave build packaging, uploads, and console verification as separate operations.

## Verification

Run `cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml -- --format terse` to see progress by binary. To isolate a slow suite, add `--test live_menu` before `--` and `--test-threads=1` after it, replacing `live_menu` with the affected suite. `battle_recorder` owns the recorder loss tests; `menu_render` imports production recorder status without running those tests again.

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --lib shipped_fighter_reactions
cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --lib settings_menu
cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --test live_menu
cargo skyline check
RUSTFLAGS='-Z unstable-options --cfg skyline_std_v3' cargo +skyline-v3 check --offline --lib \
  --features diagnostic -Zbuild-std=std,panic_abort -Zunstable-options -Zjson-target-spec \
  --target "$HOME/.cargo/skyline/aarch64-skyline-switch.json"
```

Run the Standard check first to create the target file. The installed Skyline check command does not accept features, so the Diagnostic check invokes Cargo directly.

Sequence syntax lives in `sequence_config/parser/actions.rs`; host migration uses `parser/legacy.rs`, while live saves use `toml_format/persist.rs`. Recording writers are generated from `tools/workbench_app/recording_sections.tsv`. Construct the corresponding named row and call `.write()`; the schema determines byte order, not the order of fields in the initializer.

The `live_menu` and `per_fighter_auto_cache` host tests share `crates/kirby_assist_core/tests/support/menu_host.rs` but run in separate binaries. Host tests and replays check deterministic policy behavior. Switch compilation checks integration. Use offline device testing for actual ABI, timing, and move acceptance. Verify `include_str!` source-contract assertions after moving files.

## Documentation maintenance

Keep each topic in one primary page and update `mkdocs.yml` when paths change. Use the existing docs environment or install `requirements-docs.txt` into a local virtual environment. Run these local checks after editing.

```sh
.venv-docs/bin/python -m mkdocs build --strict
python3 tools/maintenance/update_fighter_docs.py --check
.venv-docs/bin/python tools/maintenance/update_cheatsheets.py --check
```

The fighter generator needs Python 3.11+ and reads the registered TOML files and canonical stats. Rebuild the reference tables and the standalone syntax sheet by omitting `--check`. Keep authored fighter notes outside the generated roster markers. Publish only reviewed changes and request external uploads or pushes separately.
