# Assistance features

A switch enables an eligibility check. The fighter, target, saved recipe, and current input owner still determine whether the assist can run. The mod submits controller input and relies on Smash for move acceptance.

## Held L and assigned helpers

| Feature | Activation and scope |
| --- | --- |
| **Ledge trap** | Select Ledge mode with the default R3 switch and hold L. A qualifying ledge event selects Neutral, Jump, Roll, Attack, or Drop from the current fighter's saved choices. Ledge shielding uses its own grounded threat checks |
| **Auto Spacing & Attack** | Select Spacing with R3 and hold L. A reachable attack takes priority. Spacing can step back on safe ground and never walks toward a tracked opponent. Auto Shield has its own switch |
| **Hold to counter** | Assign Auto-counter to Y on a [supported fighter](FIGHTERS.md) and hold physical Y. Lucina ships with this binding. Assist requests Down+B on the first actionable poll with an incoming damaging hit or a projected startup in range. It checks fighters, weapons and items. Spacing and Auto Shield pause while held. Safety, grab avoidance and committed sequences retain priority. |
| **Ledge trump** | Assign the built-in to a fighter button and use it near the ledge when the native route is eligible. Down on the D-pad only invokes it if assigned |
| **Turbo t-bag** | Retained saved built-in. Alternates Down and release on local mapper updates, with optional facing creep |

See [controller assignments](CONTROLS.md#controller-layouts) and [settings](SETTINGS_REFERENCE.md).

## Defence, movement, and follow-ups

| Feature | Scope |
| --- | --- |
| **Auto Tech** | Requires native passive permission and a matching surface. Floor techs wait through launch freeze and upward movement. An airborne touch can qualify when the fighter is moving into the surface and air escape is unavailable. |
| **Auto DI / Auto SDI** | Apply configured stick input in supported damage states. SDI accepts any finite nonnegative damage percentage. It reserves the final three frames or configured delay plus one frame, whichever is longer, for DI. Both switches default to on unless overridden for the fighter. Survival is the default DI mode |
| **Auto Mash** | Alternates analog directions in supported clatter states. It starts off by default |
| **Grab avoidance** | Uses a grounded spot dodge against incoming ordinary grabs and overlapping special grabs. A configured follow-up needs confirmed assisted dodge |
| **Auto Shield** | Guards predicted contact as soon as grounded shielding is available. An incoming threat takes priority over a manual jump. Once the threat clears, manual actions can end the remaining shield hold. |
| **Out of shield** | Holds guard through a block and checks the first legal cancel. A reachable front grab takes priority over the configured backup. |
| **Auto Tilt** | Enable Manual tools and Auto Tilt, then configure turn directions for any fighter. All three directions start off. The included Kirby and Lucina profiles enable down tilt. Lucina also enables up tilt. A released down-tilt tap can survive one verified turn or crouch-exit transition. The attack waits for fresh facing and target confirmation. Use Tilt Attack for C-stick tilts; a full left-stick flick + A remains a potential smash. |
| **Idle crouch** | Off by default for every fighter. Enable it to crouch on safe ground near an opponent when controls are idle. |
| **Kirby follow-ups** | Enable Combo follow-ups and Trip follow-up. Kirby waits for a confirmed tilt hit and a new grounded slip. One missing victim frame before the smash buffer can be bridged, but forward smash requires the same victim back in reach and in front. First-hit Fair is independent. |

Only Kirby has automatic trip and first-hit forward-air follow-ups. Other helpers use shared rules and [fighter data](FIGHTERS.md). Counter toggle and automatic reflectors remain retired. Remove retired fighter settings before loading. Manual `down_special` recipes still work.

## Spacing and attack timing

Hold L in Spacing mode. Match the [compiled controller layout](CONTROLS.md#controller-layouts) in Smash. Use automatic attack selection for the widest choice of pokes. A fixed attack waits for that move to be available.

Automatic selection prefers the earliest projected contact, including against stationary opponents. A forward tilt can attack back toward the opponent after a retreat. When no poke can land, spacing can take a short step away from a rush or nearby swing. It stops once there is room and checks for a hit again. A ledge can prevent that step. While L is held with a tracked opponent, steering can move away but cannot walk forward. Release L to approach.

After an ordinary attack or grab misses, spacing waits for the last active frame to pass. It can also catch a dodge or shield drop when the observed vulnerability and recovery clocks leave time to hit. It checks projected contact again before pressing attack, including controller delay, startup and the opponent’s movement. It skips a punish that would land at or after recovery. Free-moving opponents can still be pressured without waiting for a miss.

The first use of a move can use a close-range estimate based on both fighters’ hurtboxes. This estimate can miss, especially after a change in posture or direction. Missing timing, missing body data or a known miss prevents that estimate.

Assist remembers up to 256 measured strike samples per fighter, object and match. A matching live sample takes priority over the estimate and replaces saved geometry for that frame. A moving fighter can attack when the native tilt transition opens. Kirby’s normal-scale down tilt also has measured reference data. Moves with unresolved equipment variants wait for reliable timing.

While holding Spacing or Turbo, attack, special, grab, shield or jump pauses new movement assistance. Release those controls to resume. A ready spacing attack takes over the controller for the press and release. Steering alone does not cancel spacing.

You can keep holding L during a reaction. A predicted incoming hit delays new Auto React attacks and spacing pokes. Auto Shield takes priority when enabled and available. Otherwise, grounded spacing can retreat from the threatening fighter if the floor is safe. A ready Auto React response can interrupt the extra shield hold once the threat clears. Spacing resumes when the response ends and native controls are available. A committed ledge sequence keeps its own shield response.

Ready reactions take over gameplay buttons, triggers and both sticks on the first legal controller report. Pause and menu controls remain available. An already held button may need one release before a new press. A mapped grab protects against accidental throws until it starts, expires or is interrupted. A rejected grab leaves other responses available.

During a climb, a direct first attack with known startup can wait until it reaches the observed end of protection. A fighter-range check immediately before a grab projects the opponent through startup and delay, checking facing, distance and height. Preview playback retains its saved start delay.

Shield and grounded spacing use the full positive `shield_forecast` plus effective controller delay. A five-frame forecast with six frames of delay checks the next 11 frames. Zero checks current overlap only. Aerial spacing and airborne reactions use a shorter one-frame lead plus delay. Known active windows limit the scan. Live hit checks account for relative speed, airborne gravity and the defender braking to a stop. Delays above 12 frames disable timed shield prediction.

Spacing can repeat an attack after the mapper reports the press, the button releases and the native clock advances. It checks transition readiness, projected separation, vulnerability and known active frames. Neither a mapped press nor an estimated contact guarantees a hit.

**Effective input delay** comes from an isolated mapped jump, guard or grab made from normal-speed idle and confirmed by the matching native startup. Assist counts idle animation progress before startup. It uses the first sample, then the lower of two, then the rolling median of three. The configured `sequence_input_delay_frames` remains the minimum. Repeated polls add no time. Interrupted or ambiguous attempts are discarded.

**Counter timing** uses the fighter’s defensive startup plus configured input delay and a ten-frame forecast. For example, with Lucina and two frames of delay, Assist can react up to 18 frames before projected contact. Shield forecast settings do not change this window. If the mapper delivers Down+B but the fighter stays in the same actionable animation, Assist can retry once after the delivery delay. Frozen frames and repeated polls do not advance the retry.

**Startup estimates** use measured bodies and motion timing for standard attacks, angled tilts and smashes, later swings and unambiguous specials. Measured attack shapes take precedence. An extended charge, a changed trajectory or an unreadable move can defeat the forecast. Grabs use separate defense. A projectile may trigger a counter while its owner stays out of reach. A hit first detected inside the counter’s startup can still land.

**Attack learning** supports shielding, spacing, out-of-shield decisions and counters. Assist remembers up to 64 attack openings per match. It can learn specials and later swings by observing damage turn on after an inactive frame. Learned predictions require a matching opponent, motion, status, facing, scale, situations and playback rate, measured defender bounds and projected overlap. On first sight, these assists can anticipate a known strike, including a numbered jab, when both measured bodies are projected to enter close range during its first active window. This estimate can miss. Once a matching strike is learned, its measured reach and shieldability take precedence. An existing shield stays up through a predicted next swing of the same observed attack. Fast attacks may leave too little time to defend.

**Observation gaps:** A missed gameplay poll passes physical input through and cancels playback. Safe tracking, including learned geometry and confirmed timing samples, can survive one miss. A fresh local snapshot must revalidate the route and target before any new action. A second miss, changed fighter or expired session clears tracking. No old controller report is replayed. Spacing keeps full control during its required attack release.

## Reaction rules

The shared `auto_spot_dodge` switch enables defense against standing, dash and pivot grabs. During startup, Assist checks both fighters’ movement, measured bodies, facing and grab timing. It uses scaled standing reach where available and a close-range estimate otherwise. Once the grab activates, its measured volume takes priority. The recipe named `auto_spot_dodge` responds to an opponent’s dodge. A follow-up to your own assisted dodge uses `auto_grab_dodged` and requires native confirmation. The grab-dodge follow-up checks attack startup, projected reach and any observed recovery deadline. Special grabs without catalog timing require an active, unsuppressed grab volume that already overlaps the measured grounded body. This may be too late to escape. No startup is inferred from the special alone.

Use **Reaction rules** to add and edit rules. Enable the corresponding assist family separately. Use `reaction = "EVENT:MAX_X:MAX_Y"` in a saved recipe. X and Y are absolute fighter-root separation in world units, each from 0 to 100.

| Event | Assist family | Observation |
| --- | --- | --- |
| `auto_roll` | Auto react | Supported opponent roll |
| `auto_spot_dodge` | Auto react | Opponent spot dodge |
| `auto_air_dodge` | Auto react | Supported opponent air dodge or slide |
| `auto_shield_grab` | Automatic grabs | Legal front target while shielding |
| `auto_shield_backup` | Automatic grabs | Shielded backup when the grab does not qualify |
| `auto_grab_dodged` | Grab avoidance | Recovery after a confirmed assisted dodge |

Auto React starts once per observed roll, spot dodge or air dodge as soon as both range limits and the fighter’s native input requirements are met. Opponent invincibility and remaining recovery do not delay it. Saved delays, conditions and waits still apply. An early attack can miss an invincible opponent.

Each fighter can have one recipe per event. A shield hit can bridge up to two new observations while the configured shield options become available. Up-B in another reaction rule cannot spend the block. Guard stays up through hitstop, shieldstun, delays and waits before a punish. A fresh threat postpones the punish. A direct shield cancel retains guard in the same report. Other attacks release shield before playback. A held shield uses standing grab startup. Immediately after a block, Assist uses that fighter’s post-shieldstun startup instead. Grab range uses the smaller of the configured limit and the fighter’s scaled reach when known. Contact is checked again before delivery. Automatic grabs and backups require a known opening long enough for delivery, setup and startup. A block or a nearby vulnerable opponent alone cannot trigger a punish. Assist waits through unresolved swings and skips contact at or after recovery. During an otherwise neutral wait for a mapped grab or Up-B, it keeps ZR held while native guard remains active.

Once the mapper delivers a sequence step, competing modes and ordinary manual input cannot replace its remaining steps, waits or release. An authored neutral reset can be the first step. A deferred button press still needs delivery. Before playback starts, higher-priority responses can win. The same unplayed dodge event can qualify again while it remains in range. Explicit until-manual steps, failed conditions, timeouts, capture, damage, invalid observations and leaving gameplay still end playback. A controller report confirms input delivery. The game determines whether the move starts or connects. [Runtime ownership](DEVELOPMENT.md#ownership-and-delivery)

## Older configurations

Fastest Punish, Auto-Parry, autonomous ledge toggling, and the old universal Auto Defense route are retired. Use held-L Ledge/Spacing and the current assist families. Retain compatible older button assignments where supported and replace rejected keys using the [migration table](SETTINGS_REFERENCE.md#migration).
