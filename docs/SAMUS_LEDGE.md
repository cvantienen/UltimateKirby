# Samus and Dark Samus: author tether and projectile inputs

Samus (`samus`, kind 3) and Dark Samus (`dark_samus`, kind 4) are separate
profiles, settings and catalogs. They may contain similar recipes, but there is
no runtime alias borrowing the other form's choices. Inspect each current
snapshot before copying a script.

## Tether safety

A ground R requests an ordinary grab; a tether recipe must actually hop and
verify airborne state before R if failed takeoff must not become a ground grab.
The supplied action table shows whether that check exists. Native zair motion,
active spans and root geometry remain read-only references; the file does not
inherit old AIR_LASSO acceptance loops or twelve-frame ownership schedules.
Author explicit holds/releases and calibrate takeoff/input acceptance.

## Missiles and Bomb

Homing/Super missile selection depends on actual directional B input and native
state, not the saved name. Side-B strength, neutral primers and facing waits
must be written explicitly. No hidden travel simulation predicts an arrival
frame. Ground missiles can miss jumps/drops or be shielded/reflected; projectile
limits, travel and stage geometry remain native.

Bomb input requests Down+B, not an immediate explosion. Generation/fuse/collision
are native properties and are not shortened by start_delay. A Drop or Roll row
alone adds neither automatic chase nor recovery. Read the action column rather
than historical compiled startup/release descriptions.

## Configure, save and expand

Read the preserved reference for [Samus](fighters/samus.md) and [Dark Samus](fighters/dark_samus.md).
Follow [configuration and saving](FIGHTER_CONFIGS.md),
[tuning](FIGHTER_SETTINGS.md) and [extension contracts](FIGHTER_CONFIGS.md#extend-the-rust-code).
Use the exact profile key and existing input actions; new prediction needs a
verified adapter. File edits require restart; current activation is separate.

## Verify the intended outcome

Use [manual calibration](FIGHTERS.md#manual-calibration) to distinguish requested
inputs, native acceptance and contact. Check the fighter-specific state/resource
assumptions above. Tables are preserved snapshots, not installed state or device
certification; no current native telemetry stream is implied.
