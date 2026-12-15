# Automatic counter

The live counter adapter supports **Lucina only**. A fighter having a native
counter or a saved tuning section does not add support. Activate the assigned
Counter hold/toggle through [Controls](CONTROLS.md); fighter configuration,
native readiness and [mode admission](MODE_RULES.md) still apply.

## What it requests

The adapter copies bounded hostile attack geometry and validated timing. Active
melee/projectile contact can qualify; known ordinary attack timing can forecast
contact without current active geometry. Unknown evidence is not a threat, and
frozen attacker animation cannot advance toward startup.

A qualifying threat requests **Down+Special**. The selected controller mapping
must make B mean Special. Startup/body/margin settings are estimates, not edits
to Lucina's move. Select the current Counter binding; removed `counter_default`
is not a startup preference. Startup/body tuning and
save precedence belong to [Fighter settings](FIGHTER_SETTINGS.md).

## Delivery and handback

A mapped receipt remembers delivery without repeatedly pressing B. Observed
native Down-Special releases counter ownership immediately, rather than holding
for a configured hitbox duration. Unaccepted pulses use bounded release/retry
handling; new attacker motion/generation can rearm. Missing geometry alone does
not erase an already remembered attempt.

Hold/toggle loss, invalid scope/clock, capture/damage, unavailable readiness,
stop and bounded expiry prevent fresh input. Stop preserves an unconfirmed
mapped receipt and pending clean release without emitting fresh input; existing
mapper watchdog budgets and native startup confirmation remain authoritative.
Native confirmation is not proof
that retaliation hit. Counter-held admission has special safety/GrabDodge rules;
do not describe it as universally subordinate to Safety.

Source: `fighters/auto_counter.rs` owns policy and `Runtime` state/output;
`src/game_reader/live/defense/counter.rs` observes native facts. Reused geometry from
`policies::defense_response` does not activate universal Auto defense.
See [Auto defense](LEGACY_FEATURES.md#universal-auto-defense) and [verification limits](MODE_RULES.md#verification).
