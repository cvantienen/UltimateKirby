# Dark Pit

## Configure Dark Pit

This page belongs to profile **`dark_pit`** (`fighter_kinds::DARK_PIT`), not a
roster-position index. Use `[dark_pit.settings]` for overrides and
`[dark_pit.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

To expand this fighter, add a uniquely named option under **`dark_pit`** using
existing actions first. Keep all waits, directional inputs, range checks and
resource assumptions explicit. Do not change `fighter_kind` to another fighter
to borrow a move. New primitives require a reviewed shared executor change;
new character-specific prediction needs a verified native adapter, not only
more sliders. [Rust extension contracts](../FIGHTER_CONFIGS.md#extend-the-rust-code)
explain registration, `Option`, validation and focused tests.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **31** (`dark_pit`). This reference follows the canonical fighter data;
it is not a device-calibration result. Recipe text was cross-checked against approved source files; native data tables
remain a historical snapshot, not newly verified assets or your installed/menu state. No fighter-specific file loads during a match.

## Saved ledge responses

The unified menu starts hidden in every battle; **Minus** opens it. Training enables editing tools in the same menu.
Up/Down selects a row; Left/Right cycles its
choices. Activate the configured Ledge Assist binding to run selected responses; consult Controls for your layout. Bold choices are supplied file defaults, not Rust defaults.

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt**; Up tilt; Bow f-smash |
| Jump | **Nair**; Forward air; Up air; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Up-smash**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Hop dair (near); Low smash (spacing) |

These names are shown in the menu exactly as authored in the sequence file.
Input timelines hand back control after their last step; the game decides acceptance.
Selecting a choice never changes native moves, hitboxes, physics or animation speed.

## Saved assist rules

These are saved configuration records, not proof that a trigger is currently admitted.
they are not selected ledge/button recipes. Auto react has one sequence per event;
priority numbers describe dormant legacy rule lists, not live arbitration. `auto_grab` is rejected by the current parser; current automatic grabs require your shield. Vulnerable-ledge punishment is retired.

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `dark_pit.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up Smash | `dark_pit.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up Smash | `dark_pit.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up Smash | `dark_pit.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `dark_pit.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up Smash | `dark_pit.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

These independent game facts do not schedule file inputs. They are inclusive animation-frame spans, not input-to-hit
delays or proof that every phase of a multihit move stays active.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5; 25 total; -- landing |
| Neutral Air | 4/7/10/13/16/19/22/25 start; active 4–5 / 7–8 / 10–11 / 13–14 / 16–17 / 19–20 / 22–23 / 25; 54 total; 14 landing |
| Forward Air | 11/14/18 start; active 11–12 / 14–15 / 18–19; 46 total; 12 landing |
| Back Air | 10 start; active 10–12; 40 total; 8 landing |
| Up Air | 10/13/16/19/22 start; active 10–12 / 13–15 / 16–18 / 19–21 / 22–23; 40 total; 14 landing |
| Down Air | 10 start; active 10 / 11–12; 36 total; 12 landing |
| Forward Tilt | 10 start; active 10–14; 39 total; -- landing |
| Up Tilt | 6/15 start; active 6–8 / 15–16; 32 total; -- landing |
| Down Tilt | 6 start; active 6–7; 25 total; -- landing |
| Dash Attack | 7 start; active 7–9; 38 total; -- landing |
| Forward Smash | 10/21 start; active 10 / 21–22; 54 total; -- landing |
| Up Smash | 6/7/10/18 start; active 6 / 7 / 10 / 18; 51 total; -- landing |
| Down Smash | 5/18 start; active 5–6 / 18–20; 40 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 9–10 |
| Pivot grab | frames 10–11 |
| Standing reach reference | 13.0 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

From the canonical [Fighter Data catalog](../FIGHTER_DATA.md); baseline facts,
not instance modifiers or a replacement for live observations.

| Stat | Fighter data |
| --- | --- |
| Weight | 96 |
| Walk speed | 1.259 |
| Initial dash | 2.09 |
| Run speed | 1.828 |
| Air speed | 0.935 |
| Gravity | 0.081 |
| Fall speed | 1.48 |
| Fast fall | 2.368 |
| Short-hop height | 14.96 |
| Full-hop height | 31 |

## Execution and calibration

Option definitions and input delays come from `fighters/dark_pit.txt`, assembled into the Switch’s `sequences.txt`. Each option
has an explicit `start_delay`; waits between actions are literal native frames.
No compiled fighter recipe, adaptive-hop policy or native move window schedules them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 26 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 27 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 22 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 27 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:27, release:1` |
| Jump / `nair` | 7 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 7 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:28, release:1, else_facing, opponent_input:a:0:-1:14, release:1, end_facing` |
| Roll / `grab` | 25 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 25 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a:0:1:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `drop_nair` | 0 | `short_hop_nair:4` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Drop / `short_hop_dair` | 0 | `short_hop_dair:1` |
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
