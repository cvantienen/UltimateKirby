# Assistance features

A switch enables an eligibility check. The fighter, target, saved recipe, and current input owner still determine whether the assist can run. The mod submits controller input and relies on Smash for move acceptance.

## Held L and assigned helpers

| Feature | Activation and scope |
| --- | --- |
| **Ledge trap** | Select Ledge mode with the default R3 switch and hold L. A qualifying ledge event selects Neutral, Jump, Roll, Attack, or Drop from the current fighter's saved choices. Ledge shielding uses its own grounded threat checks |
| **Auto Spacing & Attack** | Select Spacing with R3 and hold L. Uses a tracked target, spacing thresholds, and known directional attack data. Movement uses native walk thresholds and probes the floor in the proposed direction. Auto-shield has its own switch |
| **Ledge trump** | Assign the built-in to a fighter button and use it near the ledge when the native route is eligible. Down on the D-pad only invokes it if assigned |
| **Turbo t-bag** | Retained saved built-in. Alternates Down and release on local mapper updates, with optional facing creep |

See [controller assignments](CONTROLS.md#controller-layouts) and [settings](SETTINGS_REFERENCE.md).

## Defence, movement, and follow-ups

| Feature | Scope |
| --- | --- |
| **Auto Tech** | Predicts supported surface contact and schedules a Guard edge when the native transition permits it |
| **Auto DI / Auto SDI** | Apply configured stick input in supported damage states. SDI gives the final three launch-input frames to DI. Survival is the default DI mode |
| **Auto Mash** | Alternates analog directions in supported clatter states. It starts off by default |
| **Grab avoidance** | Responds to supported ordinary grabs with an eligible grounded spot dodge. A configured follow-up needs confirmed assisted dodge |
| **Out of shield** | A shield hit arms a response. The first safe, ready frame consumes it even when the attacker has left. A legal front grab takes priority over a backup |
| **Auto Tilt** | Enable Manual tools and Auto Tilt, then configure turn directions for any fighter. Only Kirby and Lucina default to down; forward and up default off for everyone. A released down-tilt tap can survive one verified turn or crouch-exit transition. The attack waits for fresh facing and target confirmation. Use Tilt Attack for C-stick tilts; a full left-stick flick + A remains a potential smash. |
| **Idle crouch** | Off by default for every fighter. Enable it to crouch on safe ground near an opponent when controls are idle. |
| **Kirby follow-ups** | Enable Combo follow-ups and Trip follow-up. Kirby waits for a confirmed tilt hit and a new grounded slip. One missing victim frame before the smash buffer can be bridged, but forward smash requires the same victim back in reach and in front. First-hit Fair is independent. |

Only Kirby has automatic trip and first-hit forward-air follow-ups. Other helpers use shared rules and [fighter data](FIGHTERS.md). Automatic counters and reflectors are retired. Remove retired fighter settings before loading. Manual `down_special` recipes still work.

## Spacing and attack timing

Hold L in Spacing mode. Match the [compiled controller layout](CONTROLS.md#controller-layouts) in Smash. Use automatic attack selection for the widest choice of pokes. A fixed attack waits for that move to be available.

Spacing can retreat from a measured incoming threat when the floor is safe. Only stationary, normal-scale Kirby down tilt currently has measured spacing coverage. On 13.0.5, Training telemetry for motion `0xa18b4d5e5` showed two radius-3.7 spheres on native frames 3–5 (chart frames 4–6), with different joint positions per frame and facing. The prediction projects the opponent’s current measured bounds, not future pose changes. Other moves lack verified coverage and are skipped. Shield and grab avoidance use live collision evidence. Tech uses native contact, not guessed collision rays.

While holding Spacing or Turbo, attack, special, grab, shield or jump pauses new movement assistance. Release those controls to resume. A mapped spacing attack still gets its required release. Steering alone does not cancel spacing.

Holding Ledge or Spacing blocks new automatic punishes and character follow-ups, not safety, defensive shielding or grab avoidance.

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

Each fighter has at most one recipe per event. Missing recipes produce no custom response for that event. Default shield grabs require the fighter’s catalog reach, live scale and startup. Offensive responses need known startup, a vulnerable target, and projected contact before the target can act. Airborne responses need native air readiness and an air-compatible tape.

After mapped action delivery, a sequence keeps ownership through its remaining waits and release unless safety, imminent grab avoidance or invalidation interrupts it. Before delivery, higher-ranked eligible responses can replace it. If no action was delivered, the same still-active event can be reconsidered from fresh observations after the blocker clears; range, opening, target identity, and native readiness are checked again. Neutral waits alone do not consume delivery. A mapped gameplay button or partial non-neutral movement counts as delivery. An event with any delivered action, a finished event, or unavailable output after native mapping remains consumed and is never replayed. Ordinary physical input does not cancel a committed tape; explicit until-manual steps still hand control back on new input. Mapped delivery confirms an input was sent. Native move startup and contact require separate observations. [Runtime ownership](DEVELOPMENT.md#ownership-and-delivery)

## Older configurations

Fastest Punish, Auto-Parry, autonomous ledge toggling, and the old universal Auto Defense route are retired. Use held-L Ledge/Spacing and the current assist families. Retain compatible older button assignments where supported and replace rejected keys using the [migration table](SETTINGS_REFERENCE.md#migration).
