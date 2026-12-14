# Configurable reaction rules

A **recipe** is an input tape, a **reaction** is an observed event that may start
it, and a **mode** admits an event family. Saving a recipe does not enable all
assists. Automation is input-only; delivery is not native startup or a hit.

## Current simple events

Use `reaction = EVENT:MAX_X:MAX_Y`, with each bound 0–100 world units.
X/Y are absolute horizontal/vertical fighter-root separation, not diagonal
range, stage height or hitbox reach. Each fighter has at most one recipe per
simple event; missing recipes are not implicitly borrowed from other fighters.

Automatic offensive recipes require identifiable startup, known vulnerability
and actionability deadlines, and projected contact inside the configured X/Y
limits. Ambiguous directional inputs or observation-dependent attack branches
abstain instead of assuming zero startup. Nonoffensive input tapes remain
available. A rejected proposal does not consume the opponent event; delivered
responses retain their existing receipt/ownership lifecycle.

| Event | Mode | Trigger |
| --- | --- | --- |
| `auto_roll` | Auto react | Ordinary roll or supported tech/get-up roll |
| `auto_spot_dodge` | Auto react | Ordinary enemy spot dodge |
| `auto_air_dodge` | Auto react | Enemy air dodge/slide |
| `auto_shield_grab` | Automatic grabs | Legal vulnerable front target while you shield |
| `auto_grab_dodged` | Grab avoidance | Recovery after your assisted dodge confirms |
| `auto_shield_backup` | Automatic grabs | Configured backup when no legal grab wins |

Missing roll/dodge/follow-up recipes mean no custom response; missing shield
backup means no backup attack. The fixed shielded-grab fallback has separate
range settings, not a seventh event or unshielded dash-grab chase.

## Configure in Training

Open the relevant mode's Training list with L + R3; L + ZR opens Actions
for Add/Manage, and L + Y saves. See [menu commands](LEDGE_MENU.md). Edit a current
event or add a missing one, then edit actions, delays and maximum X/Y limits.
The simple editor does not expose legacy priority/minimum-range/side/crossing
fields. Preview is explicit; Save is explicit, not autosave. Outside Training,
editing/testing/saving is unavailable. Saved text and current session selection
have different lifecycles. [Sequence files](SEQUENCE_FILES.md) is canonical for
headers, actions, controller names, validation and save safety.

Example starter (not bundled defaults or measured punish reach):

```toml
[kirby.roll.practice_roll]
name = "Practice roll response"
start_delay = 0
timeout = 120
reaction = "auto_roll:18:12"
actions = "input:a:0:-1:2, wait:1"
```

A zero start delay means immediate input on admission, not synchronization to
opponent recovery. Buttons must match the selected game mapping.

## Selection and native readiness

The first ready unconsumed observed event in bounded target order wins. The
simple selector does **not** wait for vulnerability, score numeric priorities,
track shield-origin crossing or choose the nearest later target. A configured
check runs after selection; failure cancels rather than selecting a fallback
for that same event.

Grounded movement/ordinary landing/ready shield can admit responses. Airborne
responses are also supported when native air-attack control is ready and the
recipe is air-compatible: not `ground_only`, no Grab, and only permitted literal
input/tap, wait, C-stick or empty actions. Airborne admission is not permission
for grounded spatial/chase actions or arbitrary recovery cancellation.
Direct initial Up-B retains specific native availability checks. Hitstop,
capture, shieldstun or excluded recovery cannot queue a new response; a still
current unconsumed event may qualify when readiness returns.

## Ownership, receipts and cancellation

A committed response locks its target and consumes the event; later targets do
not steal it and cancellation does not replay it. Tapes own their scheduled
inputs, including neutral waits. Native progress spends duration; stop and
duplicate observations do not. Unsafe gaps cancel rather than burst missed taps;
no crossed input boundary is rebased to replay the next tap later. Temporary
ownership suppression cancels committed playback without consuming fresh events
that never acquired playback. Those events remain eligible only while current
native event observations continue; missing/ended events expire.

A missing locked follow observation does not cancel a remaining literal-only
tail. Spatial/opponent-relative steps still need the current locked target,
and pending Up-B delivery receipts still require fresh finite target facts.
`ground_only` constrains playback separately from starting admission.

A usable immediate Auto-react Up-B can replace an **undelivered** automatic grab.
Once Grab is delivered, its protected receipt cannot become Special or a throw.
Native catch/pull/hold/pummel/throw returns manual control. Direct Up-B can leave
an **input-free**, bounded receipt awaiting startup; confirmation resumes the
next authored step with full duration, with no invented fighter-specific tail.
Ordinary manual `up_b` is just input, not a universal native retry engine.

Target/scope/clock loss, damage/capture/death, expiry or disabled admission can
cancel. Active ledge selection suspends ordinary new automatic searches. Held
spacing explicitly preserves admitted OOS/grab/guard defense; Counter-held
admission has its own exceptions. [Mode rules](MODE_RULES.md) is authoritative
for priorities, safety and lifecycle fences. Ordinary physical intent does not
cancel every owned tape; explicit until-manual actions do hand back.

## Legacy migration

Rich long-form roll/cross/vulnerability, spot-dodge and
confirmed-shield-hit metadata is not a second live unified workflow. Retained
parser/model/editor structures cannot activate absent production policies. See
[legacy grammar](REACTION_RULE_CHEATSHEET.md),
and [Auto defense](LEGACY_FEATURES.md#universal-auto-defense).

`auto_grab` is rejected; retained `ledge_regrab` is inert. Old helper bindings
and retired saved names require explicit migration in
[Settings reference](SETTINGS_REFERENCE.md). Preserve meaningful actions/checks
manually; converting to a simple event does not preserve legacy vulnerability
or crossing semantics automatically.

Source: `policies/reactions/reaction_rules.rs` and its `automatic_watch.rs` child;
`Runtime` owns policy/output lifecycle. Public module remains
`policies::reaction_rules`. For shield and assisted-dodge specifics see
[Out of shield](OUT_OF_SHIELD.md) / [Grab avoidance](GRAB_DODGE.md).
[Verification limits](MODE_RULES.md#verification): release/host checks are not
Switch/native timing certification.
