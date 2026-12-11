# Joker

## Configure Joker

This page belongs to profile **`joker`** (`fighter_kinds::JOKER`), not a
roster-position index. Use `[joker.settings]` for overrides and
`[joker.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **82** (`joker`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt**; Up tilt; Forward smash |
| Jump | Nair; Forward air; **Up air**; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | Shield > Nair; Shield > range-checked grab; **Shield > Uair**; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up Air | `joker.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up Air | `joker.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up Air | `joker.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up Air | `joker.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `joker.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up Air | `joker.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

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

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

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

Recipe source: `fighters/joker.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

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

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
