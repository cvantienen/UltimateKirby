# Auto defense: dormant held policy versus active shield defense

The former universal held Auto-defense engine is **not wired into production**.
`policies/defense_response.rs::Defense` has no production caller, and the live
counter adapter does not expose the old `observe_defense` path. Retained types,
geometry helpers and tuning are not evidence that this state machine runs.
Saved `auto_defense_hold` / `auto_defense_toggle` helper names are rejected;
remove or migrate these bindings rather than expecting silent compatibility.

## What remains active

- [Ledge guard](LEDGE_TRAP.md#held-l-defensive-shield) can request ordinary
  grounded Shield during admitted ledge assistance from observed threats.
- [Out of shield](OUT_OF_SHIELD.md) uses grounded shield admission for legal
  front grabs and explicitly configured backup responses. Its guard tail and
  delivery receipts are separate from the dormant universal defense policy.
- [Grab avoidance](GRAB_DODGE.md) requests a native-ready spot dodge against an
  ordinary incoming grab; it is not automatic neutral air dodge.
- [Counter](AUTO_COUNTER.md) remains Lucina-only. Its reuse of
  `defense_response::scaled_body` is geometry reuse, not universal defense.

These paths observe native facts, arbitrate ownership, temporarily overlay
physical controller input for the original mapper, then restore physical
storage. No path modifies fighter status, hitboxes, moves or physics.

## Dormant source and migration

The retained `Defense` model describes ground Shield and air-dodge proposals,
readiness, mapped receipts and bounded retries in portable tests. Those tests
validate the model only; they do not establish live held-defense admission or
native air-dodge delivery. `auto_defense_lead_frames` is a rejected saved name; its reserved schema
position does not connect the model to production or permit roundtripping.

Use current [button choices](CONTROLS.md) and explicit input recipes when
migrating saved files. An authored `shield:4` is a literal bounded Shield
request, not a replacement threat detector or guaranteed defensive response.
Do not promise automatic neutral air dodge from the dormant helper.

Reconnecting such a policy would require explicit observation, native readiness,
owner arbitration, cancellation/reset and mapper receipt wiring with focused
regressions. No such code change or Switch validation is performed by this guide.
