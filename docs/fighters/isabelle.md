# Isabelle

## Configure Isabelle

This page belongs to profile **`isabelle`** (`fighter_kinds::ISABELLE`), not a
roster-position index. Use `[isabelle.settings]` for overrides and
`[isabelle.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Slingshot projectile travel is not a guaranteed contact window. Fair/bair direction, hop, waiting and drift must all be explicit actions; no automatic facing-dependent compiled shot is hidden behind the label. Net-grab reference facts are separate from hitbox geometry.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **70** (`isabelle`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; Down tilt; **Forward tilt**; Party popper; Slingshot |
| Jump | **Nair**; Up air; Slingshot |
| Roll | **Down smash**; Net grab; Slingshot |
| Attack | **Shield > Nair**; Shield > range-checked grab; Shield > Uair; Shield > Fair |
| Drop | **Shield**; Down tilt > shield; Turnip spike (risky); Slingshot |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `isabelle.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `isabelle.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `isabelle.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `isabelle.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `isabelle.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `isabelle.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Neutral Air | 5/8 start; active 5–7 / 8–25; 33 total; 6 landing |
| Forward Air | 10 start; active 10–12 / 13–18 / 19–23; 39 total; 14 landing |
| Back Air | 13 start; active 13–15 / 16–21 / 22–26; 35 total; 14 landing |
| Up Air | 6 start; active 6–7 / 8–31; 42 total; 9 landing |
| Down Air | 11 start; active 11–12 / 13–28; 42 total; 9 landing |
| Forward Tilt | 8 start; active 8–11; 36 total; -- landing |
| Up Tilt | 6 start; active 6–13; 29 total; -- landing |
| Down Tilt | 9 start; active 9–10; 31 total; -- landing |
| Forward Smash | 14 start; active 14–16 / 17–19; 45 total; -- landing |
| Up Smash | 9/14 start; active 9–10 / 14–16 / 17–18; 45 total; -- landing |
| Down Smash | 8/12 start; active 8–9 / 12–13; 43 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 14–16 |
| Dash grab | frames 16–17 |
| Pivot grab | frames 17–19 |
| Standing reach reference | 19.0 world units |
| Shield-grab startup | 18 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 88 |
| Walk speed | 1.14 |
| Initial dash | 1.815 |
| Run speed | 1.48 |
| Air speed | 1.02 |
| Gravity | 0.07 |
| Fall speed | 1.3 |
| Fast fall | 2.08 |
| Short-hop height | 15.69 |
| Full-hop height | 32.5 |

## Execution and calibration

Recipe source: `fighters/isabelle.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 16 | `opponent_input:a+x:0:0:1` |
| Neutral / `down_tilt` | 24 | `opponent_input:a:0:-0.6:1` |
| Neutral / `forward_tilt` | 24 | `opponent_input:a:0.6:0:1` |
| Neutral / `party_popper` | 0 | `opponent_input:a:1:0:23, release:1` |
| Neutral / `slingshot` | 14 | `opponent_input:a+x:1:0:1` |
| Jump / `nair` | 0 | `opponent_input:a+x:0:0:1` |
| Jump / `up_air` | 0 | `opponent_input:a+x:0:1:1` |
| Jump / `forward_air` | 0 | `opponent_input:a+x:1:0:1` |
| Roll / `down_smash` | 0 | `if_facing_opponent, opponent_input:a:0:-1:27, release:1, else_facing, opponent_input:a:0:-1:23, release:1, end_facing` |
| Roll / `grab` | 17 | `check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Roll / `slingshot` | 12 | `opponent_input:a+x:1:0:1` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, check:enemy_in_front:0, range:fighter_range_instant, input:r:0:0:1` |
| Attack / `shield_up_air` | 0 | `shield_until_block:90, opponent_input:a+x:0:1:1` |
| Attack / `slingshot` | 0 | `shield_until_block:90, opponent_input:a+x:1:0:1` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `short_hop_dair` | 0 | `short_hop_dair:1` |
| Drop / `slingshot` | 0 | `face:opponent, short_hop_fair:1` |

See [this fighter's detailed execution notes](../KROOL_ISABELLE_LEDGE.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
