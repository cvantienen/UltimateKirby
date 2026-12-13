# Auto spacing: attacks and retreat

Hold the assigned **Spacing** mode to request directional attacks and retreat.
Release the hold to end assistance; this cannot cancel a native move already
accepted. See [Controls](CONTROLS.md) for bindings and [Mode rules](MODE_RULES.md)
for defensive handoffs. All output is controller input, never physics edits.

## Settings

| Saved key | Policy fallback | Meaning |
| --- | ---: | --- |
| `auto_spacing_minimum_distance` | 15 | Minimum retreat distance |
| `auto_spacing_engagement_range` | 20 | Horizontal attack-admission bound |
| `auto_spacing_engagement_height` | 12 | Vertical attack-admission bound |
| `auto_spacing_ground_retreat_stick` | 1.0 | Ground retreat stick cap |
| `auto_spacing_air_retreat_stick` | 1.0 | Air retreat stick cap |

Fighter overrides may differ. Stick caps are normalized 0–1 (menu: 0–100%).
Zero engagement range disables attacks; zero stick cannot stop existing momentum.
Retired move selectors and old speed/drift/braking saved names are not restored
by reserved schema fields. See [Settings reference](SETTINGS_REFERENCE.md).

## Attack and rearm

- The current target offset selects one axis: horizontal on ties, otherwise
  up/down. Overlapping roots use native facing, not jab/neutral-air fallback.
- Known directional move startup projects relative root motion through startup
  plus input delay before checking the inclusive X/Y box. Missing move data uses
  current roots; invalid required motion data abstains. This is not hitbox reach.
- Ground requests use half-strength main stick, a delivered direction/Attack
  release preparation, then A. Horizontal ground attacks wait for native facing.
  Air requests use full-strength main stick; facing determines forward/back air.
  Attack ownership neutralizes C-stick.
- Native tilt/aerial readiness and nonstopped play are required. No jumpsquat
  attack, generated jump, fast-fall or spacing-owned OOS attack is added.
- After a delivered attack, a later delivered release and retreat beyond
  `max(minimum_distance, engagement_range + 2)` are needed to rearm. Duplicate
  polls cannot spend that release. Target/axis/situation changes reprepare ground
  attacks; lost readiness or target clears preparation.

## Retreat and preserved controls

Retreat is away from the target, not an inward chase. Before an attack it uses
`max(minimum_distance, engagement_range)`; an observed shield threat can extend
retreat admission. Ground retreat needs safe copied floor support in that
direction; otherwise it owns neutral input. Air retreat has no floor gate.
Native control and nonstopped play still apply.

Held spacing preserves admitted **ledge shield defense, OOS and grab avoidance**
rather than resetting them indiscriminately. A copied shield threat remains eligible
while spacing is held; holding spacing does not erase the threat. Grab avoidance can suspend spacing
output while preserving attack/release history. Physical mapped Jump is retained;
if Jump and spacing Attack coincide, Attack is suppressed to avoid the native
jump+attack short-hop macro. Manual walking outside ownership is unchanged.

Source: `policies/movement/auto_spacing.rs` owns `Spacing` and its `Runtime`;
`src/live/decisions/defense_sampling.rs` evaluates it and mapper delivery
acknowledges output. Public Rust path remains `policies::auto_spacing`.
Input delivery is not move startup or a hit. See [verification limits](MODE_RULES.md#verification).
