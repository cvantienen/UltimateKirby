# Link

## Configure Link

This page belongs to profile **`link`** (`fighter_kinds::LINK`), not a
roster-position index. Use `[link.settings]` for overrides and
`[link.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **2** (`link`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | **Nair**; Down tilt; Forward tilt |
| Jump | **Nair** |
| Roll | **Down smash** |
| Attack | Shield > Nair; Shield > range-checked grab; **Shield > Up-B** |
| Drop | **Shield**; Down tilt > shield |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up B | `link.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `link.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up B | `link.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `link.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `link.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `link.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 7 start; active 7–8; 23 total; -- landing |
| Neutral Air | 7 start; active 7–8 / 9–31; 38 total; 6 landing |
| Forward Air | 16/24 start; active 16–17 / 24–25; 51 total; 11 landing |
| Back Air | 6/15 start; active 6–8 / 15–17; 30 total; 6 landing |
| Up Air | 11 start; active 11–13 / 14–40; 59 total; 14 landing |
| Down Air | 14 start; active 14–19 / 20–64; 79 total; 19 landing |
| Forward Tilt | 15 start; active 15 / 16–19; 39 total; -- landing |
| Up Tilt | 8 start; active 8–12; 35 total; -- landing |
| Down Tilt | 10 start; active 10–11; 30 total; -- landing |
| Dash Attack | 20 start; active 20–23; 56 total; -- landing |
| Up Smash | 10/25/41 start; active 10–13 / 14–15 / 25–28 / 29–30 / 41–45; 77 total; -- landing |
| Down Smash | 12/24 start; active 12–13 / 24–25; 56 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 9–10 |
| Pivot grab | frames 10–11 |
| Standing reach reference | 11.0 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 104 |
| Walk speed | 1.247 |
| Initial dash | 1.98 |
| Run speed | 1.534 |
| Air speed | 0.924 |
| Gravity | 0.096 |
| Fall speed | 1.6 |
| Fast fall | 3.04 |
| Short-hop height | 13.38 |
| Full-hop height | 27.8 |

## Execution and calibration

Recipe source: `fighters/link.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 12 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 23 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 17 | `opponent_input:a:0.6:0:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:23, release:1, else_facing, opponent_input:a:0:-1:11, release:1, end_facing` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_b` | 0 | `shield_until_block:90, input:b:0:1:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
