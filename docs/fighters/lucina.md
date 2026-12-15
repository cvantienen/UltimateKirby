# Lucina

## Configure Lucina

This page belongs to profile **`lucina`** (`fighter_kinds::LUCINA`), not a
roster-position index. Use `[lucina.settings]` for overrides and
`[lucina.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

These preserved snapshots are **not reverified schema fallbacks or installed state**.
Removed walking/range/positioning and counter-default rows are omitted; no
replacement live values are inferred. Use [current tuning](../FIGHTER_SETTINGS.md).
Check the active file; omitted keys retain resolved defaults. Dormant tuning
does not restore removed behavior.

| Key | Supplied value |
| --- | --- |
| `grab_dodge_padding` | `10` |
| `tilt_turn_down` | `false` |
| `tilt_turn_forward` | `false` |
| `tilt_turn_up` | `true` |
| `counter_startup` | `6` |
| `counter_margin` | `10` |
| `counter_half_width` | `10` |
| `counter_height` | `17` |
| `counter_half_depth` | `6` |
| `auto_spacing_minimum_distance` | `25` |
| `auto_di_default` | `false` |
| `auto_sdi_default` | `false` |

### Support and extension boundary

Standalone auto-counter supports Lucina only; tilt-facing tuning rows are also
available. The preserved override table estimates counter timing and enables up-tilt facing, disabling down/forward,
but current settings and native admission must be checked. Counter estimates
never shorten native startup.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **22** (`lucina`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | SIDE B; B; Forward tilt; **F-tilt**; f-smash |
| Jump | N-air; **F-air**; F-TILT; F SMASH |
| Roll | **Down smash**; Grab; F SMASH |
| Attack | Shield > range-checked grab; **Shield > Up-B**; Shield > Uair; Shield > Fair |
| Drop | Shield; Down tilt > shield; Hop fair (near); **Hop dair (near)**; Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up tilt | `lucina.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `lucina.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Down tilt | `lucina.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `lucina.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `lucina.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `lucina.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 5 start; active 5–6; 25 total; -- landing |
| Neutral Air | 6/15 start; active 6–7 / 15–21; 49 total; 7 landing |
| Forward Air | 6 start; active 6–8; 37 total; 10 landing |
| Back Air | 7 start; active 7–11; 39 total; 10 landing |
| Up Air | 5 start; active 5–9; 45 total; 8 landing |
| Down Air | 9/11 start; active 9–13 / 11; 59 total; 14 landing |
| Forward Tilt | 8 start; active 8–11; 33 total; -- landing |
| Up Tilt | 6 start; active 6–8 / 9–12; 33 total; -- landing |
| Down Tilt | 7 start; active 7–8; 23 total; -- landing |
| Dash Attack | 13 start; active 13–16; 49 total; -- landing |
| Forward Smash | 10 start; active 10–13; 51 total; -- landing |
| Up Smash | 13 start; active 13–14 / 13–17; 58 total; -- landing |
| Down Smash | 6/21 start; active 6–7 / 21–23; 55 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 9–10 |
| Pivot grab | frames 10–11 |
| Standing reach reference | 14.5 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 90 |
| Walk speed | 1.575 |
| Initial dash | 2.255 |
| Run speed | 1.964 |
| Air speed | 1.071 |
| Gravity | 0.075 |
| Fall speed | 1.58 |
| Fast fall | 2.528 |
| Short-hop height | 16.26 |
| Full-hop height | 33.66 |

## Execution and calibration

Recipe source: `fighters/lucina.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 18 | `controller_input:b:1:0:0:0:1:opponent:opponent, wait:10, controller_input:b:1:0:0:0:1:opponent:opponent, wait:10, controller_input:b:1:0:0:0:1:opponent:opponent, wait:10, controller_input:b:0:-1:0:0:1:opponent:opponent` |
| Neutral / `down_tilt` | 0 | `opponent_input:b:0:0:26` |
| Neutral / `forward_tilt` | 0 | `wait:21, opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 20 | `opponent_input:a:0.6:0:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:20, wait:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:4` |
| Jump / `up_air` | 0 | `opponent_input:a:0.6:0:1` |
| Jump / `f_smash` | 0 | `opponent_input:a:1:0:1` |
| Roll / `down_smash` | 0 | `drift:away_from_opponent:0.5:4, facing_input:a:0:-1:20` |
| Roll / `grab` | 0 | `drift:away_from_opponent:0.5:8, range:fighter_range, input:r:0:0:1` |
| Roll / `f_smash` | 0 | `drift:away_from_opponent:1:15, controller_input:b:1:0:0:0:1:opponent:opponent, wait:10, controller_input:b:1:0:0:0:1:opponent:opponent, wait:10, controller_input:b:1:0:0:0:1:opponent:opponent, wait:10, controller_input:b:0:0:0:0:1:opponent:opponent` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_b` | 0 | `shield_until_block:90, opponent_input:b:0.3:0.7:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:4` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:4` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `forward_air` | 0 | `opponent_input:a+x:1:0:4` |
| Drop / `short_hop_dair` | 0 | `facing_input:a+x:0:-1:4, drift:opponent:1:5` |
| Drop / `down_smash` | 0 | `face:opponent, down_smash:1` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
