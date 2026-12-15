# Fighter settings: complete beginner reference

Supplied-file values below are existing documentation snapshots, not reverified
deployment assets; inspect your active SD file. Rust/parser behavior is source-checked.

Fighter settings are **input-policy estimates**, not edits to Smash's character
parameters. They never enlarge hitboxes, shorten startup, change gravity or force
fighter status. A recipe requesting Down+B still asks Smash to accept Down+B.

## Where values come from

1. Shared settings are resolved from `[settings]` in `configs.toml`; absent keys/section
   use Rust defaults, never `config.txt`; see [configuration](SEQUENCE_FILES.md).
2. The exact native fighter profile supplies grab reference facts. Missing facts
   stay unknown; another fighter is never substituted.
3. `[fighter.settings]` in `fighters/<name>.toml` overrides individual policy values. The stable tuning
   schema below comes from `fighters/fighter_tuning.rs`: `KEYS`, `DEFAULTS`,
   `Tuning::values`, `bounds`, `set` and `visible`.
4. A recipe's explicit ranges, delays and inputs are separate. Editing a tuning
   value does not rewrite an authored `range:20` or `wait:5`.

**Schema fallback is not supplied configuration.** Auto Walk resolves from the
shared settings, then the fighter override. Rust defaults are ON, ledge cap 35%
and spacing cap 49%. Installed files and unsaved menu edits can differ.
Per-fighter pages preserve historical snapshots, not reverified deployment values.

## Edit, apply, save and recover

Open Minus on the configured controller, hold L, and use ZL/ZR to select
**Fighter settings**. Up/Down traverses every visible setting in one continuous
list; Left/Right changes numbers and booleans. The panel scrolls to the selected
row. There are no subgroup menus or Actions required to reach settings.
Value changes are available outside Training and last for the current session.
L+R3 opens Actions for Restore selected setting or Save fighter settings;
Up/Down selects and Right activates. Fighter-setting saves work wherever the local menu is available. Recipe saves/tests
retain Training permissions.
Reset restores the resolved configured baseline, not necessarily Rust defaults.
External file edits require restarting Smash. Battle logs uses a compact,
content-sized read-only page rather than a full-height empty panel.
[Menu commands](CONTROLS.md) / [Save safety](SEQUENCE_FILES.md#in-game-save-safety).

In the text file use the registered profile name, e.g.:

```toml
[lucina.settings]
grab_dodge_lookahead = 7
counter_startup = 6
counter_margin = 10
```

This estimates incoming-grab contact seven frames ahead and saves Lucina's
counter startup/margin estimates. It does not change Lucina's native moves.
Edit an existing section/key rather than duplicating it. Keys and booleans are
case-sensitive; boolean values must be exactly `true` or `false`, not 0/1.
Numeric values must be finite and inside the inclusive bounds. Fractional frame
values are accepted: a “frames” label does not imply an integer parser. Menu increments are navigation steps, not file
quantization: a valid file number need not be a multiple of the increment.
Unknown keys, duplicate keys, NaN/infinity and out-of-range values are rejected.
Zero can be an unknown derived grab fallback even though `grab_range=0` is not a
valid override. Omit the key to keep reference-derived behavior.

## Units and prerequisite rules

- **World units** measure root/reference positions, not pixels or the distance
  between extended hands. X is horizontal, Y vertical; depth is a separate axis.
- **Stick fraction** 0.35 means 35% simulated stick strength, not native speed.
  Auto Walk uses numeric percentages (35 means 35%), not fraction values.
- **Frames** are policy prediction/hold estimates, not native acceptance guarantees.
- **Auto Walk** is one movement-only toggle with separate ledge and spacing caps
  from 0–100%. It caps physical horizontal movement only in the corresponding
  held mode, preserves fine input and vertical input, and never amplifies input.
  Zero is neutral horizontal movement; 100 preserves full physical movement.
  Attack, Special, grab and C-stick attack inputs bypass the cap. Authored recipe
  inputs and automatic spacing-retreat caps are independent.
- **Stand distance** releases eligible outward manual Auto Walk input at a known
  opponent ledge. It does not automatically position the fighter, stop momentum
  or create a platform barrier. Explicit recipe positioning remains available.
- Automatic grabs currently require **your shield**, a vulnerable/grabbable
  front target and an admitted shield-grab recipe. `auto_grab` is a rejected
  retired reaction token. The approach-range key remains parseable/resolvable,
  but cannot enable removed unshielded-grab admission.
- Tilt-facing rows are shown only for Kirby, Yoshi and Lucina. Down defaults true
  for those three; forward/up default false. The supplied Lucina file disables
  all three. The current Tilt face switch must be enabled; side/up C-stick aiming
  requires the game's **Tilt Attack** mapping, which the mod cannot verify.
- Reflect rows are Game & Watch-only; counter rows are Lucina-only for the
  standalone auto-counter path. A current Counter binding
  is a different tool; see [Counter](AUTO_COUNTER.md), [Defense](LEGACY_FEATURES.md#universal-auto-defense).
- Auto Space uses L mode swap + held L, not saved move selectors. It selects a
  directional ground tilt/aerial from target geometry and verified move facts,
  stages grounded direction before A, then retreats. It never jumps for an aerial.
  Retired selector/timing/speed/braking keys are rejected. See [Auto Space](AUTO_SPACING.md).
- DI/SDI preferences are experimental; they are not terrain-aware guarantees.
  [Damage response](TRIP_AND_SDI.md) explains their live gates.

## Tuning schema and accepted keys

The table lists accepted saved keys from `fighters/fighter_tuning/schema.rs`.
Removed walking/range/positioning, counter-startup-toggle and punish/roll keys are
not compatibility overrides. See [migration](SETTINGS_REFERENCE.md#retired-saved-names-require-migration).

`startup` = saved preference; the current switch is separate. `current` = policy
value/estimate available to decisions, subject to the prerequisites above.
“Hidden” means absent from Fighter settings, not rejected by the file parser.
The min/max columns are inclusive; the menu increment does not constrain file decimals.

| Key | Menu label / visibility | Schema fallback or derivation | Accepted range; menu increment | Units | Effect |
| --- | --- | --- | --- | --- | --- |
| `auto_walk_default` | Auto Walk at startup; all fighters | resolved shared auto_walk (Rust true) | true / false; toggle | boolean | startup |
| `auto_walk_ledge_percent` | Auto Walk: ledge stick cap %; all fighters | resolved shared cap (Rust 35) | 0–100; 1 | percent | current |
| `auto_walk_spacing_percent` | Auto Walk: spacing stick cap %; all fighters | resolved shared cap (Rust 49) | 0–100; 1 | percent | current |
| `grab_range` | Grab reach estimate; all fighters | exact fighter standing grab reach; 0 when unknown (0 cannot be saved) | 1–60; 0.5 | world units | current |
| `stand_distance` | Auto Walk: ledge stop distance; all fighters | resolved shared stand_distance (Rust 8) | 1–150; 0.5 | world units | current |
| `grab_dodge_default` | Grab avoidance at startup; all fighters | true | true / false; toggle | boolean | startup |
| `out_of_shield_default` | Automatic grabs at startup; all fighters | true | true / false; toggle | boolean | startup |
| `grab_dodge_lookahead` | Grab dodge forecast frames; all fighters | 6 | 1–8; 0.5 | frames | current |
| `shield_warning_x` | Shield: warning X; all fighters | 24 | 0–100; 0.5 | world units | current |
| `shield_warning_y` | Shield: warning Y; all fighters | 28 | 0–100; 0.5 | world units | current |
| `shield_body_half_width` | Shield: body half-width; all fighters | 6 | 0–40; 0.5 | world units | current |
| `shield_body_height` | Shield: body height; all fighters | 18 | 0–60; 0.5 | world units | current |
| `shield_body_half_depth` | Shield: body half-depth; all fighters | 6 | 0–40; 0.5 | world units | current |
| `shield_forecast` | Shield: forecast frames; all fighters | 5 | 0–10; 0.5 | frames | current |
| `shield_hold` | Shield: release-tail frames; all fighters | 4 | 0–20; 0.5 | frames | current |
| `grab_dodge_padding` | Grab dodge: body padding; all fighters | 2 | 0–30; 0.5 | world units | current |
| `grab_dodge_height` | Grab dodge: height tolerance; all fighters | 8 | 0–60; 0.5 | world units | current |
| `tech_half_width` | Tech probes: half-width; all fighters | 2.5 | 0–30; 0.5 | world units | current |
| `tech_floor_origin` | Tech probes: floor origin Y; all fighters | 1 | 0–40; 0.5 | world units | current |
| `tech_wall_low` | Tech probes: low wall Y; all fighters | 1 | 0–40; 0.5 | world units | current |
| `tech_wall_mid` | Tech probes: middle wall Y; all fighters | 3.5 | 0–40; 0.5 | world units | current |
| `tech_wall_high` | Tech probes: high wall Y; all fighters | 6 | 0–60; 0.5 | world units | current |
| `tech_ceiling_origin` | Tech probes: ceiling origin Y; all fighters | 5 | 0–60; 0.5 | world units | current |
| `tech_floor_padding` | Tech probes: floor extra reach; all fighters | 1.5 | 0–15; 0.5 | world units | current |
| `tech_ceiling_padding` | Tech probes: ceiling extra reach; all fighters | 2 | 0–15; 0.5 | world units | current |
| `crouch_range` | Kirby crouch: proximity X; Kirby only | 45 | 0–150; 0.5 | world units | current |
| `crouch_height` | Kirby crouch: proximity Y; Kirby only | 20 | 0–100; 0.5 | world units | current |
| `shield_scan_x` | Shield: scan X cutoff; all fighters | 96 | 1–300; 1 | world units | current |
| `shield_scan_y` | Shield: scan Y cutoff; all fighters | 96 | 1–300; 1 | world units | current |
| `auto_grab_close_range` | Automatic grab: shielded range; all fighters | standing override/reference if standing and dash references are valid; otherwise 0 | 0–150; 0.5 | world units | current |
| `reflect_default` | Auto-reflect at startup; Game & Watch only | false | true / false; toggle | boolean | startup |
| `reflect_startup` | Reflect: startup frames; Game & Watch only | 6 | 6–30; 1 | frames | current |
| `reflect_margin` | Reflect: early margin; Game & Watch only | 2 | 0–8; 1 | frames | current |
| `reflect_max_hold` | Reflect: maximum hold frames; Game & Watch only | 45 | 6–120; 1 | frames | current |
| `reflect_half_width` | Reflect: body half-width; Game & Watch only | 5 | 1–30; 0.5 | world units | current |
| `reflect_height` | Reflect: body height; Game & Watch only | 16 | 1–60; 0.5 | world units | current |
| `reflect_half_depth` | Reflect: body half-depth; Game & Watch only | 5 | 1–30; 0.5 | world units | current |
| `tilt_turn_down` | Tilt face: down; all fighters | true for Kirby/Yoshi/Lucina; false otherwise | true / false; toggle | boolean | current |
| `tilt_turn_forward` | Tilt face: forward; all fighters | false | true / false; toggle | boolean | current |
| `tilt_turn_up` | Tilt face: up; all fighters | false | true / false; toggle | boolean | current |
| `counter_startup` | Counter: startup frames; Lucina only | 6 | 1–30; 1 | frames | current |
| `counter_margin` | Counter: early margin; Lucina only | 2 | 0–10; 1 | frames | current |
| `counter_half_width` | Counter: body half-width; Lucina only | 5 | 1–30; 0.5 | world units | current |
| `counter_height` | Counter: body height; Lucina only | 16 | 1–60; 0.5 | world units | current |
| `counter_half_depth` | Counter: body half-depth; Lucina only | 5 | 1–30; 0.5 | world units | current |
| `counter_aim_after_activation` | Counter: aim after activation; Lucina only | false | true / false; toggle | boolean | current input aiming only |
| `auto_spacing_minimum_distance` | Spacing: retreat below this gap; all fighters | 15 | 0–150; 0.5 | world units | current |
| `auto_di_default` | Auto DI (experimental); all fighters | false | true / false; toggle | boolean | startup |
| `auto_sdi_default` | Auto SDI (experimental); all fighters | false | true / false; toggle | boolean | startup |
| `auto_spacing_engagement_height` | Spacing: attack engagement height | 12 | 0–100; 0.5 | world units | current vertical root-distance gate |
| `auto_spacing_engagement_range` | Spacing: attack horizontal gap; all fighters | 20 | 0–150; 0.5 | world units | current |
| `auto_spacing_ground_retreat_stick` | Spacing: max ground retreat stick %; all fighters | 1 (100%) | 0–1; 0.01 (menu: 0–100%; 1%) | stick fraction | automatic retreat only; 100% permits full native stick |
| `auto_spacing_air_retreat_stick` | Spacing: max air retreat stick %; all fighters | 1 (100%) | 0–1; 0.01 (menu: 0–100%; 1%) | stick fraction | automatic retreat only; aerial selection/manual drift unchanged |

## What each value changes

The schema table supplies bounds/defaults. Additional interpretation:

- Auto Walk caps only eligible held-mode manual movement. A saved default does
  not force current activation; attacks and explicit recipe positioning bypass it.
- Shield warnings are root-distance estimates; body width/height/depth describe
  your prediction envelope. Scan cutoffs affect startup/recovery warnings;
  active geometry is separate. `shield_hold` is a release tail, cleared on regrab.
- Tech origins/offsets place read-only floor/wall/ceiling probes. Padding adds
  sweep reach; it cannot change native eligibility or lockout.
- Automatic-grab close range applies while you shield, against a vulnerable,
  grabbable front target; enemy shield is unnecessary. It does not start an
  unshielded approach.
- Reflect margin is early allowance, not a wait. `reflect_max_hold` bounds the
  pre-delivery attempt; mapper acknowledgment releases input and native bucket
  startup hands back ownership. It does not hold Oil Panic for the whole budget.
- Tilt helpers adjust physical C-stick intent, not Attack presses. Counter fields
  predict melee contact; `counter_aim_after_activation` permits input aiming
  during an admitted Lucina counter, not native facing/status edits.
- Spacing attacks within horizontal/vertical engagement limits using verified
  move facts. No inward approach is added. After acknowledged A it retreats
  beyond the attack boundary before rearming; ground/air caps affect retreat only.
  A zero cap emits neutral retreat input without disabling ownership.
- Removed punish/roll settings cannot tune current simple-event recipes. DI/SDI
  startup preferences are separate from current switches and never guarantee survival.

## Worked changes and troubleshooting

**Change manual movement, not attack range:** adjust `auto_walk_ledge_percent`
or `auto_walk_spacing_percent`. These cap physical movement only. Tune explicit
recipe ranges/positioning separately; no slider changes native reach.

**Large defender:** increase body half-width or grab padding cautiously, keeping
height/depth realistic. These describe *your* warning envelope. The attacker's
native/reference reach remains separate; your `grab_range` describes your own
grab (and, when you are an observed opponent, your override informs warnings).
Larger envelopes can create false early warnings and waste inputs.

**Counter does nothing:** check Lucina identity, current enable/binding state,
explicit fighter configuration, special readiness, incoming melee evidence and
ownership first. Never lower a startup estimate to pretend the native counter
starts sooner. Supplied Lucina uses startup 6, margin 10, half-width 10, height 17,
depth 6; generic schema fallbacks are 6,2,5,16,5.

**Bucket does nothing:** Game & Watch requires explicit `reflect_default`, native
special readiness, eligible projectile evidence and gauge below 3. Supplied
values are startup 15, margin 8, hold 45, half-width 15, height 16, depth 15;
schema fallbacks are 6,2,45,5,16,5. Predictor horizon is startup + margin + 2,
limited to 40; the estimate never shortens native six-frame startup. Native
bucket confirmation ends input ownership rather than holding B for 45 frames.
See [projectile defense](PROJECTILE_REFLECT.md).

**No attack while Auto Space is held:** confirm Spacing is selected, L is held,
target/state/readiness and verified move facts are usable, and engagement limits
permit the attempt. Retired move-selector/timing/speed/braking keys are rejected;
removing them does not remove the current directional attack path.

## Expand the Rust schema safely

`Tuning([Option<f32>; COUNT])` stores absent/present overrides. `Values([f32; COUNT])`
is a resolved numeric snapshot. `None` means fallback; it is not zero. `usize`
is an array index; all parallel arrays use the same stable index.

For a new input-policy key, append (do not reorder) `KEYS`, `LABELS`, `HINTS`,
its index constant and fallback in `DEFAULTS`, increase `COUNT`, and add bounds.
Classify boolean/frame/menu visibility explicitly. Resolve it into the correct
policy through a typed accessor or `apply`; merely adding a slider does nothing.
Have the configuration/menu owners verify serialization and current/startup
routing. Add focused parser, default, bounds and policy tests in
`tests/unit/fighter_tuning_overrides.rs` and the consuming policy's existing
fixtures. Keep recipes, input simulation and native state separate.
