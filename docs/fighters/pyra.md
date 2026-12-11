# Pyra

## Configure Pyra

This page belongs to profile **`pyra`** (`fighter_kinds::PYRA`), not a
roster-position index. Use `[pyra.settings]` for overrides and
`[pyra.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Pyra and Mythra are separate exact-kind profiles. The supplied five ledge rows contain Custom starters with wait:0, not attacks. Save before swapping forms; a profile swap clears outgoing selections/tapes and resolves the incoming identity rather than borrowing another fighter's recipe.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **90** (`pyra`). Source snapshot, not live menu state.
See [reference conventions](../FIGHTERS.md#reference-conventions).

## Saved ledge responses

Bold marks the supplied file default, not a Rust default or current selection.
[Menu and activation](../CONTROLS.md).

| Row | Saved choices, in menu order |
| --- | --- |
| Neutral | **Custom (edit in Training)** |
| Jump | **Custom (edit in Training)** |
| Roll | **Custom (edit in Training)** |
| Attack | **Custom (edit in Training)** |
| Drop | **Custom (edit in Training)** |

Labels are authored configuration; inspect ordered inputs below. The game decides acceptance.

## Saved assist rules

Saved records are not proof of current trigger admission. See
[assist-record conventions](../FIGHTERS.md#saved-assist-records).

| Assist trigger | Priority | Saved rule | Section |
| --- | --- | --- | --- |
| — | — | No saved assist rules in the supplied master | — |

## Native move reference (not scheduling)

Inclusive animation-frame spans, not input schedules. Preserve multihit gaps;
ambiguous entries remain unverified reference data.

| Move | Stored frames |
| --- | --- |
| Jab 1 | 3 start; active 3–5; 21 total; -- landing |
| Neutral Air | 11 start; active 11–16 / 17–22; 56 total; 15 landing |
| Forward Air | 11 start; active 11–14; 48 total; 14 landing |
| Back Air | 16 start; active 16–17 / 18; 49 total; 14 landing |
| Up Air | 13 start; active 13–17; 57 total; 8 landing |
| Down Air | 17 start; active 17 / 18 / 19–20; 65 total; 14 landing |
| Forward Tilt | 12 start; active 12–13; 37 total; -- landing |
| Up Tilt | 11 start; active 11–16; 39 total; -- landing |
| Down Tilt | 9 start; active 9–11; 26 total; -- landing |
| Dash Attack | 17 start; active 17–18; 52 total; -- landing |
| Forward Smash | 20 start; active 20–23; 67 total; -- landing |
| Up Smash | 15/17 start; active 15–16 / 17–23 / 24–33; 66 total; -- landing |
| Down Smash | 12/18 start; active 12–14 / 18–20; 47 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 7–8 |
| Dash grab | frames 12–13 |
| Pivot grab | frames 13–14 |
| Standing reach reference | 12.0 world units |
| Shield-grab startup | 11 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 98 |
| Walk speed | 0.92 |
| Initial dash | 1.69 |
| Run speed | 1.38 |
| Air speed | 1.1 |
| Gravity | 0.078 |
| Fall speed | 1.62 |
| Fast fall | 2.592 |
| Short-hop height | Unknown |
| Full-hop height | Unknown |

## Execution and calibration

Recipe source: `fighters/pyra.toml`, loaded independently at startup.
`start_delay` and waits are explicit; native move tables do not schedule them.

| Situation / ID | Start delay | Ordered inputs |
| --- | --- | --- |
| Neutral / `custom` | 0 | `wait:0` |
| Jump / `custom` | 0 | `wait:0` |
| Roll / `custom` | 0 | `wait:0` |
| Attack / `custom` | 0 | `wait:0` |
| Drop / `custom` | 0 | `wait:0` |

[Calibrate manually](../FIGHTERS.md#manual-calibration); no on-device reliability
is established by these tables.

## Source and edits

[Sources and maintenance](../FIGHTERS.md#sources-and-maintenance) distinguish
generated tables from maintained guidance. External file edits need a
Smash restart; Rust/data changes require a separately authorized build/install.

<!-- END GENERATED FIGHTER REFERENCE -->
