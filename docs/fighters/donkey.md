# Donkey Kong

## Configure Donkey Kong

This page belongs to profile **`donkey_kong`** (`fighter_kinds::DONKEY_KONG`), not a
roster-position index. Use `[donkey_kong.settings]` for overrides and
`[donkey_kong.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **1** (`donkey`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt** |
| Jump | **Up Air** |
| Roll | **Down smash** |
| Attack | **Shield > Nair**; Shield > range-checked grab |
| Drop | **Shield**; Down tilt > shield |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up Air | `donkey_kong.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `donkey_kong.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `donkey_kong.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `donkey_kong.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `donkey_kong.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `donkey_kong.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 5 start; active 5–6; 24 total; -- landing |
| Neutral Air | 10 start; active 10–13 / 14–26; 38 total; 10 landing |
| Forward Air | 18 start; active 18–20 / 21–23; 55 total; 17 landing |
| Back Air | 7 start; active 7–8 / 9–16; 31 total; 11 landing |
| Up Air | 6 start; active 6–10; 37 total; 15 landing |
| Down Air | 14 start; active 14–16; 54 total; 14 landing |
| Forward Tilt | 7 start; active 7–9; 34 total; -- landing |
| Up Tilt | 5 start; active 5–11; 38 total; -- landing |
| Down Tilt | 6 start; active 6–7; 24 total; -- landing |
| Dash Attack | 9 start; active 9–12 / 13–24; 34 total; -- landing |
| Forward Smash | 22 start; active 22–23; 54 total; -- landing |
| Up Smash | 14 start; active 14–15; 49 total; -- landing |
| Down Smash | 11 start; active 11–12 / 13–14; 55 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 8–10 |
| Dash grab | frames 11–13 |
| Pivot grab | frames 12–14 |
| Standing reach reference | 19.5 world units |
| Shield-grab startup | 12 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 127 |
| Walk speed | 1.365 |
| Initial dash | 2.09 |
| Run speed | 1.873 |
| Air speed | 1.208 |
| Gravity | 0.085 |
| Fall speed | 1.63 |
| Fast fall | 2.608 |
| Short-hop height | 17.3 |
| Full-hop height | 34 |

## Execution and calibration

Recipe source: `fighters/donkey_kong.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 13 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 27 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 26 | `opponent_input:a:0.6:0:1` |
| Jump / `up_air` | 3 | `opponent_input:a+x:0:1:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:21, release:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
