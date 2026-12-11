# Bowser Jr.

## Configure Bowser Jr.

This page belongs to profile **`bowser_jr`** (`fighter_kinds::BOWSER_JR`), not a
roster-position index. Use `[bowser_jr.settings]` for overrides and
`[bowser_jr.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Uses the shared file-authored runner. Registration does not grant
[counter/reflection or Kirby follow-up adapters](../FIGHTERS.md#capability-is-not-roster-coverage).

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **58** (`bowser_jr`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | NAIR PLAIN; Down tilt; **Forward tilt**; Up tilt; Forward smash |
| Jump | Nair; Forward air; **Up air**; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Up-smash**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Hop dair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up Air | `bowser_jr.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up Smash | `bowser_jr.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up Smash | `bowser_jr.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up Smash | `bowser_jr.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `bowser_jr.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up Smash | `bowser_jr.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5; 19 total; -- landing |
| Neutral Air | 7 start; active 7–8 / 9–13 / 14–19; 43 total; 9 landing |
| Forward Air | 10 start; active 10–13 / 14–17 / 18–23 / 2; 43 total; 16 landing |
| Back Air | 12 start; active 12–13 / 14–18; 45 total; 14 landing |
| Up Air | 6 start; active 6–9 / 10–13; 25 total; 9 landing |
| Forward Tilt | 7 start; active 7–9; 31 total; -- landing |
| Up Tilt | 7 start; active 7–14; 30 total; -- landing |
| Down Tilt | 4/12/23 start; active 4–6 / 12–14 / 23–25; 40 total; -- landing |
| Dash Attack | 8/11/14/17/20/25 start; active 8 / 11 / 14 / 17 / 20 / 25–26; 47 total; -- landing |
| Forward Smash | 18/21/24/27/30/35 start; active 18 / 21 / 24 / 27 / 30 / 35–37; 55 total; -- landing |
| Up Smash | 7/9/12/15/18/22 start; active 7–8 / 9 / 12 / 15 / 18 / 22–23; 53 total; -- landing |
| Down Smash | 12 start; active 12–14; 59 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 11–13 |
| Dash grab | frames 14–16 |
| Pivot grab | frames 15–17 |
| Standing reach reference | 18.0 world units |
| Shield-grab startup | 15 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 108 |
| Walk speed | 0.924 |
| Initial dash | 1.76 |
| Run speed | 1.566 |
| Air speed | 1.134 |
| Gravity | 0.092 |
| Fall speed | 1.65 |
| Fast fall | 2.64 |
| Short-hop height | 16.59 |
| Full-hop height | 34.4 |

## Execution and calibration

Recipe source: `fighters/bowser_jr.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 18 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 29 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 26 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 23 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:21, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 2 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 4 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:20, release:1` |
| Roll / `grab` | 20 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 26 | `opponent_input:a:0:-0.6:1` |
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

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
