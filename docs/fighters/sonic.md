# Sonic

## Configure Sonic

This page belongs to profile **`sonic`** (`fighter_kinds::SONIC`), not a
roster-position index. Use `[sonic.settings]` for overrides and
`[sonic.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Qualitative Nair hints are mid-range display guidance, not a collision test. Spring or charge-special names do not imply damaging coverage, charge management or automatic recovery. Inspect the actual actions before selecting an option.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **41** (`sonic`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt** |
| Jump | **Nair** |
| Roll | **Down smash**; Grab |
| Attack | **Shield > Nair**; Shield > range-checked grab |
| Drop | **Shield**; Down tilt > shield |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `sonic.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `sonic.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `sonic.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `sonic.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `sonic.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `sonic.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 3 start; active 3; 19 total; -- landing |
| Neutral Air | 6 start; active 6–9 / 10–19 / 20–38; 49 total; 10 landing |
| Forward Air | 5/7/9/11/13/15 start; active 5 / 7 / 9 / 11 / 13 / 15; 45 total; 16 landing |
| Back Air | 13 start; active 13–14 / 15–19; 37 total; 15 landing |
| Up Air | 5/14 start; active 5–7 / 14–15; 39 total; 13 landing |
| Down Air | 17 start; active 17–19 / 20–32; 45 total; 21 landing |
| Forward Tilt | 6/8 start; active 6 / 8–11; 35 total; -- landing |
| Up Tilt | 6(7)/13 start; active 6–8 / 7–8 / 13–14; 35 total; -- landing |
| Down Tilt | 6 start; active 6–7; 27 total; -- landing |
| Dash Attack | 5 start; active 5–8 / 9–20; 49 total; -- landing |
| Forward Smash | 18 start; active 18–20; 47 total; -- landing |
| Up Smash | 14... start; active 14 / 17 / 19 / 21 / 23 / 25 / 27 / 29–30; 61 total; -- landing |
| Down Smash | 12 start; active 12–13; 54 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 7–8 |
| Dash grab | frames 10–11 |
| Pivot grab | frames 11–12 |
| Standing reach reference | 12.0 world units |
| Shield-grab startup | 11 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 86 |
| Walk speed | 1.444 |
| Initial dash | 2.31 |
| Run speed | 3.85 |
| Air speed | 1.208 |
| Gravity | 0.09 |
| Fall speed | 1.65 |
| Fast fall | 2.64 |
| Short-hop height | 16.89 |
| Full-hop height | 35 |

## Execution and calibration

Recipe source: `fighters/sonic.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 9 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 27 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 24 | `opponent_input:a:0.6:0:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:24, release:1` |
| Roll / `grab` | 24 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |

See [this fighter's detailed execution notes](../SONIC_LEDGE.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
