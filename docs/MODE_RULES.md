# Fighter modes and input ownership

Distinguish **supported** (adapter exists), **enabled** (configuration/selection),
**admitted** (current native/controller/scene gates), **delivered** (mapped input)
and **confirmed** (observed native move). None alone proves a hit or successful
defense. All automation simulates controller input, not native physics/status.

## Source ownership

- `shared/controller/fighter_capabilities.rs`: fighter-specific support.
- `shared/controller/mode_rules.rs`: admission, commitment and priority.
- `shared/controller/action_owner.rs`: owner reservations.
- `settings_menu/bindings.rs`: physical holds/toggles/recipe selection.
- Each policy's `Runtime`: policy history, current output, reset/suspension and
  delivery acknowledgment. Session state stores these runtimes rather than
  independently owning duplicate policy/output lifecycles.
- `src/live/observation/`: copy native facts and evaluate policies;
  `src/live/mapper/`: arbitrate, overlay and acknowledge one coherent packet.
- Native adapters are grouped under `src/live/defense`, `survival`, `game_reads`,
  `input` and `session`. Core policy files use `movement`, `defense`, `ledge`,
  `execution`, `reactions` and `generic`; `#[path]` preserves public Rust modules
  such as `policies::auto_spacing` and `policies::out_of_shield`.

Verified adapter support: **Lucina Counter**, **Mr. Game & Watch reflector**, and
**Kirby fair/trip follow-ups**. Native move availability or roster registration
does not supply an adapter or a response tape.

## Admission and commitment

- **Counter held:** only Counter and GrabDodge are admitted, including exclusion
  of Safety. GrabDodge may displace a committed Counter. Without held Counter,
  Counter is not admitted.
- **Automatic suspended:** prevents new automatic work, with held-Spacing
  exceptions for GrabDodge and OutOfShield. These still obey ledge admission.
- **Ledge priority:** admits ledge-compatible Safety, Ledge, Defense, Turbo and
  Posture. Active ledge selection also suppresses ordinary automatic searches.
- **Commitment:** normally survives changing automatic gates; competitors do not
  steal it. Safety can interrupt except while Counter is held.
- **Held spacing defense:** GrabDodge, OOS and Defense can displace spacing when
  admitted. Lifecycle preservation keeps existing defensive state; a new L hold
  does not indiscriminately reset these spacing handoffs.

Base owner priorities, after admission/commitment checks:
Safety 103; Counter 101; Spacing 100; GrabDodge 99; OptionRead 98; RollRead 97;
Ledge 95; OOS 92; Trip 90; Fair 80; Trump 70; Reflect 35; Defense 30;
Turbo 10; Posture 5. GrabDodge becomes **102** under held Counter/Spacing;
OOS and Defense become **101** under held Spacing.

Spacing/Defense/Turbo/Posture do not receive the full exclusive gameplay mask.
`None` leaves an axis manual; a neutral vector owns neutral input. Spacing keeps
mapped manual Jump and suppresses its simultaneous Attack; native capture hands
pummels/throws back. Safety internally arbitrates mash, tech and DI/SDI deadlines.

## Lifecycle fences

Requests must match enabled runtime, selected human controller/fighter, session,
mapper update, observation and expiry. Settings changes/teardown revoke stale
work. Physical controller storage is restored after mapping. A receipt can reserve
an owner without holding buttons; it is not native action confirmation.

## Verification

The parent task reports passing **release build and host suites**. This
documentation update runs no builds/tests and claims no new validation result.
**Switch/device verification has not been done.** Host models cannot certify ABI,
actual input acceptance, native timing, online behavior or guaranteed outcomes.
