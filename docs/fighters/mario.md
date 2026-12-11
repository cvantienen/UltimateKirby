# Mario

## Configure Mario

This page belongs to profile **`mario`** (`fighter_kinds::MARIO`), not a
roster-position index. Use `[mario.settings]` for overrides and
`[mario.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **0** (`mario`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; **Down tilt**; Forward tilt |
| Jump | **Up Air** |
| Roll | **Down smash** |
| Attack | Shield > Nair; Shield > range-checked grab; **Shield > Up-B** |
| Drop | **Shield**; Down tilt > shield |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up B | `mario.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `mario.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up B | `mario.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `mario.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `mario.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `mario.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 2 start; active 2–3; 19 total; -- landing |
| Neutral Air | 3 start; active 3–5 / 6–27; 45 total; 6 landing |
| Forward Air | 16 start; active 16 / 17–20 / 21; 59 total; 17 landing |
| Back Air | 6 start; active 6–7 / 8–10; 33 total; 6 landing |
| Up Air | 4 start; active 4–7; 30 total; 6 landing |
| Down Air | 5/7/9/11/13/23 start; active 5 / 7 / 9 / 11 / 13 / 23 / 1–2; 37 total; 15 landing |
| Forward Tilt | 5 start; active 5–7; 25 total; -- landing |
| Up Tilt | 5 start; active 5–11; 29 total; -- landing |
| Down Tilt | 5 start; active 5–7; 27 total; -- landing |
| Dash Attack | 6 start; active 6–9 / 10–25; 37 total; -- landing |
| Forward Smash | 15 start; active 15–17; 47 total; -- landing |
| Up Smash | 9 start; active 9–12; 39 total; -- landing |
| Down Smash | 5/14 start; active 5–6 / 14; 43 total; -- landing |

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
| Weight | 98 |
| Walk speed | 1.155 |
| Initial dash | 1.936 |
| Run speed | 1.76 |
| Air speed | 1.208 |
| Gravity | 0.087 |
| Fall speed | 1.5 |
| Fast fall | 2.4 |
| Short-hop height | 17.54 |
| Full-hop height | 36.33 |

## Execution and calibration

Recipe source: `fighters/mario.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 16 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 28 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 28 | `opponent_input:a:0.6:0:1` |
| Jump / `up_air` | 6 | `opponent_input:a+x:0:1:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:28, release:1, else_facing, opponent_input:a:0:-1:19, release:1, end_facing` |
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
