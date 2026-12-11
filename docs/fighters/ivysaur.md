# Ivysaur

## Configure Ivysaur

This page belongs to profile **`ivysaur`** (`fighter_kinds::IVYSAUR`), not a
roster-position index. Use `[ivysaur.settings]` for overrides and
`[ivysaur.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **37** (`ivysaur`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; **Down tilt**; Forward tilt; Up tilt; Vine headbutt |
| Jump | **Nair**; Up air; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Nair**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Down burst (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `ivysaur.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `ivysaur.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `ivysaur.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `ivysaur.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `ivysaur.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `ivysaur.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 7 start; active 7–8; 27 total; -- landing |
| Neutral Air | 7/10/13/16/19/22/25/28 start; active 7–26 / 28–29; 41 total; 16 landing |
| Forward Air | 14 start; active 14–18; 48 total; 13 landing |
| Back Air | 7/13 start; active 7–9 / 13–15; 43 total; 7 landing |
| Up Air | 12 start; active 12–13; 51 total; 11 landing |
| Down Air | 11 start; active 11–12; 63 total; 13 landing |
| Forward Tilt | 10/12/14/16/18/20/22 start; active 10 / 12 / 14 / 16 / 18 / 20 / 22; 45 total; -- landing |
| Up Tilt | 7 start; active 7–13; 32 total; -- landing |
| Down Tilt | 4 start; active 4–6; 31 total; -- landing |
| Dash Attack | 4 start; active 4–11 / 12–19; 43 total; -- landing |
| Forward Smash | 15 start; active 15–18 / 19–20; 59 total; -- landing |
| Up Smash | 26 start; active 26–29; 59 total; -- landing |
| Down Smash | 13 start; active 13–14; 45 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 13–14 |
| Dash grab | frames 13–14 |
| Pivot grab | frames 13–14 |
| Standing reach reference | 23.0 world units |
| Shield-grab startup | Unknown |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 96 |
| Walk speed | 1.103 |
| Initial dash | 1.903 |
| Run speed | 1.595 |
| Air speed | 0.998 |
| Gravity | 0.082 |
| Fall speed | 1.38 |
| Fast fall | 2.208 |
| Short-hop height | 15.58 |
| Full-hop height | 32.25 |

## Execution and calibration

Recipe source: `fighters/ivysaur.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 14 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 29 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 24 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 24 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:25, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 4 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:24, release:1` |
| Roll / `grab` | 18 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 26 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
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
