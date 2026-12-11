# Luigi

## Configure Luigi

This page belongs to profile **`luigi`** (`fighter_kinds::LUIGI`), not a
roster-position index. Use `[luigi.settings]` for overrides and
`[luigi.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

These preserved supplied values are **not schema fallbacks or installed state**.
Check the active file; omitted keys retain resolved defaults. Dormant tuning
does not restore removed behavior.

| Key | Supplied value |
| --- | --- |
| `walk_strength` | `0.49999985` |

### Support and extension boundary

Uses the shared file-authored runner. Registration does not grant
[counter/reflection or Kirby follow-up adapters](../FIGHTERS.md#capability-is-not-roster-coverage).

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **9** (`luigi`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | Nair; F ball Grab; **dash** |
| Jump | Nair; **dash** |
| Roll | Down smash; **Grab** |
| Attack | Shield > Nair; **Shield > range-checked grab** |
| Drop | **Shield**; Down tilt > shield |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_air_dodge` | — | Air dodge > Neutral Air | `luigi.roll.auto_air_dodge` |
| `auto_grab_dodged` | — | Dodged grab > Neutral Air | `luigi.roll.auto_grab_dodged` |
| `auto_roll` | — | Roll > Neutral Air | `luigi.roll.auto_roll` |
| `auto_shield_backup` | — | Shield backup > Neutral Air | `luigi.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `luigi.roll.auto_shield_grab` |
| `auto_spot_dodge` | — | Spot dodge > Neutral Air | `luigi.roll.auto_spot_dodge` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 2 start; active 2–3; 18 total; -- landing |
| Neutral Air | 3 start; active 3–5 / 6–31; 44 total; 8 landing |
| Forward Air | 7 start; active 7–10; 23 total; 13 landing |
| Back Air | 6 start; active 6–7 / 8–13; 44 total; 10 landing |
| Up Air | 5 start; active 5–7 / 8–11; 26 total; 7 landing |
| Down Air | 10 start; active 10 / 11–14; 28 total; 12 landing |
| Forward Tilt | 5 start; active 5–7; 32 total; -- landing |
| Up Tilt | 5 start; active 5–10; 27 total; -- landing |
| Down Tilt | 5 start; active 5–8; 13 total; -- landing |
| Dash Attack | 4/8/12/16/25 start; active 4 / 8 / 12 / 16 / 25; 47 total; -- landing |
| Forward Smash | 12 start; active 12–13; 41 total; -- landing |
| Up Smash | 9 start; active 9–13; 39 total; -- landing |
| Down Smash | 6/14 start; active 6–7 / 14–15; 37 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 14–20 |
| Dash grab | frames 16–22 |
| Pivot grab | frames 17–24 |
| Standing reach reference | 29.8 world units |
| Shield-grab startup | 18 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 97 |
| Walk speed | 1.134 |
| Initial dash | 1.815 |
| Run speed | 1.65 |
| Air speed | 0.77 |
| Gravity | 0.083 |
| Fall speed | 1.32 |
| Fast fall | 2.112 |
| Short-hop height | 19.98 |
| Full-hop height | 44 |

## Execution and calibration

Recipe source: `fighters/luigi.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair` | 0 | `short_hop:1, drift:opponent:0.5:10, opponent_input:a:0:0:1` |
| Neutral / `down_tilt` | 0 | `opponent_input:b:0:0:4, range:fighter_range, wait:30, input:r:0:0:1` |
| Neutral / `forward_tilt` | 20 | `drift:opponent:1:4, opponent_input:a:0.6:0:4` |
| Jump / `nair` | 0 | `short_hop:1, opponent_input:a:0:0:1, drift:opponent:1:10` |
| Jump / `dash` | 0 | `drift:opponent:1:4, opponent_input:a:0.6:0:1` |
| Roll / `down_smash` | 0 | `drift:away_from_opponent:1:4, opponent_input:a:0:-1:20, wait:1` |
| Roll / `grab` | 0 | `drift:away_from_opponent:0.5:4, wait:10, range:fighter_range, press:r:4` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, opponent_input:a+x:0:0:1` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, range:fighter_range, input:r:0:0:4` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |

See [this fighter's detailed execution notes](../FIGHTER_ADDITIONS.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
