# Mii Brawler

## Configure Mii Brawler

This page belongs to profile **`mii_brawler`** (`fighter_kinds::MII_BRAWLER`), not a
roster-position index. Use `[mii_brawler.settings]` for overrides and
`[mii_brawler.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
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

Native fighter kind **72** (`mii_brawler`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | **Nair**; Down tilt; Forward tilt; Up tilt; Forward smash |
| Jump | **Nair**; Forward air; Up air; Grounded up tilt |
| Roll | **Down smash**; Grab; Down tilt |
| Attack | **Shield > Nair**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Hop nair (near); Hop fair (near); Hop dair (near); Low smash (spacing) |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `mii_brawler.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `mii_brawler.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `mii_brawler.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `mii_brawler.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `mii_brawler.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `mii_brawler.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 2 start; active 2–3; 15 total; -- landing |
| Neutral Air | 3 start; active 3–5 / 6–29; 45 total; 6 landing |
| Forward Air | 8/15 start; active 8–9 / 15–17; 44 total; 11 landing |
| Back Air | 7 start; active 7–9; 39 total; 11 landing |
| Up Air | 6 start; active 6–10; 35 total; 10 landing |
| Down Air | 16 start; active 16–17 / 18; 49 total; 18 landing |
| Forward Tilt | 6 start; active 6–8; 27 total; -- landing |
| Up Tilt | 5 start; active 5–12; 29 total; -- landing |
| Down Tilt | 7 start; active 7–8; 27 total; -- landing |
| Dash Attack | 6 start; active 6–9 / 10–17; 35 total; -- landing |
| Forward Smash | 17 start; active 17–18; 67 total; -- landing |
| Up Smash | 8 start; active 8–12 / 13–14; 47 total; -- landing |
| Down Smash | 9 start; active 9–10; 43 total; -- landing |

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
| Weight | 94 |
| Walk speed | 1.26 |
| Initial dash | 1.97 |
| Run speed | 1.92 |
| Air speed | 1.15 |
| Gravity | 0.192 |
| Fall speed | 1.91 |
| Fast fall | 3.072 |
| Short-hop height | 17 |
| Full-hop height | 35 |

## Execution and calibration

Recipe source: `fighters/mii_brawler.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 15 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 26 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 27 | `opponent_input:a:0.6:0:1` |
| Neutral / `up_tilt` | 25 | `opponent_input:a:0:0.6:1` |
| Neutral / `forward_smash` | 0 | `opponent_input:a:1:0:21, release:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `forward_air` | 3 | `opponent_input:a+x:1:0:1` |
| Jump / `up_air` | 3 | `opponent_input:a+x:0:1:1` |
| Jump / `up_tilt` | 6 | `opponent_input:a:0:0.6:1` |
| Roll / `down_smash` | 0 | `opponent_input:a:0:-1:24, release:1` |
| Roll / `grab` | 25 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `down_tilt` | 24 | `opponent_input:a:0:-0.6:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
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
