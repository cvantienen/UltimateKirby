# Pac-Man and Little Mac: resources and grounded choices

Pac-Man uses `pacman` (kind 56); Little Mac uses `littlemac` (52). Both have
independent profile facts and file choices. Old long-grab/ghost planning windows,
adaptive aerial rules and release-on-startup handlers are no longer compiled
recipe behavior.

## Pac-Man resources

A Fruit label does not create stored fruit, choose its identity, install a hydrant
or configure trampoline color. Inspect the neutral-B duration: without stored
fruit it can start Bonus Fruit charging; a longer hold can cycle rather than
throw. Projectile emission is not contact, and no unverified fruit/trampoline
interaction becomes an automatic KO. Author only supported resource checks and
prepare unsupported setup manually. Capture returns manual pummel/throw control.

## Little Mac grounded versus aerial

A Jump-response label is an opponent-event row, not a command to jump. The actual
actions may remain grounded. Little Mac's qualitative aerial hints are deliberately
short coverage, not measured detection limits. Selecting an aerial in Auto Space
requires already-airborne state; it does not spend a jump. KO meter, charge and
counter behavior need verified native adapters rather than guessed recipe names.
An offstage script does not recover automatically.

## Configure, save and expand

Read the preserved reference for [Pacman](fighters/pacman.md) and [Littlemac](fighters/littlemac.md).
Follow [configuration and saving](FIGHTER_CONFIGS.md),
[tuning](FIGHTER_SETTINGS.md) and [extension contracts](FIGHTER_CONFIGS.md#extend-the-rust-code).
Use the exact profile key and existing input actions; new prediction needs a
verified adapter. File edits require restart; current activation is separate.

## Verify the intended outcome

Use [manual calibration](FIGHTERS.md#manual-calibration) to distinguish requested
inputs, native acceptance and contact. Check the fighter-specific state/resource
assumptions above. Tables are preserved snapshots, not installed state or device
certification; no current native telemetry stream is implied.
