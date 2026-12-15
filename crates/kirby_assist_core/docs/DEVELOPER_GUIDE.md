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
| `config/`, `sequence_config/`, `settings_menu/`, `runtime/` | Settings, authored tapes, editor and runtime fences |

The crate entry point declares its public groups; `fighters/mod.rs`,
`policies/mod.rs` and `shared/mod.rs` own their child declarations. Physical
policy categories do not add new public namespaces: imports such as
`policies::ledge_trap` remain stable. Runtime gestures, session fences and
Training handoff live in `runtime/{runtime_toggle,session,training_test}.rs`
under the same public paths.

Large responsibilities have local children instead of expanding the entry files:

- Fighter profiles separate presets and spacing; fighter tuning separates its
  schema; Kirby separates Fair and trip follow-ups; native status tables separate
  specials and Final Smash constants.
- Ledge trapping separates attempt state, identity and timeline action helpers;
  reaction rules use only six automatic events with short `EVENT:MAX_X:MAX_Y`
  syntax. Old trigger tokens, long-form reactions and SpotPunish bindings are
  rejected without automatic conversion; rich reaction controls are removed.
  Explicit recipe checks/condition branches and shared native readiness,
  receipts, input ownership and manual handoff remain separate contracts.
- Sequence configuration separates layout and library operations. The portable
  menu separates appearance, bindings, catalog, choices, editor/input, mode editor,
  pages and panel construction.
- Shared controller input/receipts, mapper-hook admission, manual handoff/takeover
  and DI trajectory calculations have dedicated children.

Menu page navigation uses **L + ZL** for the previous top-level page and
**L + ZR** for the next, wrapping across Ledge, Buttons, Reactions & Assists,
Fighter settings, Appearance, and Battle logs. Fighter-setting groups are not
separate top-level pages. **L + D-pad** continues to navigate and edit within
the current page. **L + R3** opens or closes the action selector; ZR no longer
opens it. Within the selector, **L + D-pad Up/Down** highlights an action and
**L + D-pad Right** activates it. Sequence editing, saving, testing, management,
step tools and fighter-setting group changes remain available there.

These are ownership boundaries, not new feature switches or changed controller
schedules. Existing public types are re-exported where an extraction would
otherwise change their import path.

`NativeFighterPose`, explicit opponent predictions and separated tech facts
clarify native/configuration/derived provenance. Some compatibility contexts still
mix fields. Feature Runtime wrappers co-locate policy/output/receipt; they do not
create isolated execution, new locks or universal delivery semantics.

## Execution and extension

The native plugin uses separate observation/mapper callbacks and shared retained
state; portable policy evaluation is not a generic callback coordinator.

Startup loads the embedded fighter catalog, grab references, central settings and
fighter recipes on the joined 2 MiB configuration worker. The native loader only
publishes the resulting configuration/catalog handles, resolves the mapper
signature and fighter-manager symbol, and registers the `common` load callback.
That callback installs the command hook and selected recorder/menu/master systems.
The first validated fighter command callback installs the mapper and optional
attack-source tracking. Command-hook first-entry and trampoline-return messages
are emitted in Standard as well as Diagnostic builds; registration completion is
not evidence that either hook has successfully run. One-shot HID begin/completion
and first-menu-draw messages distinguish worker SDK entry from rendering and
command-hook entry without per-frame logging.

The independent HID readers use the GameCube style bit `0x40`, require the native
connected flag, and allow a disconnected player-one NPad to fall back to handheld
input. Other players never inherit that handheld route. Master/menu worker start
failures are logged; a failed master worker leaves assistance disabled. The
selected-controller standalone mapper still refreshes the match lock while the
runtime is disabled, including when input assistance is disabled in configuration;
this prevents an expired fighter-presence lease from permitting mid-match
reactivation. A master status notice starts its display lifetime only when an ImGui context and valid
display dimensions are available.

Host tests do not certify a console boot. The menu depends on a separate matching
shared ImGui host; rebuilding this plugin does not update that host or resolve its
GPU-resource lifetime/synchronization concerns. A boot stop after startup flags
requires console isolation with the same other plugins, the exact build/game
version, and subsequent hook-entry or fault evidence before assigning a cause.

Never feed assisted output back as next physical input. Propose `ControllerOutput`
and submit an admissible `shared::controller::action_owner::Intent`; matching
mapper delivery and native startup are different evidence. New work needs
admission, reset/cancellation, ownership, handback and receipt wiring. A scenario,
tuning key or parser token alone is not an active feature.

Reuse `shared::timing` with explicit duplicate, stop, transition and invalid-clock
behavior. `simulation_elapsed` requires a supplied real simulation counter.
Use the existing `shared::survival::tech_input::TechInput` scheduler, not an
educational Guard-deadline helper as live tech.

Automatic SDI is input-only and limited to finite victim damage in **0–60% inclusive**;
above 60% (or unknown damage), it releases the stick. Its four-hitstop-frame
flick spacing and nominal eight-unit clearance score are heuristics, not a
measurement of SDI displacement: per-hit/fighter SDI multipliers remain unknown.
DI forecasts omit stage collisions and do not prove survival. Tech floor sweeps
use recent copied acceleration; slopes and moving platforms are not calibrated.
`RawAutoControls` rotates one cardinal mash proposal per distinct eligible policy
tick, never per mapper poll. Exit or disabling mash restarts the cycle, including
same-tick cancellation. Proposals and animation/clatter-clock progress do not
prove delivered mash cadence or quantify native clatter reduction; those require
matched delivery and native countdown evidence. Do not infer a reduction rate.

Combat forecasts must use verified live reads, not assume recording-only fields
or unverified ABI candidates are available to policies. Shield startup warnings
intersect relative movement with the catalog's active windows at the observed
motion rate. Active world-space geometry takes precedence over root estimates;
missing geometry and scan-budget exhaustion warn only for nearby sources, not
all active objects on the stage. Bounded primary attack scans cover slots 0–15.
Grab warnings scale the attacker's catalog reach using its observed native size.
A configured grab-dodge punish requires both mapper delivery of Down+Guard and
subsequent native ESCAPE; an unrelated physical dodge is not a receipt.
Spacing includes native braking distance and opponent advance before treating
retreat as safe; unknown braking cannot establish escape. Intercepting an active
attack requires known startup and recovery timing. Stopped opponents do not
expose advancing vulnerability/recovery deadlines without a verified stop clock.
Counter receipts advance only for the selected target and valid copied progress.
Reflector scans prioritize the locked projectile and do not spend its geometry
budget on competing sources.

Same-update caches must refresh changed support, momentum, settings and target
facts without advancing input pulses. Ledge positioning rechecks floor support;
out-of-shield acquisition prefers current same-ID target facts; unrelated actors
cannot cancel a locked reaction; Kirby Fair includes vertical velocity in its
cached decision.

Out-of-shield grabs and configured backups do not require an opponent attack or shield contact. A
currently vulnerable, grabbable idle/moving opponent with a known actionable
zero deadline is a catch opportunity, not an expired recovery punish. Native
shield/catch or special readiness, grab-facing range/height and projected contact still
apply; catch opportunities may bypass an old shield-hit tail only when no
current threat or shieldstun prevents the input. Configured response timing is
unchanged; this is not a guarantee against an opponent's next action. Attack/dodge recovery punishes
retain their contact deadlines. No unshielded grab is admitted, and mapped
inputs still settle through the existing native receipts.

Configured out-of-shield admission accounts for the shared timeline's compensated
start delay, authored waits and setup pulses, then the identifiable attack's
catalog startup (not the duration of its input hold). Timed movement contributes
its authored bound; observation-dependent movement uses its spatial budget as a
conservative estimate, not a prediction of future controller-induced movement.
The locked target's current vulnerability deadline and relative horizontal and
vertical motion are rechecked during setup and at first attack emission. Copied
same-ID target facts remain usable when no live follow sample is supplied.
After emission, existing mapped-input/native receipts own delivery; emission
alone does not confirm contact. Neither recipe timing nor native physics changes.

Unidentified attacks, raw A inputs (stick amplitude does not establish a
smash/tilt flick), mixed attack/special/grab/jump buttons, horizontal specials,
jump-prefixed attacks, conditional branches, C-stick mode-dependent moves and
missing catalog startup remain best-effort: known setup time can reject an
already impossible window, but unknown startup does not prove a punish. Shield
release, jump setup, controller-induced acceleration, and actual hitbox/hurtbox
intersection are not calibrated here; catalog startup plus linear motion is an
estimate, never an exact future contact or guaranteed combo. No new native
queries or scans are introduced.

These remain predictions against estimated bodies, not exact hurtbox collision
or guaranteed online reactions. No forecast changes native physics or status.

Profiles supply identity/reference facts, not compiled recipes. Parse/validate
catalogs at startup/save time. `[settings]`, fighter overrides and Rust
setting defaults differ. Native startup reads `configs.toml` plus independent
`fighters/<name>.toml`; missing fighter recipes leave empty menus and legacy
combined files are not runtime fallbacks. The central file owns `[settings]`,
`[menu]` and `[template.id]` only. Menu appearance saves merge only `[menu]`,
preserving settings/templates; malformed existing TOML is not overwritten.
Old `config.toml`, `config.txt` and `menu.json` are not read or migrated.
Saved tapes are feature-specific;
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
Small shared integration fixtures live in `tests/support/`; large menu-render
suites live in `tests/menu_render/` under the original integration-test target.
Keeping the existing targets avoids combining unrelated native stub/static state.
Example validation tests also live in `tests/unit/`, included by their example.
The native menu keeps pure layout, glyph normalization and text-cache helpers in
`src/live/settings_menu/{design,presentation_cache}.rs` at the repository root;
portable harnesses exercise these without installing native hooks.

Compatibility APIs are not proof of executable features: reserved
`ScenarioAction::PlaybackSlot`/`RecordingSlot`, hidden-but-loadable built-in tokens remain intact. Removing these requires
an explicit public-API/saved-setting migration decision.

The root native menu delegates derived settings/rules to `cache.rs`, controller
edit/save routing to `input.rs`, and worker reconciliation to `completion.rs`.
Completion checks fighter/recipe identity and saved snapshots, preserving newer
unsaved edits. Save work runs on the serialized worker, not rendering/input
callbacks; mapper maintenance consumes results. Host fixtures cannot certify
Skyline filesystem behavior. The shared production publisher remains in `src/live/settings_menu/publish.rs`;
`tests/menu_render/publisher.rs` includes that exact source, avoiding duplicated
publisher tests or a larger native harness. Controls/appearance belong in user guides.

The root `game_reader` sampler/lease, query/controller collection and v8 recorder
are separate responsibilities from these portable policies and menu models.
See [Telemetry](TELEMETRY.md) for exact wire sizes and incomplete coverage; do not
turn logger metadata into new native scans or a claim of full reconstruction.

For a cross-module refactor, run the existing host targets together after focused
checks:

```sh
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml --offline --all-targets --no-fail-fast
```

Host evidence does not prove device ABI, timing, performance or perfect parity.
Do not build, deploy or upload the Switch plugin as part of host-only validation.
See
[Code map](../../../docs/ARCHITECTURE.md#source-map), [safety](../../../docs/RUNTIME_SAFETY.md)
and [telemetry](TELEMETRY.md).
