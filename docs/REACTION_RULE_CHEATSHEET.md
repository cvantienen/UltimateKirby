# Reaction-rule cheat sheet

**Legacy priority-builder reference.** The current unified Auto-react controller
uses six `auto_*:MAX_X:MAX_Y` events. `auto_grab` is retired/rejected; `ledge_regrab` is inert. Start with the
[current sequence syntax cheat sheet](SEQUENCE_SYNTAX_CHEATSHEET.md); retained
legacy metadata below does not execute in that unified controller.

**All sections below the live quick reference are dormant model/grammar reference,
not live menu instructions or runtime guarantees.** No production caller was
found for `shield_pressure::Pressure` or the universal `Defense` policy.
The tables describe retained core/editor concepts, not current live controls. Legacy feedback labels are not proof that the unified live controller uses these conditions. [Open the styled, searchable table](REACTION_RULE_CHEATSHEET.html).

[Setup guide](REACTION_RULES.md) · [Editor actions](EDITOR_ACTION_CHEATSHEET.md)

## Current live event quick reference

| Event | Mode / scope | Example |
| --- | --- | --- |
| `auto_roll` | Auto react; opponent ordinary roll | `reaction = auto_roll:30:12` |
| `auto_spot_dodge` | Auto react; opponent spot dodge | `reaction = auto_spot_dodge:30:12` |
| `auto_air_dodge` | Auto react; opponent air dodge | `reaction = auto_air_dodge:40:20` |
| `auto_shield_grab` | Automatic grabs; you shield, target vulnerable/grabbable/front | `reaction = auto_shield_grab:25:10` |
| `auto_grab_dodged` | Grab avoidance; after confirmed assisted dodge recovery | `reaction = auto_grab_dodged:25:10` |
| `auto_shield_backup` | Automatic grabs; configured response when no legal grab wins | `reaction = auto_shield_backup:25:15` |

Each event has at most one saved sequence per fighter. X/Y are maximum absolute
root-position separations, 0–100 world units. No minimum distance, numeric
priority, own-state selector, enemy-side selector or button-toggle control is
offered in the simple editor. Those legacy fields are not current live arbitration.
Native grounded/readiness gates still apply. A check inside the selected tape
can cancel it but does not choose a different response for that consumed event.

Training: Minus → Assist modes → Auto react → L3/R3. Select → A/R3 edits;
+ Add → Left/Right chooses a missing event → A/R3/X creates its draft. The
Automatic grabs and Grab avoidance rows open subsets of that same catalog.
Y alone saves; wait for the result. B/L3 returns to the same assist row.
Start delays/holds/actions are edited normally; saving does not enable a mode.
Current live automatic grabs are shield-only; the fixed fallback is not an
unshielded `auto_grab` recipe. Missing custom follow-up/backup means no such
attack. [Complete current setup and handoff](REACTION_RULES.md).

```ini
[yoshi.roll.roll_starter]
name = Roll starter, not a supplied default
start_delay = 0
timeout = 180
reaction = auto_roll:30:12
actions = check:enemy_in_front:0, range:fighter_range_instant, press:r:4
```

This valid example requests Grab only if its in-tape checks pass. Native input
acceptance and reach still decide the outcome. It does not turn the mode ON.
Do not add it alongside another `auto_roll` for the same fighter.

## Dormant long-form metadata

The retained grammar is `TRIGGER:STATE:MIN_X:MAX_X:MAX_Y:SIDE:PRIORITY[:CONTROL]`.
It describes portable model conditions, not the live simple event editor.
Rich roll crossing/vulnerability, enemy-shield/shield-origin rolls,
confirmed-shield-hit and legacy grab-dodge conditions do not establish a second
live response path. `shield_pressure::Pressure` and universal
`defense_response::Defense` have no production callers.

Do not use old Menu/toggle-group and eight-priority-rule instructions to configure
current Auto react. A retained parser token can be dormant; a known retired saved
name is rejected. These are different contracts. `ledge_regrab` metadata is
inert, and `auto_grab` is rejected. For active shield defense see
[ledge guard](LEDGE_TRAP.md#held-l-defensive-shield) and [OOS](OUT_OF_SHIELD.md).

## Migrate and verify

Preserve meaningful actions in one supported simple event recipe per fighter,
with explicit X/Y limits and in-tape checks. Crossing/vulnerability behavior has
no automatic lossless conversion to first-seen live events. Remove rejected
settings and migrate retired bindings using the [exact migration list](SETTINGS_REFERENCE.md#retired-saved-names-require-migration).
The config.txt fallback remains, but does not bypass rejection.

Training saves are explicit and serialized; a successful parser/save check is
not native move confirmation or a guaranteed punish. Controller proposals pass
ownership/session fences, overlay physical input for the original mapper, then
restore physical storage. No native status, hitbox, move or physics changes occur.
