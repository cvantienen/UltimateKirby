# Little Mac

## Configure Little Mac

This page belongs to profile **`littlemac`** (`fighter_kinds::LITTLE_MAC`), not a
roster-position index. Use `[littlemac.settings]` for overrides and
`[littlemac.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Qualitative aerial hints say touching/below-near-edge for Little Mac; these are display metadata, not detection ranges. A configured Jump response may stay grounded. KO/charge/resource behavior is not inferred from a move label.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **52** (`littlemac`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Up tilt; **Down tilt**; Forward tilt; Armored f-smash; Low f-smash (precise); Tiny nair (joke) |
| Jump | **Grounded up tilt**; Tiny up-air (joke); Tiny nair (joke) |
| Roll | **Down smash**; Grab |
| Attack | Shield > Nair; Shield > range-checked grab; **Shield > Up-B** |
| Drop | **Shield**; Down tilt > shield; Low sweep (spacing); F-tilt poke |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up B | `littlemac.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `littlemac.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up B | `littlemac.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `littlemac.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `littlemac.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `littlemac.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 1 start; active 1; 16 total; -- landing |
| Neutral Air | 2 start; active 2; 15 total; 10 landing |
| Forward Air | 10 start; active 10–12; 36 total; 13 landing |
| Back Air | 11 start; active 11–12; 37 total; 16 landing |
| Up Air | 5 start; active 5–8; 41 total; 13 landing |
| Down Air | 7 start; active 7–10; 27 total; 18 landing |
| Forward Tilt | 4/12 start; active 4–5 / 12–13; 37 total; -- landing |
| Up Tilt | 4 start; active 4–10; 29 total; -- landing |
| Down Tilt | 3 start; active 3–4; 25 total; -- landing |
| Dash Attack | 7 start; active 7–9; 33 total; -- landing |
| Forward Smash | 14/14/15 start; active 14–15 / 14–15 / 15; 43/43/43 total; -- landing |
| Up Smash | 10 start; active 10 / 11–14; 47 total; -- landing |
| Down Smash | 10/17 start; active 10–11 / 17–18; 42 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 9–10 |
| Dash grab | frames 13–14 |
| Pivot grab | frames 14–15 |
| Standing reach reference | 12.9 world units |
| Shield-grab startup | 13 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 87 |
| Walk speed | 1.386 |
| Initial dash | 2.365 |
| Run speed | 2.464 |
| Air speed | 1.208 |
| Gravity | 0.09 |
| Fall speed | 1.95 |
| Fast fall | 3.12 |
| Short-hop height | 12.53 |
| Full-hop height | 26 |

## Execution and calibration

Recipe source: `fighters/littlemac.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `up_tilt` | 27 | `opponent_input:a:0:0.6:1` |
| Neutral / `down_tilt` | 30 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 29 | `opponent_input:a:0.6:0:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:23, release:1` |
| Neutral / `low_forward_smash` | 0 | `opponent_input:a:1:0:23, release:1` |
| Neutral / `nair` | 29 | `opponent_input:a+x:0:0:1` |
| Jump / `up_tilt` | 7 | `opponent_input:a:0:0.6:1` |
| Jump / `up_air` | 5 | `opponent_input:a+x:0:1:1` |
| Jump / `nair` | 9 | `opponent_input:a+x:0:0:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:26, release:1, else_facing, opponent_input:a:0:-1:19, release:1, end_facing` |
| Roll / `grab` | 22 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_b` | 0 | `shield_until_block:90, input:b:0:1:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `sweep` | 0 | `face:opponent, down_smash:1` |
| Drop / `poke` | 0 | `face:opponent, forward_tilt:1` |

See [this fighter's detailed execution notes](../PACMAN_MAC_LEDGE.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
