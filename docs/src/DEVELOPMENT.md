# Development

Kirby Assist uses copied native observations to decide which controller inputs to request. It leaves moves, hitboxes, animation rates, physics, and fighter status to Smash.

## Runtime flow

```text
Game Reader: native battle hooks → copied observations → optional TCP stream
Kirby Assist: validate observations → evaluate policies → choose one input owner
→ overlay physical input → call the native mapper → restore input → reconcile delivery
```

Game Reader starts independently of TCP. Only copied data reaches the network worker. Before exposing a sample to Assist or observers, the mapper checks Ready-Go, Training mode, fighter identity and freshness. If the check fails, the physical input still reaches the native mapper.

A confirmed stage or Training change starts a new generation even if no menu callback ran between matches. The mapper and recorder track their generations separately. The verified global tick limits cache reuse. It does not measure simulation progress during hitstop or pauses. The publication update identifies a particular mapper sample. Elapsed time limits its age.

The final route probe runs after policy evaluation and before the temporary overlay reaches the native controller. The reader checks local ownership, Ready-Go, stage, Training, mode and any verified tick. A failed check restores the copied report, abandons the delivery and leaves all controls with the game. During clock warm-up the reader can acquire fresh data in the current callback only.

| Responsibility | Source |
| --- | --- |
| Native battle hooks, observation capture and TCP (`libgame_reader.nro`) | `crates/game_reader/` |
| Policy integration, menu and controller overlays (`libkirby_assist.nro`) | `crates/kirby_assist/src/live/` |
| Proposal selection, physical overlay, and delivery receipts | `crates/kirby_assist/src/live/mapper/{proposals,overlay,delivery}.rs` |
| Trip and first-hit forward-air follow-ups | Core `fighters/kirby.rs` → `Runtime` |
| Shield timing, manual handback and guard input | Core `assistance/autopilot_guard.rs` → `Runtime::sample_guard` |
| Ledge-trump movement, cancellation and current proposal | Core `assistance/ledge_trump.rs` → `LedgeTrump` |
| Admission, shared state, reset, and Training handoff | `crates/kirby_assist/src/live/{config,runtime,state,training}.rs` |
| Policy, shared input, and fighter-specific logic | `crates/kirby_assist_core/src/{assistance,shared,fighters}/` |
| TOML, recipes, and editor state | `crates/kirby_assist_core/src/sequence_config.rs` and `settings_menu/` |
| Menu input routing, resolved settings, and worker results | `crates/kirby_assist/src/live/settings_menu.rs` and `crates/kirby_assist/src/live/settings_menu/persistence.rs` |
| Menu layout/style and cached presentation | `crates/kirby_assist/src/live/settings_menu/{style,presentation,presentation_cache,view}.rs` |
| Fighter file saves | `crates/kirby_assist/src/live/settings_menu/save.rs` |
| Fighter IDs, section boundaries and independent TOML validation | `tools/sequences/sequence_sources.py` |
| Draft editing, transfer previews and confirmed writes | `tools/sequences/{fighter_editor,sequence_transfer}.py` |
| Workbench and maintenance tools | `tools/workbench.py`, `tools/workbench_app/`, `tools/workbench_ui/` and `tools/maintenance/` |

`crates/game_reader_api/src/input.rs` defines controller routing. Game Reader validates the native wrapper and copies the physical report. Assist checks the selected player against that report. Menu actions live in `crates/kirby_assist_core/src/settings_menu/page_controls.rs`.

## Ownership and delivery

The mapper lifecycle is admission → collect copied tool proposals → select one owner → cancel incompatible work → compose and validate a physical report → run the original mapper → restore physical state → acknowledge copied mapped feedback. Fighter admission and rollback are colocated in `crates/kirby_assist/src/live/mapper.rs`; `crates/kirby_assist/src/live/mapper/physical_menu.rs` owns controller-only fallback and cannot authorize fighter assistance. A pending delivery slot is reserved before applying a report, and contended feedback is retried before the next poll advances policies. One owner-proposal resolver supplies the selected output, analog metadata, target, and receipt requirements. Feedback uses the submission tick. A grab, spot dodge or up-special needs its own mapped confirmation before it gains protection. A held counter sends a Down+B pulse and checks for down-special startup on a later observation. A partial input can consume a reaction event without confirming the action.

Match replacement and explicit runtime resets share the allocation-preserving reaction reset in `State::reset_reusing_reactions`. Their callers still choose which session, route, and menu fields to retain; reset and temporary preemption are not interchangeable.

Keep native status ownership in `crates/game_reader_api/schema/fighter_states.tsv` and read-only ground masks, transition terms and work IDs in `crates/game_reader_api/schema/native_ids.tsv`. The SDK build script validates these tables and emits typed constants; combat never opens a TSV. Check changes against the pinned skyline-smash revision. These IDs describe observations, not actions.

`mapper_bits!` in `game_reader_api/src/input.rs` maps HID buttons to native button positions. `recipe_buttons!` in `shared/input/native_input.rs` defines gameplay button order, saved chord tokens and editor labels. Keep menu-only controls outside that list. In `settings_menu.rs`, `menu_rows!` lists assists in display order; preserve their explicit IDs when reordering.

Import policies from `kirby_assist_core::assistance`, including `assistance::controller` and `assistance::survival`. Only fighter documents and optional templates are deployable; gameplay defaults are compiled in. The former `policies`, `shared::{controller, survival}` and `central_config` re-exports have been removed.

`assistance/controller.rs` owns admission, ranking and delivered-sequence protection. Keep helpers universal by default. Use observed reach, timing and configured values for spacing and shield grabs, not named fighter exceptions. Only Kirby has dedicated trip and first-hit forward-air follow-ups. Use the catalog’s defensive startup for the Y counter hold. The old toggle maps to normal input. Manual down-special actions remain available. Resolve tuning from the current fighter only. Manual input can pause walking and Turbo. A ready spacing poke takes control for its press and release. A shield-drop response retains its reservation through neutral release. Dedicated ledge playback reserves its own response. Protect delivered sequences from all competing modes, including safety and grab avoidance. Keep native interruption, session and authored termination checks. Confirm mapped delivery before protecting a proposal.

Reaction event acquisition and action delivery are separate. Preemption may release an acquired event only when its response delivered no action; reconsideration builds a new plan from current native facts, not a resumed old tape. Mapped action delivery or completed playback consumes the event, even if native move acceptance is not confirmed. Deferred delivery feedback must be reconciled before another policy update so contention cannot permit duplicate replay.

Capture mash, tech, DI, and SDI share safety arbitration. Only the selected output gets delivery accounting. Only a mapped Catch edge starts grab protection. Expire it on native progress or interruption. Filter unsafe follow-ups before ranking so an eligible shield can still win. Native Catch, hold, pummel, and throw return control to the player.

A controller request defines pressed buttons, owned/released buttons, and optional stick overrides. An omitted stick keeps physical input available. Verify mapped delivery against a matching session and request. Move startup and contact need separate evidence. Training diagnostics keep the last three distinct pre-selection waits separate from priority losses, mapping failures and startup results. Retain physical edge history on cancellation so a held input does not replay.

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

For quick iteration, select `--test policy`, `--test delivery`, or `--test catalog`. Filter by the original module name, e.g. `cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --test policy punish_grab_handoff::`. These targets share stateless fixtures; keep native stubs and allocator-sensitive tests isolated.

Run `cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml -- --format terse` for the full suite. Use `cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --no-run --timings` to separate build time from test execution. Profile Game Logger with `python3 -m pytest -q tools/tests/workbench/test_workbench_battle.py --durations=5`.

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --lib shipped_fighter_reactions
cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --lib settings_menu
cargo test --offline --manifest-path crates/kirby_assist_core/Cargo.toml --test live_menu
(cd crates/kirby_assist && cargo skyline check)
(cd crates/game_reader && cargo skyline check)
```

Sequence syntax lives in `sequence_config/parser/actions.rs`; host migration uses `parser/legacy.rs`, while live saves use `toml_format/persist.rs`. Recording writers are generated from `crates/game_reader_api/schema/recording_sections.tsv`. Construct the corresponding named row and call `.write()`; the schema determines byte order, not the order of fields in the initializer.

The `live_menu` and `per_fighter_auto_cache` host tests share `crates/kirby_assist_core/tests/support/menu_host.rs` but run in separate binaries. Host tests and replays check deterministic policy behavior. Switch compilation checks integration. Use offline device testing for actual ABI, timing, and move acceptance. Verify `include_str!` source-contract assertions after moving files.

## Documentation maintenance

Edit pages and downloads in `docs/src/` and update `docs/mkdocs.yml` when paths change. MkDocs writes generated files to `docs/site/`. Use **Docs** in [Workbench](WORKBENCH.md) to preview the site. From the repository root, set up the environment once:

```sh
python3 -m venv .venv-docs
.venv-docs/bin/python -m pip install -r docs/requirements-docs.txt
```

Repeat the install command after changes to `docs/requirements-docs.txt`. Material for MkDocs uses system fonts and local assets. Edit `docs/src/theme.css` for site-wide colors and components. PyMdown provides highlighted code, tabs, icons and collapsible notes. The minify plugin compresses rendered pages at build time. Preview with `.venv-docs/bin/python -m mkdocs serve -f docs/mkdocs.yml`.

Run these local checks after editing. Use Python 3.11+ for Workbench and its tests. In a development environment with pytest and Node.js, check upload and destination behavior with `python3 -m pytest -q tools/tests/workbench/test_workbench_gui.py -k 'upload or destination or verify_does_not'`.

```sh
.venv-docs/bin/python -m mkdocs build --strict -f docs/mkdocs.yml
python3 tools/maintenance/update_fighter_docs.py --check
.venv-docs/bin/python tools/maintenance/update_cheatsheets.py --check
```

The fighter generator needs Python 3.11+ and reads the registered TOML files and canonical stats. The recipe export includes hold-to-counter bindings and manual recipes. The exports omit retired toggles and counter or reflector tuning. Rebuild the reference tables and the standalone syntax sheet by omitting `--check`. Keep authored fighter notes outside the generated roster markers. Publish only reviewed changes and request external uploads or pushes separately.

## Reader boundary

`crates/game_reader/src/` owns native hooks, scene sampling, controller snapshots and TCP. `crates/game_reader_api/` owns the v7 callback layout and recording schema. Assist subscribes at `common` load; the reader never looks up an Assist symbol. A valid local mapper sample pushes a bounded roster, stage and local timing. Check actor presence and pose validity independently. A zero object ID can be valid.

`crates/kirby_assist/src/reader_client.rs` owns the callback lease and `snapshot()` is the single supplemental battle acquisition path. `crates/kirby_assist/src/live/evaluate/` derives automatic gates and follow-ups from copied observations; `crates/kirby_assist/src/live/controller.rs` applies and restores temporary controller overlays. `crates/kirby_assist/src/reader_client/` owns targeting, geometry forecasts and readiness. `crates/kirby_assist_core/src/bridge/facts.rs` resolves opponent identity and motion timing for live decisions and host tests. Assist keeps policy settings and recipes local. Only Assist embeds and queries the fighter database. `game_reader_api::facts::Probe` contains the frame identity, object ID and one typed observation. Probes are process-local only, never accepted over TCP. A rejected probe invalidates the current proposal. The reader owns the mapper trampoline, not the controller writes. Other mods can use `game_reader_observe_v7` without taking the exclusive mapper slot. Never mix ABI versions.

Run `cargo test --offline --manifest-path crates/game_reader_api/Cargo.toml` for SDK tests, and `cargo test --offline --manifest-path crates/game_reader/Cargo.toml --features workbench-tests` for reader capture, transport, configuration and Workbench wire tests. Omit `--features workbench-tests` outside this checkout to run without Python or Workbench. Run the core suite separately for policies and paired integration.
