# Projectile defense: Oil Panic

The live reflector supports **Mr. Game & Watch only**. It requests ordinary
Down+Special for an eligible incoming projectile while Oil Panic is not full.
It neither grants a universal reflector nor intentionally discharges a full
bucket. See [Controls](CONTROLS.md) for admission.

## Configuration and evidence

An explicit enabled `reflect_default` override is required; fallback is false.
Use the canonical `mr_game_and_watch` fighter namespace. Startup, margin, body
and `reflect_max_hold` estimates are documented in
[Fighter settings](FIGHTER_SETTINGS.md); they do not change native Oil Panic.

The live adapter uses bounded hostile ATTACK-source snapshots. Only classified
indirect reflectable/absorbable geometry qualifies. The current native capability
reader returns unknown because those flag offsets are not verified; consequently
automatic Oil Panic threat acquisition remains unavailable, even with ATTACK
tracking enabled. Shield and counter geometry scans are separate and still work.
Invalid/incomplete evidence abstains; no projectile is assumed absorbable. The fighter must be eligible, not shielding/captured, at normal scale;
bucket gauge must be finite in **[0, 3)**. Full or invalid gauge disables requests.
Forecasting is bounded to 40 frames. Ground turning may precede Special but
cannot force facing or erase momentum.

## Receipt and cancellation

After mapped Down+B delivery, an input-free bounded receipt waits for native
bucket startup. Confirmation hands controls back immediately; `max_hold` does
not mean B is held for that duration or bucket release is managed automatically.
Unsent/turning attempts and unconfirmed receipts have separate short budgets.
Source generation prevents repeated responses to the same projectile while
allowing a genuinely new generation using the same object ID.

Lost mode/config/session, invalid geometry/gauge/status, capture or expiry cancel
admission. Stop produces no new special. Mapping proves delivery, not absorption,
reflection or optimal timing.

Source: `fighters/game_and_watch.rs` owns `Reflector` and `Runtime`;
`src/game_reader/live/defense/reflect.rs` supplies copied native facts. See
[Mode rules](MODE_RULES.md) for ownership and verification limits.
