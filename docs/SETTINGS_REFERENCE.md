# Settings and modes: a beginner's configuration guide

Supplied-file values below are existing documentation snapshots, not reverified
deployment assets; inspect your active SD file. Rust/parser behavior is source-checked.

This guide explains **where a setting belongs, when it takes effect, and how to
change or extend it safely**. You do not need to know Rust to edit a saved text
configuration. You do need a new plugin build to change executable Rust code;
editing a source file does not update an already installed plugin.

Kirby Assist requests controller input. A setting can change a prediction,
selection, or requested stick/button; it cannot change native hitboxes, physics,
move speed, invincibility, damage, or whether Smash accepts the request.

## 1. Understand the four configuration layers

| Layer | Source | Takes effect |
| --- | --- | --- |
| Shared startup settings | `[settings]` in `SD:/ultimate/kirby_assist/configs.toml` | Restart after external edits; routing and shared preferences |
| Fighter tuning | `[fighter.settings]` in `fighters/<name>.toml` | External edit: restart. Training: explicit save/publication; startup rows remain future-match preferences |
| Recipes / rules | `[fighter.slot.id]` in fighter TOML; `[template.id]` in `configs.toml` | External edit: restart. Training drafts are in memory until explicitly saved |
| Match choices | Menu ON/OFF and selected responses | Immediate when admitted; reset at confirmed match end, not stock loss |

Appearance preferences are `[menu]` in the same `configs.toml`. Menu appearance
saves update only that table, preserving `[settings]` and templates. Malformed
existing configuration is not overwritten. Old `config.toml`, `config.txt` and
`menu.json` are unsupported and are not read or automatically migrated. For all
appearance keys and their bounds, see the [menu appearance reference](SEQUENCE_SYNTAX_CHEATSHEET.md#menu-appearance-settings).

Shared settings come only from `configs.toml`; absent keys/section use Rust defaults.
Neither `config.txt` nor legacy `sequences.txt` is read. Missing fighter TOML
leaves that fighter's recipe catalog empty, never compiled response tapes. Supplied tech/DI/SDI are ON while Rust
fallbacks are OFF; installed files, fighter overrides and current switches can differ.

## 2. Make a first safe text edit

1. Close Smash; back up the active file before replacing it.
2. Edit one exact key under `[settings]` or `[fighter.settings]`.
   Recipe `actions` belongs in neither settings section; strings require TOML quotes. Preserve unrelated text.
3. [Validate](SEQUENCE_FILES.md#validate-before-installing), install the reviewed
   configuration, then restart. Text edits do not require a plugin rebuild.
4. Test a repeatable Training case; distinguish mode ON, requested input and native acceptance.

```toml
[settings]
enabled = true
player_index = 0
control_layout = "default"
auto_mash = false
auto_tech = false
auto_di = false
auto_sdi = false
```

Omitted keys use Rust defaults; this defines no recipes.

## 3. Units and vocabulary

- **Frames:** a duration or deadline interpreted by the consuming policy. Native
  animation progress, a simulation frame ID, mapper updates and wall-clock
  milliseconds are not interchangeable. See [Observations and timing](OBSERVATIONS_AND_TIMING.md).
- **World units:** distances between observed reference positions. Increasing a
  reach estimate permits farther attempts; it does not lengthen a real grab.
- **Stick strength:** normalized input magnitude. `0.35` is partial stick input,
  not a 35% modification to the game's movement speed.
- **Startup default:** the value used to initialize a new session. It is not
  necessarily the current match's toggle.
- **Admission:** the checks that decide whether an enabled tool may propose
  input now. ON is permission to consider a tool, not an instruction to attack
  every frame.
- **Ownership:** a selected input request can reserve specific controls or a
  release frame. Other tools do not simply add all their buttons together.
- **Dormant:** retained source/model logic without a production caller.
- **Unsupported saved name:** rejected by ordinary unknown-key, header, or built-in
  validation. Retired-name special cases and automatic migrations are removed.

## 4. Shared settings reference

The following keys are accepted by the current `LiveConfig` parser. Quote TOML
string values; booleans/numbers are not strings. Values in
“Rust fallback” apply only when a key is absent from the chosen shared source.
“Supplied” describes the repository's documented shared-section snapshot, not a
promise about a user's installed SD card.

### Installation, routing and input layout

| Key | Rust fallback | Supplied | Accepted value / meaning |
| --- | --- | --- | --- |
| `enabled` | `true` | `true` | Boolean. `false` prevents startup hook installation; changing it requires restart. The outside-battle runtime gesture is a separate temporary switch |
| `player_index` | `0` | `0` | Integer `0..7`: physical local controller identity, not fighter-manager position or Arena participant number. The old `npad_id` alias is rejected |
| `decision_trace_enabled` | `false` | Not reverified | Collects assist decision timing and mapped controller feedback in memory. |
| `battle_log_enabled` | `true` | `true` | Samples battle state from mapper and fighter callbacks. Saves binary logs to `sd:/ultimate/kirby_assist/battle_logs` after a confirmed inactive phase. Coverage depends on callback timing. |
| `battle_log_max_mib` | `18` | Not reverified | Integer `1..24`; capture-size limit in MiB, including the header |
| `diagnostic_assistance_enabled` | `false` | Not reverified | Boolean. Diagnostic-only assistance switch |
| `diagnostic_menu_enabled` | `false` | Not reverified | Boolean. Diagnostic-only menu switch |
| `diagnostic_master_switch_enabled` | `false` | Not reverified | Boolean. Diagnostic-only master switch |
| `diagnostic_recording_enabled` | `false` | Not reverified | Boolean. Diagnostic-only recording switch |
| `diagnostic_attack_tracking_enabled` | `false` | Not reverified | Boolean. Diagnostic-only attack tracking switch |
| `control_layout` | `default` | `default` | `default` or `brother`, case-insensitive values. Selects translation of canonical assisted inputs; does not alter Smash's saved control profile |
| `takeover` | `false` | `true` | Boolean. Allows the active raw mash/tech helper to release relevant physical controls. It does not make every feature own every input |
| `sequence_input_delay_frames` | `0` | omitted → `0` | Integer `0..120`. Explicit sequence queue compensation; no automatic network-delay measurement or guaranteed online synchronization |

Use [Controls](CONTROLS.md#controller-mapping) before changing layout. A valid
configuration cannot verify that the game's C-stick is set to Tilt Attack.

### Mash, tech and damage-stick assistance

| Key | Rust fallback | Supplied | Accepted value / meaning |
| --- | --- | --- | --- |
| `auto_mash` | `false` | `false` | Boolean. Enables analog-direction requests in supported native clatter states; not ordinary attack-button spam |
| `auto_tech` | `false` | `true` | Boolean. Enables collision prediction and eligible Guard-edge scheduling; does not force a tech |
| `tech_cooldown_frames` | `40` | `40` | Unsigned 16-bit integer `0..65535`. Parser storage limit, not the game's native lockout; lowering it cannot bypass eligibility |
| `tech_lookahead_frames` | `3` | `5` | Finite number `1..5`. Prediction horizon used by native collision queries, not a guaranteed successful-tech window |
| `auto_di` | `false` | `true` | Boolean. Enables automatic DI preference; fighter `auto_di_default` can override it |
| `auto_di_mode` | `survival` | `survival` | Exact lowercase `survival`, `adaptive`, or `escape`. Adaptive is retained compatibility behavior; consult the current [DI/SDI guide](DI_SDI.md) |
| `auto_di_survival_speed` | `3` | `3` | Finite number `0.1..30`. Survival-mode threshold/tuning, not native velocity modification |
| `auto_sdi` | `false` | `true` | Boolean. Enables supported SDI stick requests; fighter `auto_sdi_default` can override it |
| `auto_spot_dodge` | `true` | `true` | Boolean. Shared grab-dodge startup preference; fighter `grab_dodge_default` can override it |

Read [Auto-tech](AUTO_TECH.md), [Analog mash](ANALOG_MASH.md),
[DI/SDI](DI_SDI.md), and [Grab dodge](GRAB_DODGE.md) for gates, timing,
manual-input interaction and tuning trade-offs. The integer parser accepting a
value is not evidence that every extreme is useful.

### Physical tilt and Kirby follow-ups

| Key | Rust fallback | Supplied | Accepted value / meaning |
| --- | --- | --- | --- |
| `auto_turn_tilts_active` | `false` | omitted → `false` | Boolean for the shared physical-tilt correction path. Historical misspelling `auto_turn_tilit_active` is rejected; migrate to this key |
| `auto_turn_tilts_c_stick_tilt_mapping` | `false` | Not reverified | Boolean. Declares that the game's C-stick mapping is Tilt Attack; does not change the saved control profile |
| `auto_turn_tilts` | all directions OFF | omitted → all OFF | Directions separated by commas, spaces or `\|`: `down`/`d`/`dtilt`, `forward`/`side`/`f`/`ftilt`, `up`/`u`/`utilt`; `none` or `off` disables. Empty or unknown selections are errors. Distinct from fighter `tilt_turn_*` settings |
| `down_tilt_trip_smash` | `true` | `true` | Boolean. Permits the supported confirmed-trip follow-up path, not a guaranteed trip or hit |
| `kirby_fair1_smash` | `true` | `true` | Boolean. Permits Kirby's first-Fair-hit follow-up logic; later Fair hits are not equivalent triggers |

The fighter menu's Tilt face switch and directional overrides are a separate
configuration layer. Use [Fighter settings](FIGHTER_SETTINGS.md) for current
per-fighter controls and [Kirby Fair confirm](KIRBY_FAIR_CONFIRM.md) for evidence
and cancellation requirements.

### Shared ledge, Auto Walk and turbo settings

These keys supply base ledge settings. Fighter `[fighter.settings]` values and
saved response choices remain separate. There is no shared `actions` field.

| Key | Rust fallback | Supplied | Accepted value / meaning |
| --- | --- | --- | --- |
| `autopilot_shield` | `true` | `true` | Boolean. Permits approximate incoming-attack defense during effective ledge assistance |
| `ledge_trap` | `false` | `true` | Boolean. Base ledge enablement; held helper activation and current menu state also participate |
| `ledge_drop_defense` | `true` | `true` | Boolean. Enables the selected generic drop response; not a native invincibility change |
| `auto_walk` | `true` | Not reverified | Boolean. One movement-only toggle for held ledge and spacing modes |
| `auto_walk_ledge_percent` | `35` | Not reverified | Finite `0..100`; manual horizontal stick cap in held ledge mode |
| `auto_walk_spacing_percent` | `49` | Not reverified | Finite `0..100`; manual horizontal stick cap in held spacing mode |
| `ledge_stand_distance` | `8` | `10` | Finite `2..15` world units from the known ledge stance |
| `ledge_grab_button` | `R` | `R` | `R`, `L`, or `ZL`, case-insensitive. Canonical grab mask for supported older helper callers; explicit tapes have their own button masks |
| `turbo_walk_strength` | `0.45` | `0.35` | Finite `0.05..0.6` facing creep strength for the assigned Turbo t-bag helper |

Auto Walk preserves vertical/fine input and bypasses attacks, Special, grabs and
C-stick attacks. It does not position automatically or modify authored recipes.
Fighter overrides and automatic spacing-retreat caps are separate. See
[Ledge trap](LEDGE_TRAP.md) and [Turbo controls](TURBO_CONTROLS.md).

### Removed compatibility

<a id="retired-saved-names-require-migration"></a>

The loader reads only split `configs.toml` / fighter TOML; neither legacy
`sequences.txt` nor `config.txt` is a runtime source. Unsupported
shared/fighter keys, headers and built-ins fail ordinary validation, never silent
ignore or automatic migration. Edit old files explicitly before restart:

| Retired saved form | Current action |
| --- | --- |
| Shared `ledge_trap_range`, `ledge_trap_vertical_range`, `ledge_follow_range`, `ledge_follow_vertical_range`, `ledge_distance_agnostic`, `ledge_manual_spacing`, `ledge_walk_strength`, `ledge_auto_position`, `ledge_move_strength` | Remove; use Auto Walk for held-mode manual caps and explicit recipe positioning/ranges |
| Fighter `walk_strength`, `horizontal_range`, `vertical_range`, `follow_range`, `follow_vertical_range`, `move_strength`, `manual_spacing`, `auto_position`, `use_range_limits`, `counter_default`, `auto_grab_dash_range` | Remove; use current Auto Walk/recipe settings and Counter binding, not an automatic migration |
| Recipe `auto_tilt` and seven saved punish/roll tuning keys | Remove; preserve useful explicit inputs in supported recipes; long-form reactions are rejected |
| `npad_id` | Use `player_index` (physical controller 0–7) |
| `auto_turn_tilit_active` | Use `auto_turn_tilts_active` |
| `tech_debug`, `ledge_throw_outward`, old cadence/combo/duck/turbo/ledge-selector keys | Remove; no same-name compatibility or guaranteed replacement |
| Fighter `auto_spacing_ground_move` / `auto_spacing_aerial_move` and their startup/active/reach/height/commitment fields | Remove; held-L Spacing now selects directional attacks from geometry and verified move facts |
| Fighter spacing speed/drift/braking and `auto_defense_*` keys | Remove; tune current engagement/retreat caps instead; universal Defense is dormant |
| `builtin=short_hop` | Use an explicit `actions=short_hop:1` recipe |
| `builtin=auto_spacing` / `auto_spacing_toggle` | Use L mode swap + hold L |
| `builtin=auto_defense_hold` / `auto_defense_toggle` | Remove; active ledge guard/OOS are distinct tools |
| Trigger-binding `l/r/zl/zr` (including `lz/rz`) and `universal.x/y` headers | Move meaningful actions to supported fighter X/Y/D-pad/L3/R3 rows |
| Old Up mode-swap assignment | Resolve conflicting saved slots explicitly; no automatic Up→R3 rewrite |

`mode`/`activation` remains bounded compatibility grammar, not current generic
button-to-mode admission; preserve useful actions in supported recipes.
Reaction grammar is strictly `EVENT:MAX_X:MAX_Y` for the six supported `auto_*`
events, plus disabled `off:MAX_X:MAX_Y` (not bare `off`). Disabled recipes
omit `reaction` on save. Old trigger tokens, seven/eight-field reactions and SpotPunish bindings
are rejected. The Rule schema has only trigger, maximum range and height fields;
there are no rich reaction settings, RollRead/SpotPunish rows or reaction-toggle
controls. Enable the relevant assist family separately.

## 5. Which guide covers each mode?

| Feature or menu concept | How it is configured | Detailed guide |
| --- | --- | --- |
| Ledge trap / five ledge choices | Match toggle or fixed/assigned ledge helper, saved ledge recipes, fighter Auto Walk stop/caps and explicit recipe positioning | [Ledge trap](LEDGE_TRAP.md), [Ledge menu](LEDGE_MENU.md) |
| Auto-tech | Shared startup preference and current mode; fighter collision probes | [Auto-tech](AUTO_TECH.md) |
| Auto-mash | Shared preference and current mode; takeover affects physical inputs | [Analog mash](ANALOG_MASH.md) |
| DI / SDI | Shared preferences and fighter startup overrides | [DI/SDI](DI_SDI.md) |
| Idle crouch / Tilt face | Supported posture mode and fighter directional settings | [Input recipes](INPUT_RECIPES.md) |
| Simple roll/spot/air-dodge reactions | Auto react and saved short-form event recipes; rich reaction grammar is rejected | [Reaction rules](REACTION_RULES.md) and feature guides |
| Grab dodge + punish | Startup/current switch, incoming-grab estimates and optional after-dodge recipe | [Grab dodge](GRAB_DODGE.md) |
| Out of shield | Startup/current switch and supported saved shield responses | [Out of shield](OUT_OF_SHIELD.md) |
| Auto-Spacing & Attack | L mode swap + hold L; tune engagement/retreat settings | [Auto-spacing](AUTO_SPACING.md) |
| Counter | Select current Counter built-in; Lucina-only readiness and tuning | [Auto-counter](AUTO_COUNTER.md) |
| Auto Defense (dormant) | Former held-defense policy has no production caller; migrate retired bindings | [Auto Defense](LEGACY_FEATURES.md#universal-auto-defense) |
| Projectile reflect | Supported fighter switch/reflect settings; no generic universal counter recipe | [Projectile reflect](PROJECTILE_REFLECT.md) |
| Ledge trump | Assign its button built-in; not the retired ledge-trump mode | [Ledge trump](LEDGE_TRUMP.md) |
| Turbo t-bag | Retained saved helper, not a fresh picker entry; creep strength | [Turbo controls](TURBO_CONTROLS.md) |
| Training test / diagnostics | Training editor; read-only Battle logs status. Historical UDP telemetry/calibration delivery is absent | [Training monitor](TRAINING_MONITOR.md), [Calibration](CALIBRATION_CARD.md) |

The built-in token `normal` labels **Default**. Empty R3 uses L mode swap;
other empty slots use Default. Saved explicit defaults and manual recipes take
precedence. Use literal `short_hop:1` for explicit short-hop input. Supplied
Bowser/Yoshi/Lucina retired helper entries were migrated to `normal`, preserving
their prior inert Normal parser semantics rather than adding jump/spacing inputs.

The menu can contain compatibility identities that are no longer offered as
normal configurable button modes. Do not infer support merely from an enum or
parser token. The current menu, parser validation and live admission path must
all agree.

## 6. Save from Training without losing work

Hold physical L for menu commands; L+ZR opens contextual Actions. Edit, test,
Save and wait for completion. Busy saves are rejected, not queued. A displayed
edit is not disk persistence. [Exact menu controls](LEDGE_MENU.md) and
[save transactions](SEQUENCE_FILES.md#in-game-save-safety) are canonical.

Save a recipe **as startup default** when you want it selected in a
new session; ordinary current-match selection alone is not a permanent default.
Save fighter tuning for numeric/boolean settings. Do not assume editing a
`*_default` setting immediately flips every related live switch. Keep Smash open
until the save completes. Do not overwrite the SD file from a computer while an
in-game save is working; conflict/backup recovery checks are not a substitute
for avoiding concurrent edits.

## 7. Extend a setting in Rust: the beginner checklist

1. Identify an input-policy consumer before adding a setting.
2. Add its typed field/default, exact parser key and finite/range validation.
   `LiveConfig` is physically in core `src/shared/input/live_input.rs`; its public
   API remains `kirby_assist_core::live_input`.
3. Wire publication and consumption; no per-frame parsing, allocation, blocking I/O
   or extra native queries. Menu-editable values also need rows and serialization.
4. Add focused parser/policy tests in the owning module's existing suites.
5. Keep serialized keys stable; document units, bounds, activation and defaults.
   Fighter tuning additionally requires aligned key/default/bounds/menu/save arrays.

See [fighter tuning](FIGHTER_SETTINGS.md#expand-the-rust-schema-safely) and
[sequence extensions](SEQUENCE_FILES.md#rust-beginner-extending-the-grammar-or-editor-safely).
Neither source edits nor host checks update an installed plugin or verify Switch ABI/online timing.

## 8. Diagnose a setting that seems to do nothing

- Verify the **active SD file**, section and exact spelling, not just a local
  source copy. Shared settings must be in `[settings]` in `configs.toml`; neither
  `config.txt` nor `sequences.txt` is read.
- Distinguish a stored startup default from a current match switch.
- Confirm the controlled fighter supports that helper and the assigned button
  is not currently consumed by visible-menu navigation.
- Check admission: grounded/readiness/target/clock/visibility/range/ownership
  gates can correctly suppress an enabled feature.
- Check whether the key is compatibility-only or whether a missing recipe
  leaves the tool with no action to execute.
- Verify actual controller mappings and separate requested input, mapped input,
  native startup and a real hit/capture/tech outcome.
- For source changes, verify the installed artifact was rebuilt separately.
  Host tests cannot prove Switch ABI compatibility or online timing.
