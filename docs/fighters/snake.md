# Snake

## Configure Snake

This page belongs to profile **`snake`** (`fighter_kinds::SNAKE`), not a
roster-position index. Use `[snake.settings]` for overrides and
`[snake.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **34** (`snake`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; **Down tilt**; Forward tilt 1; Up tilt |
| Jump | Nair; **Up air**; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Dair**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up Air | `snake.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Down Air | `snake.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Down Air | `snake.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Down Air | `snake.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `snake.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Down Air | `snake.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 3 start; active 3–4; 15 total; -- landing |
| Neutral Air | 10/18/26/36 start; active 10–11 / 18–19 / 26–27 / 36–38; 59 total; 16 landing |
| Forward Air | 23 start; active 23–26; 69 total; 19 landing |
| Back Air | 7 start; active 7–9 / 10–26; 42 total; 19 landing |
| Up Air | 10 start; active 10–12 / 13–23; 47 total; 15 landing |
| Down Air | 3/10/17/25 start; active 3–4 / 10–11 / 17–18 / 25–26; 59 total; 20 landing |
| Up Tilt | 6 start; active 6–8 / 9–13; 37 total; -- landing |
| Down Tilt | 6 start; active 6–7; 30 total; -- landing |
| Dash Attack | 5 start; active 5–8 / 9–12; 41 total; -- landing |
| Forward Smash | 41 start; active 41–43; 73 total; -- landing |
| Down Smash | 8/20 start; active 8–10 / 20–22; 44 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 8–9 |
| Dash grab | frames 11–12 |
| Pivot grab | frames 9–10 |
| Standing reach reference | 15.5 world units |
| Shield-grab startup | 12 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 106 |
| Walk speed | 0.882 |
| Initial dash | 1.76 |
| Run speed | 1.595 |
| Air speed | 0.987 |
| Gravity | 0.08 |
| Fall speed | 1.73 |
| Fast fall | 2.768 |
| Short-hop height | 13.69 |
| Full-hop height | 21.62 |

## Execution and calibration

Recipe source: `fighters/snake.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 20 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 27 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 29 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 24 | `opponent_input:a:0:0.6:1` |
| Jump / `nair` | 1 | `opponent_input:a+x:0:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 5 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:27, release:1, else_facing, opponent_input:a:0:-1:15, release:1, end_facing` |
| Roll / `grab` | 23 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 25 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, input:x:0:0:1, wait:2, input:a:0:-1:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `drop_nair` | 0 | `short_hop_nair:4` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Drop / `down_smash` | 0 | `face:opponent, down_smash:1` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
