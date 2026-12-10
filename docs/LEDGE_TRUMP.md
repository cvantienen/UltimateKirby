# Ledge trump: one-shot catch attempt

Assign Ledge trump through [Controls](CONTROLS.md). A **fresh press** starts one
attempt; release does not stop an in-flight attempt and holding cannot restart
it. Release/press again to retry. Native catch is not proof an opponent was
actually trumped.

## Input phases

Grounded native-ready activation uses read-only floor probes up to 100 world
units in both directions. The nearest boundary wins; ties prefer native facing.
Failed search produces no movement until a new press. This detects support edges,
not native cliff grabbability.

1. Move outward, full stick while far and 0.55 within eight units.
2. At first native fall, request **inward+Down**, not Down alone.
3. After native status/motion progress, release Down and keep inward input.
4. Native ledge catch/catch-move/wait ends ownership immediately. Follow-up is
   manual; no attack or ledge occupancy/invulnerability write is added.

The assist deliberately permits running offstage. It cannot erase lockout or
make an ungrabbable platform edge grabbable. No mid-attempt target chase/new edge
search is added. Native changes advance a bounded 120-observation budget;
duplicates do not spend it, and stop pauses with no new stick.

Unexpected attack/damage, invalid context/readiness, excessive departure from
the copied edge, expiry or mode/menu/session loss cancel and return controls.
Safety/protected commitments may outrank it; see [Mode rules](MODE_RULES.md).

Source: `policies/ledge/ledge_trump.rs::LedgeTrump`, publicly
`policies::ledge_trump`. Slopes, moving floors, native lockout and actual catch
acceptance require device checks; see [verification limits](MODE_RULES.md#verification).
