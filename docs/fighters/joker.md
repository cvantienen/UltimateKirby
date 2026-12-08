# Joker

## Configure Joker

This page belongs to profile **`joker`** (`fighter_kinds::JOKER`), not a
roster-position index. Use `[joker.settings]` for overrides and
`[joker.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
The generated snapshot below preserves previously documented choices, defaults
and literal inputs. Recipe text was cross-checked in this audit, but canonical data assets were
not re-read. Check your active file; listed inputs are not runtime guarantees.

Start with [the complete fighter configuration walkthrough](../FIGHTER_CONFIGS.md),
then use [the fighter tuning reference](../FIGHTER_SETTINGS.md) and
[execution/calibration](../FIGHTER_EXECUTION.md). These shared guides explain
units, ranges, current versus startup effects, save/restart, and cancellation.
Choose or edit this fighter's row in Training; activate its configured Ledge
Assist binding to run it. A missing selected timeline produces no fallback move.

### Supplied fighter overrides

This snapshot lists no `[fighter.settings]` overrides. Shared
settings and exact-kind reference facts remain the baseline; this does not mean
every assist is active or every recipe is populated.

### Support and extension boundary

This identity uses the shared file-authored runner, not a dedicated compiled move routine. No standalone Lucina counter, Game & Watch reflector or Kirby-specific follow-up is inherited. Active shared tools have their own eligibility gates; registering a fighter does not bypass them.

To expand this fighter, add a uniquely named option under **`joker`** using
existing actions first. Keep all waits, directional inputs, range checks and
resource assumptions explicit. Do not change `fighter_kind` to another fighter
to borrow a move. New primitives require a reviewed shared executor change;
new character-specific prediction needs a verified native adapter, not only
more sliders. [Rust extension contracts](../FIGHTER_CONFIGS.md#extend-the-rust-code)
explain registration, `Option`, validation and focused tests.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **82** (`joker`). This reference follows the canonical fighter data;
it is not a device-calibration result. Recipe text was cross-checked against approved source files; native data tables
remain a historical snapshot, not newly verified assets or your installed/menu state. No fighter-specific file loads during a match.

## Saved ledge responses

The unified menu starts hidden in every battle; **Minus** opens it. Training enables editing tools in the same menu.
Up/Down selects a row; Left/Right cycles its
choices. Activate the configured Ledge Assist binding to run selected responses; consult Controls for your layout. Bold choices are supplied file defaults, not Rust defaults.

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt**; Up tilt; Forward smash |
| Jump | Nair; Forward air; **Up air**; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | Shield > Nair; Shield > range-checked grab; **Shield > Uair**; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Low smash (spacing) |

These names are shown in the menu exactly as authored in the sequence file.
Input timelines hand back control after their last step; the game decides acceptance.
Selecting a choice never changes native moves, hitboxes, physics or animation speed.

## Saved assist rules

These are saved configuration records, not proof that a trigger is currently admitted.
they are not selected ledge/button recipes. Auto react has one sequence per event;
priority numbers describe dormant legacy rule lists, not live arbitration. `auto_grab` is rejected by the current parser; current automatic grabs require your shield. Vulnerable-ledge punishment is retired.

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up Air | `joker.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up Air | `joker.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up Air | `joker.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up Air | `joker.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `joker.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up Air | `joker.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

These independent game facts do not schedule file inputs. They are inclusive animation-frame spans, not input-to-hit
delays or proof that every phase of a multihit move stays active.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5 / 4–5; 23 total; -- landing |
| Neutral Air | 12 start; active 12–27 / 12–27; 54 total; 8 landing |
| Forward Air | 7/12 start; active 7–8 / 12–14 / 12–14; 47 total; 12 landing |
| Back Air | 7 start; active 7–8 / 7–8; 31 total; 9 landing |
| Down Air | 13 start; active 13–16 / 15–16; 46 total; 11 landing |
| Forward Tilt | 8/13 start; active 8–9 / 13–15 / 8–9 / 13–19; 34 total; -- landing |
| Down Tilt | 8 start; active 8–9 / 10–11 / 12–14 / 8–9 / 10–11 / 12–14; 37 total; -- landing |
| Dash Attack | 6/15 start; active 6–7 / 15–21 / 15–21; 45 total; -- landing |
| Forward Smash | 16 start; active 16–18 / 16–19; 47 total; -- landing |
| Up Smash | 10 start; active 10–14 / 10–14; 51 total; -- landing |
| Down Smash | 12/16 start; active 12–13 / 16–17 / 12–13 / 16–17; 51 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 8–9 |
| Pivot grab | frames 9–10 |
| Standing reach reference | 12.3 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

From the canonical [Fighter Data catalog](../FIGHTER_DATA.md); baseline facts,
not instance modifiers or a replacement for live observations.

| Stat | Fighter data |
| --- | --- |
| Weight | 93 |
| Walk speed | 1.12 |
| Initial dash | 1.9 |
| Run speed | 2.06 |
| Air speed | 1.1 |
| Gravity | 0.127 |
| Fall speed | 1.63 |
| Fast fall | 3.097 |
| Short-hop height | Unknown |
| Full-hop height | Unknown |

## Execution and calibration

Option definitions and input delays come from `fighters/joker.txt`, assembled into the Switch’s `sequences.txt`. Each option
has an explicit `start_delay`; waits between actions are literal native frames.
No compiled fighter recipe, adaptive-hop policy or native move window schedules them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 19 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 25 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 25 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 25 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:22, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 4 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 6 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 5 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:24, release:1, else_facing, opponent_input:a:0:-1:20, release:1, end_facing` |
| Roll / `grab` | 25 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 23 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `drop_nair` | 0 | `short_hop_nair:4` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Drop / `down_smash` | 0 | `face:opponent, down_smash:1` |

Spacing, resource requirements, opponent steering, stage geometry and online
input arrival still affect contact. There is no learned-delay compensation.
Use the [diagnostic result card](../CALIBRATION_CARD.md),
[execution/calibration](../FIGHTER_EXECUTION.md) and the
[roster/data catalog notes](../NON_DLC_ROSTER.md)
before treating an option as reliable in a particular setup.

## Source and edits

Paths are relative to the repository root:

- Registration: `crates/kirby_assist_core/src/fighters/fighter_profiles.rs`.
- Stats and move frames: `data/Ultimate_stats.json`.
- Recipes and overrides: `deployment/ultimate/kirby_assist/fighters/<fighter>.txt`; universal settings/templates: `deployment/ultimate/kirby_assist/sequences.txt`.
- Shared input runner: `crates/kirby_assist_core/src/policies/ledge_trap.rs`.

[Adding a response](../FIGHTER_CONFIGS.md) explains registration and shared helpers.
Recipes are saved file configuration. External file edits need a Smash restart;
Rust/reference-data changes need a separately authorized build/install.
Regenerate from authorized catalog sources after catalog edits; do not treat this
snapshot as a runtime guarantee. The generator reads the data and deployment
assets, so do not run it under a documentation-only scope excluding those paths.

<!-- END GENERATED FIGHTER REFERENCE -->
