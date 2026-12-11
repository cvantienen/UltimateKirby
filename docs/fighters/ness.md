# Ness

## Configure Ness

This page belongs to profile **`ness`** (`fighter_kinds::NESS`), not a
roster-position index. Use `[ness.settings]` for overrides and
`[ness.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Yo-yo or charged-smash coverage requires explicit hold/release actions. A Down Smash label alone does not place a charging yo-yo at the ledge or model its charge hitboxes.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **10** (`ness`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | SIDE B; Fair; NAIR; **Forward tilt**; Up tilt; Bat reflector |
| Jump | **Nair**; Forward air; SPIKE; Ftilt; DWN B |
| Roll | Yo-yo sweep; Grab; **PK** |
| Attack | **Shield > Nair**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt; Dair; Afair; PK; Yo-yo sweep |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `ness.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `ness.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `ness.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `ness.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `ness.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `ness.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 3 start; active 3; 19 total; -- landing |
| Neutral Air | 5 start; active 5–12 / 13–15; 35 total; 8 landing |
| Back Air | 10 start; active 10–11 / 12–18; 35 total; 10 landing |
| Down Air | 18 start; active 18–20 / 21–24; 52 total; 12 landing |
| Forward Tilt | 7 start; active 7–10; 34 total; -- landing |
| Up Tilt | 5 start; active 5–6 / 7–8; 28 total; -- landing |
| Down Tilt | 3 start; active 3–4; 11 total; -- landing |
| Dash Attack | 8/15/23 start; active 8 / 15–16 / 23–24; 39 total; -- landing |
| Forward Smash | 21 start; active 21–22; 54 total; -- landing |
| Up Smash | 10 start; active 10–32; 52 total; -- landing |
| Down Smash | 12/17/23/31 start; active 12–15 / 17–18 / 23–25 / 31–32; 45 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 9–10 |
| Pivot grab | frames 10–11 |
| Standing reach reference | 12.0 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 94 |
| Walk speed | 0.907 |
| Initial dash | 1.826 |
| Run speed | 1.609 |
| Air speed | 1.007 |
| Gravity | 0.077 |
| Fall speed | 1.31 |
| Fast fall | 2.096 |
| Short-hop height | 16.65 |
| Full-hop height | 34.48 |

## Execution and calibration

Recipe source: `fighters/ness.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `menu_custom` | 5 | `face:opponent, wait:2, facing_input:x:0:0:1, facing_input:b:1:0:1` |
| Neutral / `nair` | 21 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 30 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 25 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 27 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:22, release:1` |
| Jump / `nair` | 1 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 3 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 3 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 8 | `opponent_input:a:0:0.6:1` |
| Jump / `menu_added_5` | 0 | `facing_input:x:0:0:1, drift:opponent:0.7:5, facing_input:b:0:-1:4` |
| Roll / `down_smash` | 0 | `walk:away_from_opponent:15:0.95, wait:2, facing_input:a:0:-1:20` |
| Roll / `grab` | 25 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 28 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `face:opponent, wait:1, facing_input:a:0:-0.6:1, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4, wait:1, facing_input:a:0:-0.6:4` |
| Drop / `drop_nair` | 0 | `facing_input:x:0:0:1, wait:1, facing_input:a:0:-0.6:1, wait:25, facing_input:none:0:-1:1` |
| Drop / `forward_air` | 0 | `face:opponent, facing_input:x:0:0:1, facing_input:a:0.6:0:1, drift:away_from_opponent:1:15` |
| Drop / `short_hop_dair` | 0 | `facing_input:x:0:0:1, facing_input:b:1:0:4` |
| Drop / `down_smash` | 0 | `face:opponent, facing_input:a:0:1:50` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
