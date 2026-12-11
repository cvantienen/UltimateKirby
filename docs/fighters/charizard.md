# Charizard

## Configure Charizard

This page belongs to profile **`charizard`** (`fighter_kinds::CHARIZARD`), not a
roster-position index. Use `[charizard.settings]` for overrides and
`[charizard.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **38** (`charizard`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt**; Headbutt |
| Jump | Nair; Forward air; Up air; **Grounded up tilt** |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Up-B**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Hop dair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up B | `charizard.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `charizard.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up B | `charizard.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `charizard.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `charizard.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `charizard.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 4 start; active 4–5; 22 total; -- landing |
| Neutral Air | 8 start; active 8–20; 39 total; 10 landing |
| Forward Air | 8 start; active 8–9 / 10–12; 45 total; 19 landing |
| Back Air | 14 start; active 14 / 15–16; 45 total; 20 landing |
| Up Air | 12 start; active 12–15; 45 total; 13 landing |
| Down Air | 18 start; active 18–21 / 22–25; 51 total; 21 landing |
| Forward Tilt | 12 start; active 12–13; 37 total; -- landing |
| Up Tilt | 9 start; active 9–12; 33 total; -- landing |
| Down Tilt | 9 start; active 9–10; 30 total; -- landing |
| Dash Attack | 10 start; active 10–12 / 13–20; 39 total; -- landing |
| Forward Smash | 22 start; active 22 / 23–24; 69 total; -- landing |
| Up Smash | 6/14 start; active 6 / 7–9 / 14–19; 46 total; -- landing |
| Down Smash | 14 start; active 14–16; 60 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 8–10 |
| Dash grab | frames 11–13 |
| Pivot grab | frames 12–14 |
| Standing reach reference | 21.4 world units |
| Shield-grab startup | Unknown |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 116 |
| Walk speed | 1.187 |
| Initial dash | 2.288 |
| Run speed | 2.2 |
| Air speed | 1.103 |
| Gravity | 0.11 |
| Fall speed | 1.52 |
| Fast fall | 2.432 |
| Short-hop height | 15.43 |
| Full-hop height | 32 |

## Execution and calibration

Recipe source: `fighters/charizard.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 17 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 24 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 21 | `opponent_input:a:0.6:0:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:26, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 1 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 4 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:17, release:1` |
| Roll / `grab` | 23 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 22 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, input:b:0:1:1` |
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
