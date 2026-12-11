# Ice Climbers (Nana)

## Configure Ice Climbers (Nana)

This page belongs to profile **`ice_climbers_nana`** (`fighter_kinds::ICE_CLIMBERS_NANA`), not a
roster-position index. Use `[ice_climbers_nana.settings]` for overrides and
`[ice_climbers_nana.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Nana registration provides exact-kind facts and configuration identity, not a separately selectable fighter or partner AI/desync automation. Do not assume a human-controller profile handoff from a partner animation.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **76** (`ice_climbers_nana`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; **Down tilt**; Forward tilt; Forward smash |
| Jump | **Nair**; Up air; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Nair**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `ice_climbers_nana.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `ice_climbers_nana.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `ice_climbers_nana.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `ice_climbers_nana.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `ice_climbers_nana.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `ice_climbers_nana.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5; 27 total; -- landing |
| Neutral Air | 6 start; active 6–23; 45 total; 7 landing |
| Forward Air | 19 start; active 19–20; 56 total; 10 landing |
| Back Air | 8 start; active 8–11; 35 total; 7 landing |
| Up Air | 7 start; active 7–11; 35 total; 14 landing |
| Down Air | 12 start; active 12–51; 63 total; 20 landing |
| Forward Tilt | 9 start; active 9–10; 29 total; -- landing |
| Up Tilt | 8/11/14/17/20/23/27 start; active 8–9 / 11–12 / 14–15 / 17–18 / 20–21 / 23–24 / 27; 48 total; -- landing |
| Down Tilt | 8 start; active 8–11; 30 total; -- landing |
| Dash Attack | 9 start; active 9–12; 39 total; -- landing |
| Forward Smash | 11 start; active 11–13; 46 total; -- landing |
| Up Smash | 12 start; active 12–17; 49 total; -- landing |
| Down Smash | 9/16 start; active 9–11 / 16; 40 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 8–9 |
| Dash grab | frames 10–11 |
| Pivot grab | frames 10–11 |
| Standing reach reference | 10.0 world units |
| Shield-grab startup | 12 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 92 |
| Walk speed | 1.1088 |
| Initial dash | 1.68 |
| Run speed | 1.683 |
| Air speed | 0.83 |
| Gravity | 0.082 |
| Fall speed | 1.3 |
| Fast fall | 2.08 |
| Short-hop height | 16.75 |
| Full-hop height | 34.69 |

## Execution and calibration

Recipe source: `fighters/ice_climbers_nana.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 16 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 24 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 24 | `opponent_input:a:0.6:0:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:26, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `up_air` | 2 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 6 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:25, release:1, else_facing, opponent_input:a:0:-1:19, release:1, end_facing` |
| Roll / `grab` | 23 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 22 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `drop_nair` | 0 | `short_hop_nair:4` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Drop / `down_smash` | 0 | `face:opponent, down_smash:1` |

Nana has a registered native identity, not an extra selectable fighter or partner
AI/desync tool. The selected-human controller checks still apply.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
