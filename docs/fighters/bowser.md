# Bowser

## Configure Bowser

This page belongs to profile **`bowser`** (`fighter_kinds::BOWSER`), not a
roster-position index. Use `[bowser.settings]` for overrides and
`[bowser.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

These preserved supplied values are **not schema fallbacks or installed state**.
Check the active file; omitted keys retain resolved defaults. Dormant tuning
does not restore removed behavior.

| Key | Supplied value |
| --- | --- |
| `walk_strength` | `0.49999985` |
| `grab_range` | `22` |
| `vertical_range` | `20` |
| `follow_range` | `45` |
| `follow_vertical_range` | `45` |
| `stand_distance` | `15` |
| `manual_spacing` | `true` |
| `auto_position` | `true` |
| `grab_dodge_default` | `true` |
| `out_of_shield_default` | `true` |
| `grab_dodge_lookahead` | `8` |
| `shield_body_half_width` | `10` |
| `shield_body_height` | `20` |
| `shield_body_half_depth` | `10` |
| `shield_forecast` | `10` |
| `shield_hold` | `2` |
| `grab_dodge_padding` | `15` |
| `grab_dodge_height` | `10` |
| `tech_ceiling_origin` | `5` |
| `tech_floor_padding` | `2` |

### Support and extension boundary

Bowser has explicit supplied held/button bindings and six reaction event records; he does not receive a hardcoded spinning drift or automatic unshielded grab. Ranges and follow-through come from each record. Native capture returns control for manual throws; no label supplies a combo.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **15** (`bowser`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | FIRE BREATH; DWN B; UP B; **F SMASH** |
| Jump | BAIR; F TILT; **UP-TILT** |
| Roll | UP SMASH; GRAB; UP B; **F SMASH** |
| Attack | Shield DSMASH; **Grab**; Shield > Up-B; SIDE B |
| Drop | Shield; FADE AWAY NAIR; FADE AWAY FAIR; **DOWN SMASH**; Dair; DWN B |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge - Up-B chase | `bowser.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | After dodging enemy grab | `bowser.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll - Up-B chase | `bowser.roll.auto_roll` |
| `auto_shield_backup` | — | Shield grab backup | `bowser.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `bowser.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge - Up-B chase | `bowser.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 7 start; active 7–8; 25 total; -- landing |
| Neutral Air | 8/14/18/** start; active 8–29 / 14–29 / 18–29 / 18–29; 47 total; 15 landing |
| Forward Air | 11 start; active 11–14; 41 total; 14 landing |
| Back Air | 9 start; active 9–11; 44 total; 24 landing |
| Up Air | 9 start; active 9–13; 44 total; 17 landing |
| Down Air | 17 start; active 17–24 / 25–49 / 1–6; 77 total; 34 landing |
| Forward Tilt | 10 start; active 10–14; 37 total; -- landing |
| Up Tilt | 11 start; active 11–16; 40 total; -- landing |
| Down Tilt | 10/15 start; active 10–12 / 15–17; 45 total; -- landing |
| Dash Attack | 11 start; active 11–14 / 15–20; 55 total; -- landing |
| Forward Smash | 22 start; active 22–23 / 24–27; 69 total; -- landing |
| Up Smash | 16/37 start; active 16–23 / 37; 57 total; -- landing |
| Down Smash | 12/28 start; active 12–14 / 28–30; 72 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 8–10 |
| Dash grab | frames 11–13 |
| Pivot grab | frames 12–14 |
| Standing reach reference | 20.0 world units |
| Shield-grab startup | 12 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 135 |
| Walk speed | 0.901 |
| Initial dash | 2.255 |
| Run speed | 1.971 |
| Air speed | 1.155 |
| Gravity | 0.125 |
| Fall speed | 1.77 |
| Fast fall | 2.832 |
| Short-hop height | 15.7 |
| Full-hop height | 33 |

## Execution and calibration

Recipe source: `fighters/bowser.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `down_tilt` | 0 | `face:opponent, facing_hold_until_manual:b:0:0` |
| Neutral / `forward_tilt` | 30 | `opponent_input:b:0:-1:4` |
| Neutral / `up_tilt` | 10 | `facing_input:b:0:1:4, drift:opponent:1:70` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:5` |
| Jump / `nair2` | 0 | `face:away_from_opponent, wait:1, facing_input:x:0:0:1, facing_input:a:-1:0:4` |
| Jump / `up_air` | 0 | `opponent_input:a:0.6:0:1` |
| Jump / `up_tilt` | 0 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `drift:away_from_opponent:1:1, facing_input:a:0:1:20` |
| Roll / `grab` | 0 | `walk:away_from_opponent:5:0.8, range:fighter_range, input:r:0:0:1` |
| Roll / `down_tilt` | 0 | `walk:away_from_opponent:5:0.8, facing_input:b:0:1:4, drift:opponent:1:70` |
| Roll / `menu_added_4` | 0 | `wait:1, opponent_input:none:1:0:4, opponent_input:a:-1:0:5` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a:0.6:-1:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, if_facing_opponent, range:25, facing_input:r:0:0:4, else_facing, opponent_input:b:1:0:4, end_facing` |
| Attack / `shield_up_b` | 0 | `shield_until_block:90, facing_input:b:0:1:1, drift:opponent:1:70` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:b:1:0:4` |
| Drop / `shield` | 0 | `facing_hold_until_manual:zr:0:0` |
| Drop / `drop_nair` | 0 | `facing_input:a+x:0:0:4, drift:away_from_opponent:0.4:20` |
| Drop / `forward_air` | 0 | `face:opponent, wait:1, facing_input:x:0:0:1, facing_input:a:1:0:1, drift:away_from_opponent:0.3:10` |
| Drop / `down_smash` | 0 | `opponent_input:a:0:-1:1` |
| Drop / `menu_added_6` | 0 | `facing_input:x:0:0:1, facing_input:a:0:-1:4` |
| Drop / `menu_added_7` | 0 | `facing_input:b:0:-1:4` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
