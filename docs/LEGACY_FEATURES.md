# Removed and historical features

Old labels, parser metadata, desktop tools, or reference pages do not imply an
active native feature. Migrate deliberately; do not rename old events blindly.

## Universal auto defense

The former universal held Auto-defense engine is not wired into production.
Retired hold/toggle/lead settings are not aliases. Current defense comes from
[ledge shielding](LEDGE_TRAP.md), [out of shield](OUT_OF_SHIELD.md),
[grab avoidance](GRAB_DODGE.md), and [counter](AUTO_COUNTER.md).
Shared response/geometry helpers remain active; removing the old mode does not
mean those helpers are unnecessary.

## Shield pressure

There is no dedicated production Shield-pressure mode. Historical enemy-shield
and shield-origin-roll metadata does not supply the current simple selector with
crossing/vulnerability history or numeric priorities. Use
[reaction rules](REACTION_RULES.md) or [out of shield](OUT_OF_SHIELD.md).

## Two-frame and regrab punish

A hang, regrab, or temporary vulnerability alone does not launch an automatic
attack. Legacy `ledge_regrab` metadata does not restore a hidden punish.
Use explicitly authored [ledge response tapes](LEDGE_TRAP.md) for witnessed
options. Native geometry/protection and timing still determine contact.

## Enemy spot-dodge responses

There is no separate Spot-punish workflow to maintain. Configure
`auto_spot_dodge:MAX_X:MAX_Y` in [Auto react](REACTION_RULES.md).
This responds to an enemy dodge; [grab avoidance](GRAB_DODGE.md) is your own
assisted dodge against an incoming grab.

## Telemetry and remote editing

Historical UDP telemetry and remote editing are not active native services.
Current bounded binary battle recording is separate: see
[recording settings](SETTINGS_REFERENCE.md#installation-routing-and-input-layout).
Desktop viewer/broker controls are not a sender. See
[networking status](UNIFIED_NETWORKING.md) and [Workbench](WORKBENCH.md).

No historical feature is restored by this documentation consolidation.
