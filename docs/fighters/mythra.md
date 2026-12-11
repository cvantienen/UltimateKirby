# Mythra

## Configure Mythra

This page belongs to profile **`mythra`** (`fighter_kinds::MYTHRA`), not a
roster-position index. Use `[mythra.settings]` for overrides and
`[mythra.neutral.my_response]` (or jump/roll/attack/drop) for an authored option.
Generated tables below were refreshed from this profile’s TOML file and canonical
fighter data. Maintained override/support notes are separate; neither is device certification.

[Configure and save](../FIGHTER_CONFIGS.md), [tune](../FIGHTER_SETTINGS.md),
and [calibrate](../FIGHTER_EXECUTION.md) through the shared guides.
See [reference conventions](../FIGHTERS.md#reference-conventions) before using the tables.

### Supplied fighter overrides

No fighter-specific overrides are listed in this snapshot. Shared settings and
exact-kind facts remain the baseline, not proof that every assist is active.

### Support and extension boundary

Mythra and Pyra are separate exact-kind profiles. The supplied five ledge rows contain Custom starters with wait:0, not attacks. Save before swapping forms; a profile swap clears outgoing selections/tapes and resolves the incoming identity rather than borrowing another fighter's recipe.

[Extend with existing actions](../FIGHTER_CONFIGS.md#extend-the-rust-code) under
this exact profile key; new native prediction requires a verified adapter.

<!-- BEGIN GENERATED FIGHTER REFERENCE -->

[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)

Native fighter kind **91** (`mythra`). Source snapshot, not live menu state.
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
| Jab 1 | 2 start; active 2–4; 20 total; -- landing |
| Forward Air | 8 start; active 8–11; 37 total; 10 landing |
| Back Air | 10 start; active 10–11 / 12; 33 total; 10 landing |
| Up Air | 9 start; active 9–13; 30 total; 8 landing |
| Down Air | 13 start; active 13–15 / 16; 40 total; 11 landing |
| Forward Tilt | 8 start; active 8–9; 25 total; -- landing |
| Up Tilt | 7 start; active 7–12; 26 total; -- landing |
| Down Tilt | 5 start; active 5–7; 20 total; -- landing |
| Dash Attack | 9 start; active 9–10; 39 total; -- landing |
| Forward Smash | 14 start; active 14–17; 49 total; -- landing |
| Down Smash | 8/14 start; active 8–10 / 14–16; 44 total; -- landing |

### Grab data

| Setting | Fighter data |
| --- | --- |
| Standing grab | frames 6–7 |
| Dash grab | frames 11–12 |
| Pivot grab | frames 12–13 |
| Standing reach reference | 12.0 world units |
| Shield-grab startup | 10 |

Reach is an approximate root-based reference, not an animated grab/hurtbox model.
The file decides whether to request an explicit range check. No native timing gate
is inferred from this table; input delivery and the game's buffering rules still matter.

## Baseline fighter stats

[Fighter Data](../FIGHTER_DATA.md) baseline, not live instance modifiers.

| Stat | Fighter data |
| --- | --- |
| Weight | 92 |
| Walk speed | 1.42 |
| Initial dash | 2.45 |
| Run speed | 2.41 |
| Air speed | 1.22 |
| Gravity | 0.137 |
| Fall speed | 1.87 |
| Fast fall | 2.992 |
| Short-hop height | Unknown |
| Full-hop height | Unknown |

## Execution and calibration

Recipe source: `fighters/mythra.toml`, loaded independently at startup.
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
