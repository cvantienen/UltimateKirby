# Kirby confirmed-trip follow-up

Kirby's grounded forward/down tilt can arm a facing forward-smash input attempt
only after a **new corroborated trip attributed to that tilt**. It does not
increase trip odds or shorten recovery. SDI is a separate tool documented in
[DI and SDI](DI_SDI.md); enabling either does not enable the other.

`down_tilt_trip_smash` falls back to true. It is independent of ledge hold but
requires enabled mode/global/controller/Kirby/native admission. Set it false to
disable; see [Settings reference](SETTINGS_REFERENCE.md) for saved precedence.
The trip route's timing/range is compiled, not a saved response tape.

## Recognition and attempt

- Your grounded `ATTACK_S3`/`ATTACK_LW3` and target `hit_confirmed` attribution
  must corroborate a non-trip → `SLIP..SLIP_WAIT` transition during the same tilt.
- Target must be grounded, in front within 18 horizontal / 8 vertical units.
  An already-tripped body or unrelated `DOWN_DAMAGE` does not newly arm it.
- Release old tilt input, then alternate neutral release and facing+A requests:
  at most **six flicks** within **18 native updates**. Duplicate polls/stop do not
  add pulses. Ordinary lag may buffer input; it is not canceled by the assist.
- Native smash startup releases ownership instead of charging. Target/facing
  loss, air, wrong action, damage/capture, mode/scope/clock loss or expiry cancel.

Source: `fighters/kirby/trip_followup.rs` (re-exported as
`fighters::kirby::TripFollowup`) and `src/live/fighters/kirby_followups.rs`. Watching, fresh attributed trip,
mapped Attack and connected smash are distinct facts. Safety/Counter admission
is governed by [Mode rules](MODE_RULES.md), including device limits.
