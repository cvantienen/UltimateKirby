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
Use [Ledge trap](LEDGE_TRAP.md) for the shared saved-response lifecycle,
[configuration and saving](FIGHTER_CONFIGS.md) for profile files/restart, and
[tuning](FIGHTER_SETTINGS.md) for settings. Current activation is separate.
New prediction needs a verified adapter; see
[extension contracts](FIGHTER_CONFIGS.md#extend-the-rust-code).

Verify tether takeoff and projectile/resource assumptions with
[manual calibration](CALIBRATION_CARD.md). Reference tables are preserved
snapshots, not installed state or device certification.
