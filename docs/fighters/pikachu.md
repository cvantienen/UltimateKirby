# Pikachu

## Configure Pikachu

This page belongs to profile **`pikachu`** (`fighter_kinds::PIKACHU`), not a
roster-position index. Use `[pikachu.settings]` for overrides and
`[pikachu.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **8** (`pikachu`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward Smash** |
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
| `auto_air_dodge` | — | Air dodge > Up Air | `pikachu.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `pikachu.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `pikachu.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `pikachu.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `pikachu.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `pikachu.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Neutral Air | 3/9/15/21 start; active 3–6 / 9–12 / 15–18 / 21–22; 38 total; 9 landing |
| Back Air | 4/8/12/16/20/24 start; active 4–5 / 8–9 / 12–13 / 16–17 / 20–21 / 24–25 / 1–2; 43 total; 18 landing |
| Up Air | 4 start; active 4–6 / 7–8; 26 total; 14 landing |
| Down Air | 14 start; active 14–15 / 16–26 / 1–2; 47 total; 22 landing |
| Forward Tilt | 6 start; active 6–8; 29 total; -- landing |
| Up Tilt | 7 start; active 7–13; 26 total; -- landing |
| Down Tilt | 7 start; active 7–8; 18 total; -- landing |
| Dash Attack | 6 start; active 6–8 / 9–12; 35 total; -- landing |
| Forward Smash | 15 start; active 15–16 / 17–19 / 20–29; 53 total; -- landing |
| Up Smash | 10 start; active 10–12 / 13–14 / 15–17; 44 total; -- landing |
| Down Smash | 8/11/14/17/20/23 start; active 8–9 / 11–12 / 14–15 / 17–18 / 20–21; 65 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 7–8 |
| Dash grab | frames 11–12 |
| Pivot grab | frames 12–13 |
| Standing reach reference | 11.9 world units |
| Shield-grab startup | 11 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 79 |
| Walk speed | 1.302 |
| Initial dash | 1.98 |
| Run speed | 2.039 |
| Air speed | 0.957 |
| Gravity | 0.095 |
| Fall speed | 1.55 |
| Fast fall | 2.48 |
| Short-hop height | 17.12 |
| Full-hop height | 35.5 |

## Execution and calibration

Recipe source: `fighters/pikachu.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 26 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 26 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:21, release:1` |
| Jump / `up_air` | 5 | `opponent_input:a+x:0:1:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:25, release:1` |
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
