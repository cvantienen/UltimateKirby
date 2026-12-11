# DI and SDI assistance

DI requests launch-direction stick input; SDI requests flicks during **victim
damage hitstop**. They are independent experimental tools, not knockback,
physics/status edits or guaranteed survival.

## Enable deliberately

Use separate Auto DI/Auto SDI rows in [Controls](CONTROLS.md).
`auto_di_default` / `auto_sdi_default` are optional fighter startup overrides;
explicit false overrides inherited true. Live Rust fallbacks are false. The
standalone DI model's enabled default is not live startup admission. See
[Fighter settings](FIGHTER_SETTINGS.md) for persistence and saved precedence.

## DI

Survival is the fallback mode; Adaptive uses the same survival selector. Legacy
survival-speed tuning does not automatically change to Escape at high launch
speed. Explicit Escape needs known attacker direction and may reduce survival.

With valid copied blast bounds and native movement data, survival scores neutral
and bounded stick candidates using a local trajectory approximation. Missing or
invalid environment data abstains, even after an earlier valid decision. The
forecast omits stage collisions, recovery choices and exact native KO decisions.
Copied bounds refresh at final launch-input handoff; no game pointer is cached.

## SDI and handoff

Only victim damage hitstop qualifies, not attacker hitlag, shield freeze or
ordinary hitstun. SDI requires known attacker direction/environment and damage
**0–60%**. A held game-visible stick is neutral-released before the first flick;
flicks have neutral rearm gaps and at least four native hitstop frames between
them. Duplicate polls reuse output. The final **three** hitstop frames are left
to DI/manual launch input. Geometry can bend candidates inward/upward; this is
scoring, not a terrain sweep or measured displacement.

The selected response owns its stick, including neutral gaps. Disable the row to
keep it manual. Capture mash has first safety priority; actual tech preparation/
press can precede DI, otherwise DI precedes SDI. Lost hitstop/eligibility,
environment, selection or session removes output; no wall-time catch-up is added.

Source: `src/game_reader/live/survival/damage.rs`, `shared/survival/auto_di.rs` and
`shared/survival/combat_assist.rs`. [Trip follow-up](TRIP_AND_SDI.md) is unrelated.
Mapped stick is not proof native DI/SDI sampling or displacement succeeded;
see [Mode rules](MODE_RULES.md#verification).
