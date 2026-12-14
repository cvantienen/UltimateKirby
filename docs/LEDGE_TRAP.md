# Ledge trap: saved responses

Ledge trapping observes an opponent option and plays the selected fighter's
saved input row. Missing/empty rows mean no response: there is no compiled
Kirby/Yoshi move picker, automatic two-frame punish or throw fallback.

Use the assigned Ledge assist hold/toggle via [Controls](CONTROLS.md).
Releasing a hold ends new acquisition, but an already selected response keeps
its activation until completion. Competing spacing/counter/button holds do not
cancel that tape. Native safety and explicit recipe handback still apply. Enabled
selection is not native readiness. Active ledge admission suppresses new ordinary
automatic roll/dodge/grab searches, while committed receipts and safety retain
[mode protections](MODE_RULES.md).

## Recognition

| Native option | Saved slot |
| --- | --- |
| Normal climb | Neutral get-up |
| Roll | Roll |
| Get-up attack | Attack |
| Jump stages | Jump |
| Air release after witnessed hang, excluding damage/capture | Drop |
| Still hanging | Watch only |

Current options and first-seen previous-option statuses can select a response
even when the hang/option transition was missed. Options use the larger follow
bounds during acquisition, so an inland roll is not rejected by the hang box.
Tracking locks the target and optional copied cliff anchor. Acquiring a tape
claims one response per observed visit, even before its start delay ends. A
preempted pending tape is not retried by releasing/re-enabling activation; a
fresh observed hang/ledge visit rearms. Hanging does not repeatedly launch attacks. Native catch/pull/hold/pummel/throw hands controls back
for manual pummels/throws. A preview plays an explicit slot without forging an
opponent status. Distance-agnostic tracking still requires finite positions;
otherwise acquisition/follow bounds apply to copied anchor/root geometry.

## Author and play

Edit the corresponding Training slot; [Sequence files](SEQUENCE_FILES.md) owns
syntax, selection and saving. Explicitly author movement, block waits, jump/
attack inputs and checks. Choosing Attack does not add wait-for-block; choosing
Roll does not add a braking/grab routine; Drop has no hidden drift/attack tail.

Timeline progress comes from rate-normalized native motion, not mapper polls.
Stationary WAIT, like stationary guard/ledge poses, uses the tracked opponent's
native progress clock so delayed getup responses do not stall while you stand
still. Duplicate observations and hitstop do not advance that clock.
Hitstop pauses duration. Short observation gaps inside an emitted hold/wait, or
across its end, resume playback without skipping the next input or bursting taps.
Invalid clocks, missed tap edges and unaccountable gaps still cancel. Opponent
landing/regrab does not end an already selected Drop response, and unrelated
targets cannot consume the locked visit. Committed spatial targets are not
rejected solely for leaving the acquisition/follow box. Shared input
delay shifts acquisition delay only, not every hold or learned online latency.
Damage/capture, runtime disable/scope/clock loss, timeout, ground-only takeoff or lost
target-dependent facts cancel. Literal-only tails can continue without a fresh
opponent; spatial/opponent-relative steps cannot. Existing action status retains
timeline cancellation reasons (for example `native_clock_gap`) rather than
reporting every aborted tape as complete. Ordinary manual input is masked during owned
tapes; explicit until-manual actions instead hand back on fresh intent.

## Position preparation

Optional ground preparation selects a copied floor edge/inward standing offset
and proposes damped movement. It yields in air or on failed support/readiness;
landing needs a fresh selection. Collision support is not native cliff
grabbability. Saved response movement is separate from this preparation.

<a id="held-l-defensive-shield"></a>

## Ledge defensive shield

This historical anchor does not require every binding to use L.
`autopilot_shield` falls back to true and requests ordinary neutral Shield from
eligible threat evidence, with a bounded hold bridging warning gaps. It is not
parry, incoming-grab defense or guaranteed punishment. Held spacing preserves
this admitted defensive path; see [Auto spacing](AUTO_SPACING.md).
Body/forecast/hold tuning belongs to [Fighter settings](FIGHTER_SETTINGS.md).

Source: `policies/ledge/ledge_trap.rs` and its `file_timeline.rs` child;
`Runtime` owns policy/output lifecycle. Public module remains
`policies::ledge_trap`. Shield logic is `policies/defense/autopilot_guard.rs`.
Native input acceptance, protection expiry and hit coverage remain unverified
on device; see [Mode rules](MODE_RULES.md#verification) and
[retired two-frame behavior](LEGACY_FEATURES.md#two-frame-and-regrab-punish).

Fresh ledge catches/hangs do not reuse the previous getup option to start a new
response. Previous-status catch-up remains available after the opponent leaves
the hang; committed responses and explicit previews keep their own lifecycle.
