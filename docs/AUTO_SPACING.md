# Auto spacing: directional attacks and retreat

Auto spacing is input-only. It never changes native velocity, physics, hitboxes,
move definitions, animation rate, or fighter status.

## Activate and tune

Select **Spacing** with the **R3 L mode swap** binding, then hold **L**. Release
L to stop requests; this cannot cancel a move already accepted by the engine.
The unified menu uses L + ZL for categories and L + R3 for selection/Actions. Bare R3 keeps its mode-swap assignment even while the menu is visible.

The current policy uses `auto_spacing_minimum_distance` (fallback 15),
`auto_spacing_engagement_range` (20), `auto_spacing_engagement_height` (12),
and the ground/air retreat-stick settings. Per-fighter overrides can differ.
Set engagement range to **0** to disable attacks while testing retreat.
Retired ground/aerial move selectors, startup/reach/commitment and old
speed/drift/braking keys are **rejected**. Reserved schema constants do not
make saved names compatible. Use engagement X/Y and retreat-stick caps;
manual walking is unchanged. The `Builtin::AutoSpacing`/`AutoSpacingToggle`
variants were removed; the active L-selected spacing policy remains unchanged.

## Attack selection and state gates

Within the inclusive horizontal/vertical engagement rectangle, the target's
relative position selects one axis: horizontal on ties, otherwise up/down.
Overlapping roots use observed facing, never an implicit jab/nair fallback.
There is no deliberately selected neutral attack in this mode.

Ground attacks use **A plus a half-strength main stick**, with a mapped
Attack-release/direction-preparation frame before A. Horizontal attacks also
wait for observed facing toward the target. Air attacks use **A plus a
full-strength main-stick direction**. The C-stick is neutralized during attack
ownership, so selection does not depend on its Smash/Tilt/Special configuration.
Horizontal aerials select forward/back according to native facing.

The live adapter checks the selected attack's native transition permission,
ordinary actionable state or native cancel permission, capture/forced-state
restrictions, and hitstop. It does not queue repeated attacks through damage,
shield stun, uncancelable landing lag, or special fall. Spacing does not attack
during jumpsquat, generate jumps, fast-fall, or perform out-of-shield attacks.
If a mapped physical Jump coincides with its attack, the final spacing packet
preserves Jump and suppresses Attack to avoid the jump+attack short-hop macro.
Tap Jump and other user control settings still need in-game verification.

Each delivered attack requires a **delivered non-stopped retreat/release frame**
before another press. Duplicate polls cannot spend that rearm; staying in the
engagement box does not authorize repeated attacks without retreat. A mapper receipt means delivery, not proof the native move started or
hit. Losing readiness invalidates grounded preparation. Target/axis/situation
changes require fresh grounded preparation; missing targets clear it.

## Retreat and safety

Outside attack range, a target closer than minimum distance requests horizontal
stick away from that target. Ground retreat requires copied floor support in
that direction; unknown/unsafe support requests neutral rather than stepping
off an edge. Retreat requires native control and is withheld during stop.
Air retreat has no floor gate. No prediction, hysteresis, inward approach, or
guaranteed braking is provided by the current spacing policy.

Separate **max ground retreat stick %** and **max air retreat stick %** rows
accept 0–100%, stored as normalized values:

```ini
[lucina.settings]
auto_spacing_ground_retreat_stick = 0.50
auto_spacing_air_retreat_stick = 0.75
```

These limit automatic retreat input, not native speed. Zero cannot stop existing
momentum; full ground input can dash when the engine permits it. Attack directions
are independent of retreat caps. Missing targets produce no spacing input.

## Ownership and verification limits

The shared mapper selects one owner, fences stale session/observation packets,
and restores physical controller storage after native mapping. Spacing reserves
automatic-mode inputs while held; native safety retains its existing priority.
Hold/mode loss and invalid gameplay reset spacing state.

Root distances are not hitbox reach or a guarantee of vulnerability, a safe
punish, or a connected hit. Rage, stale moves, multi-hits, SDI, shield health,
latency, and character physics are not modeled by this simple attack selector.
Host regression tests verify input/state logic only. Verify actual tilts,
directional aerials, full-hop behavior, shield/landing recovery, and edge
retreat on the Switch before treating the behavior as TAS-accurate.
