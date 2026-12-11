# Yoshi

## Configure Yoshi

This page belongs to profile **`yoshi`** (`fighter_kinds::YOSHI`), not a
roster-position index. Use `[yoshi.settings]` for overrides and
`[yoshi.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Yoshi has down-tilt-facing support but no Kirby idle-crouch or Kirby fair/trip follow-up. Tongue-grab reference data stays exact-kind; do not copy Kirby grab timing. No fixed compiled roll endpoint or adaptive Nair schedule is inherited.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **5** (`yoshi`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | **Nair**; Nair2; Fsmash |
| Jump | **Nair (instant nair, max drift)**; Fw air; Meteor fair (spacing); SHNAIR 1/2 DRIFT; SHNAIR MAX DRIFT; runs SHNAIR |
| Roll | **Tongue grab**; grab shuffle |
| Attack | Shield > nair; **Grab / rear nair** |
| Drop | **Shield**; Down tilt > shield; D AIR; Fw AIR |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| `auto_shield_backup` | — | Shield grab backup | `yoshi.roll.auto_shield_backup` |
| `auto_shield_grab` | — | Automatic grab (shielded) | `yoshi.roll.auto_shield_grab` |
| `shield_hit` | 1 | AUTO OOS Front grab | `yoshi.attack.auto_oos_grab` |
| `shield_hit` | 2 | AUTO OOS Nair | `yoshi.attack.auto_oos_nair` |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 3 start; active 3; 17 total; -- landing |
| Neutral Air | 3 start; active 3–4 / 5–11 / 12–25; 44 total; 7 landing |
| Forward Air | 16 start; active 16–20; 43 total; 12 landing |
| Back Air | 11/14/18 start; active 11 / 14 / 18–19; 55 total; 11 landing |
| Up Air | 5 start; active 5–6; 36 total; 8 landing |
| Down Air | 16/18/20/22/24/26/28/30/32/34/36/38/41 start; active 16 / 18 / 20 / 22 / 24 / 26 / 28 / 30 / 32 / 34 / 36 / 38 / 41; 56 total; 17 landing |
| Forward Tilt | 5 start; active 5–7; 29 total; -- landing |
| Up Tilt | 8 start; active 8–15; 31 total; -- landing |
| Down Tilt | 8 start; active 8–10; 23 total; -- landing |
| Dash Attack | 10 start; active 10–12 / 13–20; 40 total; -- landing |
| Forward Smash | 14 start; active 14–16; 52 total; -- landing |
| Up Smash | 11 start; active 11–13 / 14–16; 46 total; -- landing |
| Down Smash | 7/22 start; active 7–8 / 22–23; 49 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 14–21 |
| Dash grab | frames 16–23 |
| Pivot grab | frames 17–24 |
| Standing reach reference | 26.0 ~ world units |
| Shield-grab startup | 18 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 104 |
| Walk speed | 1.208 |
| Initial dash | 1.98 |
| Run speed | 2.046 |
| Air speed | 1.344 |
| Gravity | 0.08 |
| Fall speed | 1.29 |
| Fast fall | 2.064 |
| Short-hop height | 14.43 |
| Full-hop height | 36.09 |

## Execution and calibration

Recipe source: `fighters/yoshi.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `nair_ledge` | 0 | `opponent_input:x:0:0:1, drift_to_opponent:0.4:10:10, wait:8, facing_input:a:0:0:4, wait:10, facing_input:none:0:-1:4` |
| Neutral / `nair_oppenent` | 0 | `facing_input:x:0:0:1, drift:away_from_opponent:0.61:4, facing_input:a:0:0:2, wait:1, drift:opponent:1:10, wait:3, facing_input:none:0:-1:4` |
| Neutral / `nair_v2` | 0 | `facing_input:a:0:0:19` |
| Jump / `nair` | 0 | `facing_input:a+x:0.35:0:4, drift:opponent:1:20` |
| Jump / `up_air` | 0 | `facing_input:x:0:0:1, wait:5, facing_input:a:1:0:4, drift:away_from_opponent:1:6, wait:5, facing_input:none:0:-1:4` |
| Jump / `forward_air` | 0 | `face:opponent, short_hop_fair:1` |
| Jump / `nair_fast` | 0 | `short_hop_nair, drift:opponent:0.50:10` |
| Jump / `nair_fas-2` | 0 | `short_hop, nair, drift:opponent:1:10` |
| Jump / `nair_fas-3` | 0 | `drift:ledge:100%:4, short_hop_nair, drift:opponent:1:5` |
| Roll / `grab` | 0 | `drift:away_from_opponent:0.61:10, wait:8, range:30, facing_input:r:0:0:4` |
| Roll / `grab_shuffle` | 0 | `wait:1, face:away, wait:1, face:opponent, walk:opponent:10:0.4, grab:fighter_range` |
| Attack / `shield_nair` | 0 | `shield_until_block:90, short_hop_nair:4` |
| Attack / `shield_grab` | 0 | `shield_until_block:90, facing_input:r:0:0:4` |
| Drop / `shield` | 0 | `shield:255` |
| Drop / `down_tilt_shield` | 0 | `down_tilt:1, wait:30, shield:255` |
| Drop / `menu_added_4` | 0 | `facing_input:x:0:0:1, facing_input:a:0:-1:4, drift:opponent:1:15` |
| Drop / `menu_added_5` | 0 | `facing_input:x:0:0:1, wait:9, facing_input:a:1:0:1, drift:away_from_opponent:1:4, wait:11, facing_input:none:0:-1:4` |

See [this fighter's detailed execution notes](../KIRBY_YOSHI_LEDGE.md) for configuration advice,
input distinctions and limitations.

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
