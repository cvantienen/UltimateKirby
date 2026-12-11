# King K. Rool

## Configure King K. Rool

This page belongs to profile **`krool`** (`fighter_kinds::KING_K_ROOL`), not a
roster-position index. Use `[krool.settings]` for overrides and
`[krool.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Belly-flop and down-smash names do not extend native body/shockwave activity. Keep disconnected phases separate when calibrating. Drop movement can carry the fighter offstage; no label adds recovery automatically.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **69** (`krool`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; CAN; **Forward tilt**; Belly flop |
| Jump | **Nair**; DASH; Forward air |
| Roll | **Down smash**; Grab; CANON; GRAB2 |
| Attack | **Shield > Nair**; Shield > range-checked grab; Shield > Uair |
| Drop | **Shield**; Down tilt > shield; Spike (risky); Belly flop (risky); BAIR |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `krool.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `krool.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `krool.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `krool.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `krool.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `krool.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5; 24 total; -- landing |
| Neutral Air | 7 start; active 7–8 / 9–30; 45 total; 9 landing |
| Forward Air | 11 start; active 11 / 12–14 / 15–17; 54 total; 11 landing |
| Back Air | 18 start; active 18–20; 49 total; 14 landing |
| Up Air | 7 start; active 7–13 / 14–19; 71 total; 13 landing |
| Down Air | 14 start; active 14–15 / 16–21; 61 total; 14 landing |
| Forward Tilt | 12 start; active 12–13; 42 total; -- landing |
| Up Tilt | 5 start; active 5–6 / 7–13; 37 total; -- landing |
| Down Tilt | 13 start; active 13 / 14–15; 42 total; -- landing |
| Dash Attack | 7 start; active 7–14 / 15–25; 60 total; -- landing |
| Forward Smash | 19 start; active 19–21; 61 total; -- landing |
| Up Smash | 6/19/22 start; active 6–9 / 10–11 / 19 / 20 / 21–23 / 22–23; 71 total; -- landing |
| Down Smash | 22 start; active 22–24 / 25; 63 total; -- landing |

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
| Weight | 133 |
| Walk speed | 0.903 |
| Initial dash | 1.936 |
| Run speed | 1.485 |
| Air speed | 0.945 |
| Gravity | 0.105 |
| Fall speed | 1.7 |
| Fast fall | 2.72 |
| Short-hop height | 13.5 |
| Full-hop height | 33 |

## Execution and calibration

Recipe source: `fighters/krool.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 12 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 20 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 21 | `opponent_input:a:0.6:0:1` |
| Neutral / `belly_flop` | 0 | `opponent_input:a:0:-1:11, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:9, release:1` |
| Roll / `grab` | 23 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `menu_added_3` | 0 | `face:away_from_opponent, facing_input:b:0:0:60` |
| Roll / `menu_added_4` | 0 | `walk:away_from_opponent:12:0.8, wait:1, range:fighter_range, facing_input:r:0:0:4` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `short_hop_dair` | 0 | `short_hop_dair:1` |
| Drop / `belly_flop` | 0 | `face:opponent, down_smash:1` |
| Drop / `menu_added_6` | 0 | `face:away_from_opponent, wait:1, facing_input:x:0:0:1, facing_input:a:-1:0:2, wait:6, drift:away_from_opponent:1:8, wait:4, facing_input:none:0:-1:4` |

See [this fighter's detailed execution notes](../KROOL_ISABELLE_LEDGE.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
