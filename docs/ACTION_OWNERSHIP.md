# Explicit action ownership

The selector lives in core `shared/controller/action_owner.rs`, publicly
`shared::controller::action_owner`. It selects admissible proposals before the
shared controller overlay; it neither delivers input nor cancels every policy.

## Priority and commitment

| Owner | Priority | Exclusive committed packet |
| --- | ---: | --- |
| Safety | 103 | Yes |
| Counter | 101 | Yes |
| Spacing | 100 | No |
| GrabDodge | 99 | Yes |
| OptionRead | 98 | Yes |
| RollRead | 97 | Yes |
| Ledge | 95 | Yes |
| OutOfShield | 92 | Yes |
| Trip | 90 | Yes |
| Fair | 80 | Yes |
| Trump | 70 | Yes |
| Reflect | 35 | Yes |
| Defense | 30 | No |
| Turbo | 10 | No |
| Posture | 5 | No |

A present committed intent normally retains its lock against higher-priority
new work; safety and explicit interruption contracts are exceptions. Committed
exclusive release frames still own gameplay buttons and a neutral/default stick.
Passive outputs retain partial ownership. The caller must clear displaced plans
and stale outputs, not queue them for later replay.

## Important exceptions

- Ledge reservation protects setup and its tape; ordinary reactions cannot
  steal it. A neutral completed ledge tape releases its reservation before the
  same observation's reaction pass; a final owned input remains protected.
  Safety/passive admission remains explicitly classified.
- An already admitted Auto-react tape survives held spacing until completion or
  a real interruption/preemption; spacing resumes afterward. Holding spacing alone
  does not admit a new reaction behind another committed owner.
- Native-ready GrabDodge may preempt held Counter/Spacing, not arbitrary
  committed ledge/OOS/roll work. Counter-only hold restricts admission to
  Counter/GrabDodge rather than the ordinary Safety-first view.
- Capture mash wins the safety packet. Tech preparation/release, urgent tech,
  final DI and SDI follow `safety_output_with_deadline`; do not merge every
  safety stick. Only selected tech receives matching acknowledgment/accounting.
- Native catch/hold/pummel/throw releases automatic work. Delivered Grab awaiting
  bounded acceptance cannot be casually replaced by Special or a throw script.
- New automatic grabs are shield-only. A legal front grab wins; close shield
  Up-B backup has its own range/admission. Already-delivered R and committed
  non-approach work retain protection.
- Automatic Up-B shares native-startup receipts, bounded failed-delivery handling
  and manual escape gates. Optional confirmed drift can hand back on fresh
  manual input; initial B pulses and literal tapes retain their own contract.

Cancellation preserves physical edge history so a held trigger cannot silently
restart a cancelled recipe. Missing scope, stale publication, route loss and
reset invalidate work. A still-current, unattempted event may qualify after temporary handoff; ended
or consumed events are not deferred attacks. Grab-receipt rejection discards the
rejected sequence itself rather than leaving delayed non-grab actions queued.
An unavailable old observation cannot cancel a newer accepted publication.

## Delivery and extension

Policies propose `ControllerOutput`: `requested` holds buttons, `owned` defines
replacement/release authority and optional `stick` is an override. `None` is not
neutral. `src/live/mapper.rs` resolves intents, applies the temporary overlay,
restores physical fields and records only current matching receipts. The separate
battle recorder may retain final mapped output even when policy admission or
receipt publication fails; that observation does not grant ownership or prove
native acceptance. Its controller coverage is bounded, not a complete input
history; see the [recording contract](WORKBENCH.md#battle-recordings).

Feature Runtime wrappers group state/output/receipts, not independent locks or
universal isolation. A new owner needs admission, conflicts, cancellation,
handback and receipt wiring—not merely a priority number. See
[Development](DEVELOPMENT.md), [safety](RUNTIME_SAFETY.md) and
[configured reactions](REACTION_RULES.md). Host checks do not prove device input
acceptance; source contracts alone do not establish device behavior.
