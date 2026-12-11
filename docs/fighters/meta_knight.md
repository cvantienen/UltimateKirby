# Meta Knight

## Configure Meta Knight

This page belongs to profile **`meta_knight`** (`fighter_kinds::META_KNIGHT`), not a
roster-position index. Use `[meta_knight.settings]` for overrides and
`[meta_knight.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **29** (`meta_knight`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; **Cape slash** |
| Jump | **Nair**; Forward air; Up air; Grounded up tilt |
| Roll | **Down smash**; Grab |
| Attack | **Shield > Up-B**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Hop nair (near); Hop fair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up B | `meta_knight.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `meta_knight.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up B | `meta_knight.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `meta_knight.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `meta_knight.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `meta_knight.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Neutral Air | 6 start; active 6–7 / 8–20; 43 total; 7 landing |
| Forward Air | 9/12/15 start; active 9 / 12 / 15; 39 total; 10 landing |
| Back Air | 7/13/20 start; active 7–8 / 13–14 / 20–21; 51 total; 11 landing |
| Up Air | 6 start; active 6; 26 total; 9 landing |
| Down Air | 4 start; active 4; 27 total; 9 landing |
| Up Tilt | 8 start; active 8–10 / 11–14; 34 total; -- landing |
| Down Tilt | 3 start; active 3–4; 18 total; -- landing |
| Dash Attack | 7 start; active 7–11; 32 total; -- landing |
| Forward Smash | 24 start; active 24; 41 total; -- landing |
| Up Smash | 8/12/17 start; active 8 / 12 / 17; 49 total; -- landing |
| Down Smash | 4/9 start; active 4 / 9; 37 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 7–8 |
| Dash grab | frames 11–12 |
| Pivot grab | frames 12–13 |
| Standing reach reference | 11.5 world units |
| Shield-grab startup | 11 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 80 |
| Walk speed | 1.239 |
| Initial dash | 2.211 |
| Run speed | 2.09 |
| Air speed | 1.04 |
| Gravity | 0.11 |
| Fall speed | 1.66 |
| Fast fall | 2.656 |
| Short-hop height | 13.92 |
| Full-hop height | 32 |

## Execution and calibration

Recipe source: `fighters/meta_knight.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 18 | `opponent_input:a+x:0:0:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:30, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 2 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 5 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 3 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:28, release:1, else_facing, opponent_input:a:0:-1:23, release:1, end_facing` |
| Roll / `grab` | 24 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, input:b:0:1:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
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
