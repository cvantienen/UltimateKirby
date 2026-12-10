# Roll and dodge reactions

Use **Auto react** with a selected fighter's saved `auto_roll`,
`auto_spot_dodge` or `auto_air_dodge` recipe. [Reaction rules](REACTION_RULES.md)
is the canonical guide for configuration, readiness, ownership and receipts;
[Sequence files](SEQUENCE_FILES.md) owns the input grammar.

`reaction = auto_roll:MAX_X:MAX_Y` limits horizontal/vertical root separation.
It can recognize ordinary forward/back rolls and supported tech/get-up rolls,
not only shield-origin rolls. The first ready unconsumed observed event wins;
the selector does not wait for vulnerability, predict roll-end hit timing or
apply legacy numeric priority/crossing/side fields.

A committed response locks its target and consumes that event. Cancellation does
not replay the same remembered roll, and another closer target cannot steal the
tape. Missing recipes mean no custom response. The old compiled Kirby/Yoshi
Roll-read/far-smash fallback is retired.

Long-form `roll`, `roll_cross`, `roll_vulnerable` and
`roll_cross_vulnerable` are not aliases for `auto_roll`. Enemy shield-history
rules are a separate [legacy Shield pressure](LEGACY_FEATURES.md#shield-pressure) concept.

Source: `policies/reactions/reaction_rules/automatic_watch.rs`, publicly under
`policies::reaction_rules`; `Runtime` owns policy/output lifecycle. Native
readiness and authored delays still determine when input can start. No optimal
punish or connected hit is guaranteed; see [Mode rules](MODE_RULES.md#verification).
