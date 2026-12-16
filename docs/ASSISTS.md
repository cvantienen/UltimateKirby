# Assistance features

A switch enables an eligibility check. The fighter, target, saved recipe, and current input owner still determine whether the assist can run. The mod submits controller input and relies on Smash for move acceptance.

## Held L and assigned helpers

| Feature | Activation and scope |
| --- | --- |
| **Ledge trap** | Select Ledge mode with the default R3 switch and hold L. A qualifying ledge event selects Neutral, Jump, Roll, Attack, or Drop from the current fighter's saved choices. Ledge shielding uses its own grounded threat checks |
| **Auto Spacing & Attack** | Select Spacing with R3 and hold L. Uses a tracked target, spacing thresholds, and known directional attack data. Retreat and engagement have separate settings. Auto-shield has its own switch |
| **Auto Walk** | Caps eligible manual horizontal stick input while holding L in either mode. Separate caps apply to Ledge and Spacing. Fine input and deliberate attacks keep their controls |
| **Ledge trump** | Assign the built-in to a fighter button and use it near the ledge when the native route is eligible. Down on the D-pad only invokes it if assigned |
| **Turbo t-bag** | Retained saved built-in. Alternates Down and release on local mapper updates, with optional facing creep |
| **Counter** | Lucina's assigned built-in estimates qualifying melee or projectile contact. Its timing estimates affect the request, while native counter startup governs the result |
| **Projectile reflection** | Mr. Game & Watch's bucket adapter requires verified projectile capability facts and available bucket capacity. Missing capability facts suppress the request. A qualifying Down+B request hands back after native startup or cancellation |

See [controller assignments](CONTROLS.md#controller-layouts) and [settings](SETTINGS_REFERENCE.md).

## Defence, movement, and follow-ups

| Feature | Scope |
| --- | --- |
| **Auto Tech** | Predicts supported surface contact and schedules a Guard edge when the native transition permits it |
| **Auto DI / Auto SDI** | Apply configured stick input in supported damage states. SDI gives the final three launch-input frames to DI. Survival is the default DI mode |
| **Auto Mash** | Alternates analog directions in supported clatter states. It starts off by default |
| **Grab avoidance** | Responds to supported ordinary grabs with an eligible grounded spot dodge. A configured follow-up needs confirmed assisted dodge |
| **Out of shield** | Uses the configured shielded grab and backup rules. Shield state, front-target legality, and native readiness govern admission |
| **Auto Tilt** | One Assistance switch enables the directions configured for the fighter. Down/forward/up configuration still controls coverage. A down tilt retains its downward axis and gains the facing correction toward a fresh opponent |
| **Idle crouch** | Kirby's optional grounded posture helper needs eligible ground and a nearby opponent |
| **Kirby follow-ups** | Down-tilt trip and first-hit Fair have separate recognition and input handoffs. Saving a ledge Nair recipe does not configure either follow-up |

Counter, reflection, and Kirby-specific follow-ups use their listed adapters. [Fighter profiles](FIGHTERS.md)

## Reaction rules

Use **Actions → Open rule list** to add and edit rules. Enable the corresponding assist family separately. Use `reaction = "EVENT:MAX_X:MAX_Y"` in a saved recipe. X and Y are absolute fighter-root separation in world units, each from 0 to 100.

| Event | Assist family | Observation |
| --- | --- | --- |
| `auto_roll` | Auto react | Supported opponent roll |
| `auto_spot_dodge` | Auto react | Opponent spot dodge |
| `auto_air_dodge` | Auto react | Supported opponent air dodge or slide |
| `auto_shield_grab` | Automatic grabs | Legal front target while shielding |
| `auto_shield_backup` | Automatic grabs | Shielded backup when the grab does not qualify |
| `auto_grab_dodged` | Grab avoidance | Recovery after a confirmed assisted dodge |

Each fighter has at most one recipe per event. Missing recipes produce no custom response for that event. Shielded grabs can use the separate configured close-range fallback. Offensive responses need known startup, a vulnerable target, and projected contact before the target can act. Airborne responses need native air readiness and an air-compatible tape.

A committed response retains ownership until completion or cancellation. It does not queue later button presses or replay consumed events. Safety, fresh cancellation inputs, and a reserved ledge response have explicit precedence. Mapped delivery confirms an input was sent. Native move startup and contact require separate observations. [Runtime ownership](DEVELOPMENT.md#ownership-and-delivery)

## Older configurations

Fastest Punish, Auto-Parry, autonomous ledge toggling, and the old universal Auto Defense route are retired. Use held-L Ledge/Spacing and the current assist families. Retain compatible older button assignments where supported and replace rejected keys using the [migration table](SETTINGS_REFERENCE.md#migration).
