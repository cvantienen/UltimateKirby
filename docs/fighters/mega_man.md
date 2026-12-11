# Mega Man

## Configure Mega Man

This page belongs to profile **`mega_man`** (`fighter_kinds::MEGA_MAN`), not a
roster-position index. Use `[mega_man.settings]` for overrides and
`[mega_man.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **49** (`mega_man`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | **Down tilt**; Up tilt; Arm cannon (travel) |
| Jump | **Forward air**; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Up-smash**; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop fair (near) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Forward Air | `mega_man.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up Smash | `mega_man.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up Smash | `mega_man.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up Smash | `mega_man.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `mega_man.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up Smash | `mega_man.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Forward Air | 9 start; active 9–11 / 12–17; 40 total; 11 landing |
| Back Air | 4/7/10 start; active 4–5 / 7–8 / 10–11; 44 total; 20 landing |
| Down Air | 23 start; active 23–25 / 26–35; 64 total; 14 landing |
| Forward Tilt | 7/19/31 start; active 7–8 / 9–12 / 13–36 / 19–20 / 11–24 / 25–42 / 31–32 / 33–36 / 37–54; 33/45/57 total; -- landing |
| Up Tilt | 6 start; active 6 / 7–9 / 10–16; 70/52/54 total; -- landing |
| Down Tilt | 5 start; active 5–8 / 9–21; 46 total; -- landing |
| Dash Attack | 7/10/13/16/19/22/25/35 start; active 7 / 10 / 13 / 16 / 19 / 22 / 25 / 35; 59 total; -- landing |
| Forward Smash | 19 start; active 19–42 / 79–108 / 199–222; 54 total; -- landing |
| Up Smash | 8/11/15/19/23/27/31 start; active 8 / 11–12 / 15–16 / 19–20 / 23–24 / 27–28 / 31; 68 total; -- landing |
| Down Smash | 17 start; active 17 / 18–19 / 20–33; 78 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 9–10 |
| Pivot grab | frames 10–11 |
| Standing reach reference | 12.5 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 102 |
| Walk speed | 1.132 |
| Initial dash | 1.958 |
| Run speed | 1.602 |
| Air speed | 1.155 |
| Gravity | 0.107 |
| Fall speed | 1.8 |
| Fast fall | 2.88 |
| Short-hop height | 11.49 |
| Full-hop height | 32.8 |

## Execution and calibration

Recipe source: `fighters/mega_man.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `down_tilt` | 21 | `opponent_input:a:0:-0.6:1` |
| Neutral / `up_tilt` | 23 | `opponent_input:a:0:0.6:1` |
| Neutral / `area_smash` | 0 | `opponent_input:a:0:-1:13, release:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:1` |
| Jump / `up_tilt` | 3 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:10, release:1` |
| Roll / `grab` | 25 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 18 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, opponent_input:a:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
