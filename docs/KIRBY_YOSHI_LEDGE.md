# Kirby and Yoshi: recipes versus separate helpers

Kirby (`kirby`, kind 6) and Yoshi (`yoshi`, kind 5) use distinct profile data and
files. Current Nair/Bair/roll-grab labels do **not** invoke the removed conditional
walking, adaptive-hop, native-acceptance nudge or fixed-20-unit endpoint engine.
Every movement, jump, wait, direction and attack belongs to the actual tape.
Do not copy Yoshi's tongue-grab duration from Kirby's standing grab table.

Both expose down/forward/up tilt-facing tuning rows; down's schema fallback is
ON, forward/up OFF. The current Tilt face switch and native mapping still gate
them. Kirby additionally has independent optional idle crouch, trip confirmation
and first-hit-fair landing follow-ups. Yoshi does not inherit those. See
[trip](TRIP_AND_SDI.md), [fair confirmation](KIRBY_FAIR_CONFIRM.md) and
[posture/input rules](INPUT_RECIPES.md). These helpers are not Nair recipe steps.

To add Nair drift, author hop, neutral attack and explicit drift in that order.
A forward stick during attack selection can select fair, so do not infer neutral
attack from the label. A directional Bair needs explicit facing/input axes;
turnaround may require observed confirmation. A roll grab needs explicit movement
and an instant range/facing check when a delayed catch would be unsafe.
Offstage Dair/Fair or Stone input never implies automatic recovery.

## Configure, save and expand

Read the preserved reference for [Kirby](fighters/kirby.md) and [Yoshi](fighters/yoshi.md).
Follow [configuration and saving](FIGHTER_CONFIGS.md),
[tuning](FIGHTER_SETTINGS.md) and [extension contracts](FIGHTER_CONFIGS.md#extend-the-rust-code).
Use the exact profile key and existing input actions; new prediction needs a
verified adapter. File edits require restart; current activation is separate.

## Verify the intended outcome

Use [manual calibration](FIGHTERS.md#manual-calibration) to distinguish requested
inputs, native acceptance and contact. Check the fighter-specific state/resource
assumptions above. Tables are preserved snapshots, not installed state or device
certification; no current native telemetry stream is implied.
