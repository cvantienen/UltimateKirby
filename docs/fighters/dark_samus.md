# Dark Samus

## Configure Dark Samus

This page belongs to profile **`dark_samus`** (`fighter_kinds::DARK_SAMUS`), not a
roster-position index. Use `[dark_samus.settings]` for overrides and
`[dark_samus.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Dark Samus has its own kind/profile/catalog. It does not borrow Samus selections or automatically alias her scripts. Copying a reviewed tether/missile recipe is an explicit configuration action; keep this form's data and saved settings independent.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **4** (`dark_samus`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; **Down tilt**; Forward tilt; Short-hop zair; Homing missile; Super missile; Cannon f-smash |
| Jump | **Nair**; Short-hop zair; Flame fair; Up air; Homing missile; Super missile |
| Roll | **Down smash**; Grab; Move > zair; Homing (stay back); Super (stay back) |
| Attack | Shield > Nair; Shield > range-checked grab; **Shield > Up-B**; Shield > Zair; Shield > Fair; Shield > Uair |
| Drop | **Shield**; Down tilt > shield; Immediate down-B; Short-hop zair; Homing missile; Super missile; Flame fair (stay back) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Up B | `dark_samus.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Up B | `dark_samus.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Up B | `dark_samus.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Up B | `dark_samus.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `dark_samus.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Up B | `dark_samus.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 3 start; active 3–4; 17 total; -- landing |
| Neutral Air | 8/14 start; active 8–11 / 14–15 / 16–22; 45 total; 9 landing |
| Forward Air | 6/12/18/24/30 start; active 6–7 / 12–13 / 18–19 / 24–25 / 30–31; 59 total; 14 landing |
| Back Air | 9 start; active 9–10 / 11–14; 41 total; 14 landing |
| Down Air | 17 start; active 17–18 / 19–21 / 22–23; 48 total; 12 landing |
| Forward Tilt | 8 start; active 8–10; 33 total; -- landing |
| Up Tilt | 15 start; active 15–18; 39 total; -- landing |
| Down Tilt | 6 start; active 6–8; 44 total; -- landing |
| Dash Attack | 8 start; active 8–9 / 10–13 / 14–18; 41 total; -- landing |
| Forward Smash | 10 start; active 10–11; 48 total; -- landing |
| Up Smash | 11/15/19/23/27 start; active 11–12 / 15–16 / 19–20 / 23–24 / 27–28; 56 total; -- landing |
| Down Smash | 9/17 start; active 9–10 / 17–18; 44 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 15–22 |
| Dash grab | frames 17–24 |
| Pivot grab | frames 18–25 |
| Standing reach reference | 42.2 world units |
| Shield-grab startup | 19 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 108 |
| Walk speed | 1.115 |
| Initial dash | 1.87 |
| Run speed | 1.654 |
| Air speed | 1.103 |
| Gravity | 0.075 |
| Fall speed | 1.33 |
| Fast fall | 2.128 |
| Short-hop height | 18 |
| Full-hop height | 37 |

## Execution and calibration

Recipe source: `fighters/dark_samus.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 13 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 27 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 25 | `opponent_input:a:0.6:0:1` |
| Neutral / `zair` | 0 | `short_hop:1, wait:2, grab` |
| Neutral / `homing_missile` | 0 | `face:opponent, side_special:1:0.5` |
| Neutral / `super_missile` | 0 | `face:opponent, side_special:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:26, release:1` |
| Jump / `nair` | 2 | `opponent_input:a+x:0:0:1` |
| Jump / `zair` | 0 | `short_hop:1, wait:2, grab` |
| Jump / `forward_air` | 5 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 6 | `opponent_input:a+x:0:1:1` |
| Jump / `homing_missile` | 0 | `face:opponent, side_special:1:0.5` |
| Jump / `super_missile` | 0 | `face:opponent, side_special:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:25, release:1, else_facing, opponent_input:a:0:-1:17, release:1, end_facing` |
| Roll / `grab` | 16 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `zair` | 0 | `short_hop:1, wait:2, grab` |
| Roll / `homing_missile` | 0 | `face:opponent, side_special:1:0.5` |
| Roll / `super_missile` | 0 | `face:opponent, side_special:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_b` | 0 | `shield_until_block:90, input:b:0:1:1` |
| Attack / `shield_zair` | 0 | `shield_until_block:90, check:enemy_in_front:0, input:x:0:0:1, wait:2, check:self_airborne:0, input:r:0:0:1` |
| Attack / `shield_fair` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `bomb` | 0 | `face:opponent, down_special:1` |
| Drop / `zair` | 0 | `short_hop:1, wait:2, grab` |
| Drop / `homing_missile` | 0 | `face:opponent, side_special:1:0.5` |
| Drop / `super_missile` | 0 | `face:opponent, side_special:1` |
| Drop / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |

See [this fighter's detailed execution notes](../SAMUS_LEDGE.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
