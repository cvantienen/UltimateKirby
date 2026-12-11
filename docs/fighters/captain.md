# Captain Falcon

## Configure Captain Falcon

This page belongs to profile **`captain_falcon`** (`fighter_kinds::CAPTAIN_FALCON`), not a
roster-position index. Use `[captain_falcon.settings]` for overrides and
`[captain_falcon.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **11** (`captain`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | **Forward tilt**; Nair; Down tilt |
| Jump | **Up Air** |
| Roll | **Down smash** |
| Attack | Shield > range-checked grab; **Shield > Nair** |
| Drop | **Shield**; Down tilt > shield |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up Air | `captain_falcon.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `captain_falcon.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `captain_falcon.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `captain_falcon.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `captain_falcon.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `captain_falcon.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 3 start; active 3; 17 total; -- landing |
| Neutral Air | 7/13 start; active 7–8 / 13–15; 39 total; 7 landing |
| Forward Air | 14 start; active 14 / 15–30; 45 total; 18 landing |
| Back Air | 10 start; active 10–11 / 12–15; 35 total; 10 landing |
| Up Air | 7 start; active 7–10 / 11–12; 31 total; 10 landing |
| Down Air | 16 start; active 16–18; 44 total; 12 landing |
| Forward Tilt | 7 start; active 7–10; 29 total; -- landing |
| Up Tilt | 14 start; active 14–17; 36 total; -- landing |
| Down Tilt | 11 start; active 11–12; 34 total; -- landing |
| Dash Attack | 7 start; active 7–9 / 10–16; 34 total; -- landing |
| Forward Smash | 19 start; active 19–22; 59 total; -- landing |
| Up Smash | 22/28 start; active 22 / 23 / 28–29; 45 total; -- landing |
| Down Smash | 19/29 start; active 19–20 / 29–30; 48 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 9–10 |
| Pivot grab | frames 10–11 |
| Standing reach reference | 13.0 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 104 |
| Walk speed | 0.987 |
| Initial dash | 1.98 |
| Run speed | 2.552 |
| Air speed | 1.218 |
| Gravity | 0.12 |
| Fall speed | 1.865 |
| Fast fall | 2.984 |
| Short-hop height | 17.98 |
| Full-hop height | 37.31 |

## Execution and calibration

Recipe source: `fighters/captain_falcon.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `forward_tilt` | 25 | `opponent_input:a:0.6:0:1` |
| Neutral / `nair` | 17 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 22 | `opponent_input:a:0:-0.6:1` |
| Jump / `up_air` | 2 | `opponent_input:a+x:0:1:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:23, release:1, else_facing, opponent_input:a:0:-1:13, release:1, end_facing` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |

See [this fighter's detailed execution notes](../FIGHTER_ADDITIONS.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
