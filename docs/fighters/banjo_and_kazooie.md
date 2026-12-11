# Banjo And Kazooie

## Configure Banjo And Kazooie

This page belongs to profile **`banjo_and_kazooie`** (`fighter_kinds::BANJO_AND_KAZOOIE`), not a
roster-position index. Use `[banjo_and_kazooie.settings]` for overrides and
`[banjo_and_kazooie.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **84** (`banjo_and_kazooie`). Source snapshot, not live menu state.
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
| `auto_air_dodge` | — | Air dodge > Up Air | `banjo_and_kazooie.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up Air | `banjo_and_kazooie.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up Air | `banjo_and_kazooie.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up Air | `banjo_and_kazooie.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `banjo_and_kazooie.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up Air | `banjo_and_kazooie.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–6; 27 total; -- landing |
| Neutral Air | 10/13/16/19/22/25/28/31 start; active 10–11 / 13–14 / 16–17 / 19–20 / 22–23 / 25–26 / 28–29 / 31–32; 47 total; 16 landing |
| Forward Air | 15 start; active 15–17 / 18; 51 total; 11 landing |
| Back Air | 8/12/16 start; active 8–9 / 12–13 / 16–17; 43 total; 18 landing |
| Up Air | 7/9 start; active 7–8 / 9–11; 33 total; 12 landing |
| Down Air | 15 start; active 15–17 / 18–45 / 1–2; 56 total; 27 landing |
| Forward Tilt | 7 start; active 7–9; 28 total; -- landing |
| Up Tilt | 11 start; active 11–14; 31 total; -- landing |
| Down Tilt | 12 start; active 12–17 / 18–21; 37 total; -- landing |
| Dash Attack | 9 start; active 9–12 / 13–20; 36 total; -- landing |
| Forward Smash | 19 start; active 19–21; 52 total; -- landing |
| Down Smash | 13 start; active 13–17; 46 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 7–8 |
| Dash grab | frames 10–11 |
| Pivot grab | frames 11–12 |
| Standing reach reference | 13.2 world units |
| Shield-grab startup | 11 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 106 |
| Walk speed | 1.06 |
| Initial dash | 1.68 |
| Run speed | 2.18 |
| Air speed | 0.92 |
| Gravity | 0.11 |
| Fall speed | 1.76 |
| Fast fall | 2.816 |
| Short-hop height | ** |
| Full-hop height | ** |

## Execution and calibration

Recipe source: `fighters/banjo_and_kazooie.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 21 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 21 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 26 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 22 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:23, release:1` |
| Jump / `nair` | 1 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 4 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 2 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:20, release:1` |
| Roll / `grab` | 24 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 19 | `opponent_input:a:0:-0.6:1` |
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
