# Grab avoidance and follow-up

Grab avoidance predicts an **ordinary standing/dash/pivot grab**, requests one
spot dodge, then optionally runs your fighter's saved after-dodge response.
It is distinct from [enemy Spot punish](REACTION_RULES.md).

## Setup and admission

Use the Grab avoidance row in [Controls](CONTROLS.md).
`grab_dodge_default` is a fighter startup override. Fallback shape settings are
`grab_dodge_lookahead = 6` (accepted 1–8), `grab_dodge_padding = 2` and
`grab_dodge_height = 8`; see [Fighter settings](FIGHTER_SETTINGS.md).
These estimate contact, never resize hurtboxes or change grab timing.

Bounded copied grab motion/activity, position, velocity, facing and reach must
show horizontal/vertical overlap at the **same future time**. Unknown data,
command grabs, air, capture or unavailable native spot-dodge readiness abstain.
Controllable movement/ordinary landing/ready shield candidates can qualify;
this is not idle-only. Active ledge admission suppresses new searches, while
held Counter/Spacing have explicit GrabDodge exceptions in [Mode rules](MODE_RULES.md).

## Dodge and response lifecycle

The earliest qualifying threat requests neutral-horizontal **Down+Shield**.
Before delivery it is bounded/revalidated. After one delivered packet it releases
input while waiting for native `ESCAPE`, rather than queueing repeated dodges.
Duplicates do not spend the budget; native progress and a 24-update watchdog
bound unanswered attempts. Stop pauses progression. Event identity prevents
answering the same already handled grab repeatedly. A new grab with the same
object/status/motion must rearm on observed motion-frame rewind, not just a change
of object or motion ID.

Only the assisted dodge's observed native startup arms
`auto_grab_dodged:MAX_X:MAX_Y` against the original grabber. At the first native
recovery opportunity that target must remain valid/in range; no later chase is
queued. Missing your fighter's own response means **dodge only**. Direct Up-B
uses native readiness/receipt handling; only authored remaining actions run.

Damage/capture, airborne unconfirmed start, target/clock/scope loss, expiry,
mode loss and competing owners cancel. Physical Grab/native capture hand back
pummels and throws. Dodge startup is not proof the grab missed or a punish hit.

Source: `policies/defense/spot_dodge.rs` owns forecasting and `Runtime`
state/output; `policies/execution/grab_handoff.rs` protects delivery handoff.
Public modules remain `policies::spot_dodge` and `policies::grab_handoff`.
Recipe syntax: [Sequence files](SEQUENCE_FILES.md). Verification: [Mode rules](MODE_RULES.md#verification).
