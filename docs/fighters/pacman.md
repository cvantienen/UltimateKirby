# Pac-Man

## Configure Pac-Man

This page belongs to profile **`pacman`** (`fighter_kinds::PAC_MAN`), not a
roster-position index. Use `[pacman.settings]` for overrides and
`[pacman.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Stored fruit, hydrant and trampoline state are not created by a recipe label. Inspect actions: a neutral-B press without stored fruit can start charging. Projectile emission is not contact; author resource checks only when the executor supports them.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **55** (`pacman`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt**; Ghost f-smash; Fruit (stored) |
| Jump | **Nair**; Up air; Forward air; Fruit (stored) |
| Roll | **Lingering ghosts**; Long grab |
| Attack | **Shield > Nair**; Shield > range-checked grab; Shield > Up-B |
| Drop | **Shield**; Down tilt > shield; Short-hop bite; Low ghosts (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `pacman.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `pacman.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `pacman.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `pacman.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `pacman.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `pacman.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4; 19 total; -- landing |
| Neutral Air | 3 start; active 3–5 / 6–9 / 10–19; 51 total; 7 landing |
| Forward Air | 5 start; active 5–8; 25 total; 10 landing |
| Back Air | 9 start; active 9–11 / 12–16; 40 total; 13 landing |
| Up Air | 9 start; active 9–16; 36 total; 10 landing |
| Down Air | 6/13/20/27 start; active 6–7 / 13–14 / 20–21 / 27–28; 49 total; 12 landing |
| Forward Tilt | 5 start; active 5–7; 30 total; -- landing |
| Up Tilt | 7 start; active 7–10; 24 total; -- landing |
| Down Tilt | 7 start; active 7–9; 26 total; -- landing |
| Dash Attack | 10/19/28/37 start; active 10–11 / 19–20 / 28–29 / 37; 45 total; -- landing |
| Forward Smash | 16 start; active 16–18 / 19–29; 52 total; -- landing |
| Up Smash | 11/15 start; active 11 / 15–17 / 18–28; 49 total; -- landing |
| Down Smash | 15 start; active 15–17 / 18–28; 54 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 12–33 |
| Dash grab | frames 14–35 |
| Pivot grab | frames 15–36 |
| Standing reach reference | 28.2 ~ world units |
| Shield-grab startup | 16 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 95 |
| Walk speed | 1.097 |
| Initial dash | 1.87 |
| Run speed | 1.672 |
| Air speed | 1.092 |
| Gravity | 0.072 |
| Fall speed | 1.35 |
| Fast fall | 2.16 |
| Short-hop height | 16.48 |
| Full-hop height | 34.1 |

## Execution and calibration

Recipe source: `fighters/pacman.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 20 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 26 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 28 | `opponent_input:a:0.6:0:1` |
| Neutral / `ghost` | 0 | `opponent_input:a:1:0:15, release:1` |
| Neutral / `fruit_throw` | 0 | `face:opponent, neutral_special:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `forward_air` | 5 | `opponent_input:a+x:1:0:1` |
| Jump / `fruit_throw` | 0 | `face:opponent, neutral_special:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:13, release:1` |
| Roll / `grab` | 19 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_b` | 0 | `shield_until_block:90, input:b:0:1:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Drop / `ghosts` | 0 | `face:opponent, down_smash:1` |

See [this fighter's detailed execution notes](../PACMAN_MAC_LEDGE.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
