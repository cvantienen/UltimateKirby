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
| `auto_spacing_ground_speed` | 0.49 | Ground approach stick cap |
| `auto_spacing_maximum_drift` | 1.0 | Air approach stick cap |
| `auto_spacing_ground_retreat_stick` | 1.0 | Ground retreat stick cap |
| `auto_spacing_air_retreat_stick` | 1.0 | Air retreat stick cap |

Fighter overrides may differ. Stick caps are normalized 0–1 (menu: 0–100%).
Zero engagement range disables attacks; zero stick cannot stop existing momentum.
Retired move selectors and minimum-drift/braking fields remain compatibility-only.
Ground speed and maximum drift now control approach, independently of retreat. See [Settings reference](SETTINGS_REFERENCE.md).

## Target selection

The bounded roster pass ranks candidates by entry into the configured interaction
rectangle over a short relative-motion horizon, then projected closest distance.
An incoming or crossing opponent can outrank a nearer separating opponent.
The rank uses existing copied position/velocity values; it is not a hit forecast,
does not add a roster scan, and does not prove the selected move can connect.
Final directional readiness, continuous contact and floor checks remain separate.

## Attack and rearm

- The current target offset selects one axis: horizontal on ties, otherwise
  up/down. Overlapping roots use native facing, not jab/neutral-air fallback.
- Known directional move data projects relative motion at each active frame
  plus input delay before checking the inclusive X/Y box. A closing target can
  qualify later in the same active window instead of only at startup. Contact is
  evaluated continuously within `[first, last + 1)` active intervals, including
  input delay and known vulnerability/actionability deadlines. Bounded analytic
  range crossings handle fast targets that enter and leave between whole frames;
  relative gravity and terminal-speed transitions remain represented. Missing move
  startup or vulnerability/actionability deadlines abstain from attacking. Active
  enemy hitboxes and incoming shield threats also block fresh spacing attacks.
  Fighter catalog walk/air speeds supply movement estimates; configured stick
  caps and live velocity still apply. This is an
  estimated root-range envelope, not native hitbox reach or guaranteed contact.
- Ground requests use half-strength main stick, a delivered direction/Attack
  release preparation, then A. Horizontal ground attacks wait for native facing.
  Air requests use full-strength main stick; facing determines forward/back air.
  Attack ownership neutralizes C-stick.
- Native readiness for the final selected tilt direction/aerial and nonstopped play are required. No jumpsquat
  attack, generated jump, fast-fall or spacing-owned OOS attack is added.
- After a delivered attack, a later delivered release is needed to rearm.
  Retreat continues until `max(minimum_distance, engagement_range) + 2`, or a
  safe in-range attack becomes natively ready after that release. Duplicate
  polls cannot spend the release. Lost readiness or target clears the proposal.

## Retreat and preserved controls

When physical inputs are idle, spacing approaches out-of-range targets with its
approach cap and retreats after acknowledged attacks with its separate retreat cap.
Ground approach is never requested at or inside the configured minimum horizontal
gap, including vertical attack-range misses. It also checks the projected gap
using intended approach speed, current momentum and opponent closing velocity;
if that approach would enter the minimum gap, it holds or retreats instead.
Duplicate polls apply the same restriction. This is input-only spacing, not a
physical barrier: existing momentum or a faster opponent can still close the gap.
Fresh physical movement/actions take priority; attack/release history survives
manual takeover. Only observed incoming contact or an unsafe intended/swept floor
direction permits emergency retreat over physical input. An unavailable floor on
the opposite side alone does not override safe inward movement or neutral input.
Root distance is not emergency evidence. A native incoming-geometry warning
prevents automatic approach and takes precedence over estimated interception;
without threat attribution, an attack against one target cannot prove another
source is safe. Duplicate polls revalidate the newly computed movement direction
against current floor support.

Retreat is away from the target. Before an attack it uses
`max(minimum_distance, engagement_range)`. Horizontal proximity alone does not create a retreat warning
when vertical separation remains outside the configured tolerance. Ground retreat needs safe copied floor support in that
direction; otherwise it owns neutral input. Air retreat has no floor gate.
Native control and nonstopped play still apply.

Spacing and **Auto-shield are independent**. Holding spacing does not enable
shielding when Auto-shield is OFF. When both are active, an admitted shield response
pauses spacing; spacing resumes after the threat/guard tail ends. Configured ledge
shielding remains separate. Incoming-threat tracking stays active for spacing's
emergency retreat even when Auto-shield is OFF; it does not issue shield input.
Held spacing preserves admitted **OOS and grab avoidance** rather than resetting
them indiscriminately. Grab avoidance can suspend spacing
output while preserving attack/release history. Physical mapped Jump is retained;
if Jump and spacing Attack coincide, Attack is suppressed to avoid the native
jump+attack short-hop macro. Manual walking outside ownership is unchanged.

Source: `policies/movement/auto_spacing.rs` owns `Spacing` and its `Runtime`;
`src/live/decisions/defense_sampling.rs` evaluates it and mapper delivery
acknowledges output. Public Rust path remains `policies::auto_spacing`.
Input delivery is not move startup or a hit. See [verification limits](MODE_RULES.md#verification).

Manual movement in held spacing mode uses the shared Auto Walk toggle and
`auto_walk_spacing_percent` cap (0–100). Attacks and authored recipes bypass it;
the automatic ground/air retreat caps above are separate. See
[Auto Walk tuning](FIGHTER_SETTINGS.md#units-and-prerequisite-rules).
