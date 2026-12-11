# Dark Pit

## Configure Dark Pit

This page belongs to profile **`dark_pit`** (`fighter_kinds::DARK_PIT`), not a
roster-position index. Use `[dark_pit.settings]` for overrides and
`[dark_pit.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **31** (`dark_pit`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt**; Up tilt; Bow f-smash |
| Jump | **Nair**; Forward air; Up air; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Up-smash**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Hop dair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `dark_pit.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up Smash | `dark_pit.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up Smash | `dark_pit.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up Smash | `dark_pit.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `dark_pit.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up Smash | `dark_pit.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5; 25 total; -- landing |
| Neutral Air | 4/7/10/13/16/19/22/25 start; active 4–5 / 7–8 / 10–11 / 13–14 / 16–17 / 19–20 / 22–23 / 25; 54 total; 14 landing |
| Forward Air | 11/14/18 start; active 11–12 / 14–15 / 18–19; 46 total; 12 landing |
| Back Air | 10 start; active 10–12; 40 total; 8 landing |
| Up Air | 10/13/16/19/22 start; active 10–12 / 13–15 / 16–18 / 19–21 / 22–23; 40 total; 14 landing |
| Down Air | 10 start; active 10 / 11–12; 36 total; 12 landing |
| Forward Tilt | 10 start; active 10–14; 39 total; -- landing |
| Up Tilt | 6/15 start; active 6–8 / 15–16; 32 total; -- landing |
| Down Tilt | 6 start; active 6–7; 25 total; -- landing |
| Dash Attack | 7 start; active 7–9; 38 total; -- landing |
| Forward Smash | 10/21 start; active 10 / 21–22; 54 total; -- landing |
| Up Smash | 6/7/10/18 start; active 6 / 7 / 10 / 18; 51 total; -- landing |
| Down Smash | 5/18 start; active 5–6 / 18–20; 40 total; -- landing |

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
| Weight | 96 |
| Walk speed | 1.259 |
| Initial dash | 2.09 |
| Run speed | 1.828 |
| Air speed | 0.935 |
| Gravity | 0.081 |
| Fall speed | 1.48 |
| Fast fall | 2.368 |
| Short-hop height | 14.96 |
| Full-hop height | 31 |

## Execution and calibration

Recipe source: `fighters/dark_pit.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 26 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 27 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 22 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 27 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:27, release:1` |
| Jump / `nair` | 7 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 7 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:28, release:1, else_facing, opponent_input:a:0:-1:14, release:1, end_facing` |
| Roll / `grab` | 25 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 25 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a:0:1:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `drop_nair` | 0 | `short_hop_nair:4` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Drop / `short_hop_dair` | 0 | `short_hop_dair:1` |
| Drop / `down_smash` | 0 | `face:opponent, down_smash:1` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
