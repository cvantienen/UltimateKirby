# Assistance features

A switch enables an eligibility check. The fighter, target, saved recipe, and current input owner still determine whether the assist can run. The mod submits controller input and relies on Smash for move acceptance.

## Held L and assigned helpers

| Feature | Activation and scope |
| --- | --- |
| **Ledge trap** | Select Ledge mode with the default R3 switch and hold L. A qualifying ledge event selects Neutral, Jump, Roll, Attack, or Drop from the current fighter's saved choices. Ledge shielding uses its own grounded threat checks |
| **Auto Spacing & Attack** | Select Spacing with R3 and hold L. Uses a tracked target, spacing thresholds, and known directional attack data. Movement uses native walk thresholds and probes the floor in the proposed direction. Auto-shield has its own switch |
| **Ledge trump** | Assign the built-in to a fighter button and use it near the ledge when the native route is eligible. Down on the D-pad only invokes it if assigned |
| **Turbo t-bag** | Retained saved built-in. Alternates Down and release on local mapper updates, with optional facing creep |
| **Counter** | Lucina's assigned built-in estimates qualifying melee or projectile contact. Its timing estimates affect the request, while native counter startup governs the result |
| **Projectile reflection** | Currently unavailable in the native plugin: verified projectile capability facts are not supplied, so the menu shows Unavailable and no automatic bucket input is submitted. Saved reflection settings remain loadable for a future verified adapter |

See [controller assignments](CONTROLS.md#controller-layouts) and [settings](SETTINGS_REFERENCE.md).

## Defence, movement, and follow-ups

| Feature | Scope |
| --- | --- |
| **Auto Tech** | Predicts supported surface contact and schedules a Guard edge when the native transition permits it |
| **Auto DI / Auto SDI** | Apply configured stick input in supported damage states. SDI gives the final three launch-input frames to DI. Survival is the default DI mode |
| **Auto Mash** | Alternates analog directions in supported clatter states. It starts off by default |
| **Grab avoidance** | Responds to supported ordinary grabs with an eligible grounded spot dodge. A configured follow-up needs confirmed assisted dodge |
| **Out of shield** | A shield hit arms a response. The first safe, ready frame consumes it even when the attacker has left. A legal front grab takes priority over a backup |
| **Auto Tilt** | Enable Manual tools, Auto Tilt and Tilt face: down. A released down-tilt tap can survive one verified turn or crouch-exit transition. The attack waits for fresh facing and target confirmation. Use Tilt Attack for C-stick tilts; a full left-stick flick + A remains a potential smash. |
| **Idle crouch** | Kirby's optional grounded posture helper needs eligible ground and a nearby opponent |
| **Kirby follow-ups** | Enable Combo follow-ups and Trip follow-up. Kirby waits for a confirmed tilt hit and a new grounded slip. One missing victim frame before the smash buffer can be bridged, but forward smash requires the same victim back in reach and in front. First-hit Fair is independent. |

Counter, reflection, and Kirby-specific follow-ups use their listed adapters. [Fighter profiles](FIGHTERS.md)

## Spacing and attack timing

Hold L in Spacing mode. Set the C-stick mapping in [shared settings](SETTINGS_REFERENCE.md#shared-startup-settings) to match your controller. Use automatic attack selection for the widest choice of pokes. A fixed attack waits for that move to be available.

The preferred gap starts at 80% of estimated reach. It increases toward the opponent’s estimated reach plus one unit, up to 95% of your reach. Longer weapons can still reach you. The helper walks away from close pressure and can step back in after a small overshoot of up to 20% when it has a reach advantage. It checks support before moving. When cornered it can attempt a reachable poke.

While holding Spacing or Turbo, attack, special, grab, shield or jump pauses new movement assistance. Release those controls to resume. A mapped spacing attack still gets its required release. Steering alone does not cancel spacing.

Holding Ledge or Spacing blocks new automatic punishes and character follow-ups, not safety, defensive shielding or grab avoidance. A qualified Lucina counter outranks a new punish but yields to an imminent grab. Merely watching for a counter does not reserve input.

Spacing can repeat an attack after the mapper reports the press, the button releases and the native clock advances. It checks transition readiness, projected separation, vulnerability and known active frames. Neither a mapped press nor an estimated contact guarantees a hit.

## Reaction rules

The shared `auto_spot_dodge` switch enables defense against standing, dash and pivot grabs. The recipe named `auto_spot_dodge` responds to an opponent’s dodge. A follow-up to your own assisted dodge uses `auto_grab_dodged` and requires native confirmation. Command grabs are outside this forecast.

Use **Actions → Go to reaction rules** to add and edit rules. Enable the corresponding assist family separately. Use `reaction = "EVENT:MAX_X:MAX_Y"` in a saved recipe. X and Y are absolute fighter-root separation in world units, each from 0 to 100.

| Event | Assist family | Observation |
| --- | --- | --- |
| `auto_roll` | Auto react | Supported opponent roll |
| `auto_spot_dodge` | Auto react | Opponent spot dodge |
| `auto_air_dodge` | Auto react | Supported opponent air dodge or slide |
| `auto_shield_grab` | Automatic grabs | Legal front target while shielding |
| `auto_shield_backup` | Automatic grabs | Shielded backup when the grab does not qualify |
| `auto_grab_dodged` | Grab avoidance | Recovery after a confirmed assisted dodge |

Each fighter has at most one recipe per event. Missing recipes produce no custom response for that event. Shielded grabs can use the separate configured close-range fallback. Offensive responses need known startup, a vulnerable target, and projected contact before the target can act. Airborne responses need native air readiness and an air-compatible tape.

After mapped action delivery, a sequence keeps ownership through its remaining waits and release unless safety, imminent grab avoidance or invalidation interrupts it. Before delivery, higher-ranked eligible responses can replace it. If no action was delivered, the same still-active event can be reconsidered from fresh observations after the blocker clears; range, opening, target identity, and native readiness are checked again. Neutral waits alone do not consume delivery. A mapped gameplay button or partial non-neutral movement counts as delivery. An event with any delivered action, a finished event, or unavailable output after native mapping remains consumed and is never replayed. Ordinary physical input does not cancel a committed tape; explicit until-manual steps still hand control back on new input. Mapped delivery confirms an input was sent. Native move startup and contact require separate observations. [Runtime ownership](DEVELOPMENT.md#ownership-and-delivery)

## Older configurations

Fastest Punish, Auto-Parry, autonomous ledge toggling, and the old universal Auto Defense route are retired. Use held-L Ledge/Spacing and the current assist families. Retain compatible older button assignments where supported and replace rejected keys using the [migration table](SETTINGS_REFERENCE.md#migration).
