# Auto tech

Auto tech predicts/observes an imminent legal floor/wall/ceiling collision from
eligible damage/tumble, then requests mapped **Shield**. It does not force tech
status, remove native lockout or make an untechable impact techable.

## Setup

Enable Auto-tech for the selected human fighter via [Controls](CONTROLS.md).
Rust fallback `auto_tech` is false. `tech_lookahead_frames` falls back to 3
(accepted 1–5), `tech_cooldown_frames` to 40, and `takeover` to false. Saved
universal/fighter configuration may differ; see
[Fighter settings](FIGHTER_SETTINGS.md). Retired `tech_debug` is rejected.
The controller's guard action must actually map to Shield.

## Contact and delivery

Native passive transition flags are eligibility, not a reason alone to press.
Ordinary air-escape availability is rejected to avoid converting the request into
an air dodge. Read-only body/stage probes and bounded motion estimates predict
contact; only descending floor probes admit pass-through platforms. Known late
damage hitstop can use a reserved launch vector, including remaining stop time;
unknown/early stop does not invent a collision clock. The live delivery allowance
is fixed at one frame, not measured online latency.

Grounded Ganondorf Flame Choke requires the actual capture link and valid linked
motion/grounded-origin evidence. Unknown/aerial-origin release abstains; this does
not make aerial Flame Choke techable.

Cooldown commits only after mapper confirmation of a **fresh Guard edge**, not
proposal creation. Takeover can release Shield/Grab aliases to prepare that edge;
additive mode cannot force a held Shield release. Ownership is limited to the
Shield/Grab family, not blanket Jump/Attack/DI suppression. Native tech clears
artificial cooldown; duplicate polls and hitstop do not spend native progress.

Lost contact/readiness/scope/menu/freshness cancels pending requests. Capture mash
has first safety priority; only actual tech preparation/press ownership competes
with DI/SDI, not a distant forecast.

Source: `src/game_reader/live/survival/tech.rs` reads eligibility/contact;
`shared/survival/tech_input.rs::TechInput` schedules delivery. Generic
`policies/generic/tools.rs::AutoTech` is not the native scheduler. A forecast,
requested Shield, mapped edge and observed native tech are four different facts.
See [Mode rules](MODE_RULES.md#verification) for device limits.
