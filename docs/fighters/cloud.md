# Cloud

## Configure Cloud

This page belongs to profile **`cloud`** (`fighter_kinds::CLOUD`), not a
roster-position index. Use `[cloud.settings]` for overrides and
`[cloud.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **62** (`cloud`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; **Down tilt**; Forward tilt; Up tilt; Forward smash |
| Jump | **Nair**; Up air; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Up-B**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up B | `cloud.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `cloud.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up B | `cloud.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `cloud.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `cloud.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `cloud.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5; 29 total; -- landing |
| Neutral Air | 5 start; active 5–15; 38 total; 9 landing |
| Forward Air | 18 start; active 18–19 / 20–25; 53 total; 11 landing |
| Back Air | 11 start; active 11–12; 42 total; 8 landing |
| Up Air | 8 start; active 8–9 / 10–23; 44 total; 9 landing |
| Down Air | 11 start; active 11–13 / 14–39; 64 total; 16 landing |
| Forward Tilt | 9 start; active 9–10; 35 total; -- landing |
| Up Tilt | 6 start; active 6–9; 32 total; -- landing |
| Down Tilt | 7 start; active 7–8 / 9–17; 40 total; -- landing |
| Dash Attack | 9 start; active 9–13 / 14–18; 45 total; -- landing |
| Forward Smash | 19/24/28 start; active 19 / 24 / 28; 66 total; -- landing |
| Up Smash | 12 start; active 12 / 13–14 / 15–16; 45 total; -- landing |
| Down Smash | 8/21 start; active 8–9 / 21–23; 49 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 9–10 |
| Dash grab | frames 12–13 |
| Pivot grab | frames 13–14 |
| Standing reach reference | 12.0 world units |
| Shield-grab startup | 13 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 100 |
| Walk speed | 1.155 |
| Initial dash | 2.145 |
| Run speed | 2.167 |
| Air speed | 1.155 |
| Gravity | 0.098 |
| Fall speed | 1.68 |
| Fast fall | 2.688 |
| Short-hop height | 17 |
| Full-hop height | 32.5 |

## Execution and calibration

Recipe source: `fighters/cloud.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 21 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 22 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 24 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 26 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:20, release:1` |
| Jump / `nair` | 1 | `opponent_input:a+x:0:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 7 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:25, release:1, else_facing, opponent_input:a:0:-1:11, release:1, end_facing` |
| Roll / `grab` | 22 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 19 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, input:b:0:1:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `drop_nair` | 0 | `short_hop_nair:4` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Drop / `down_smash` | 0 | `face:opponent, down_smash:1` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
