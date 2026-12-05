# Fighter modes and input ownership

The mod has four distinct decisions. Do not use “active” to mean all four:

1. **Supported:** a verified adapter exists for this fighter.
2. **Enabled:** shared settings, fighter settings, a menu toggle, or a physical binding requests the feature.
3. **Admitted:** current scene, native state, physical input and mode rules permit a new action.
4. **Committed/delivered:** an owner reserves its sequence or receipt; the mapper acknowledges actual output. Native action acceptance is a later observation.

## Where the rules live

- [Fighter capabilities](../crates/kirby_assist_core/src/shared/fighter_capabilities.rs) defines verified fighter-specific adapters.
- [Mode rules](../crates/kirby_assist_core/src/shared/mode_rules.rs) defines feature classification, admission, commitment exceptions and selection priority.
- [Action ownership](../crates/kirby_assist_core/src/shared/controller_action_owner.rs) tracks the current reservation and applies those rules.
- [Menu bindings](../crates/kirby_assist_core/src/settings_menu/bindings.rs) converts physical holds/toggles/recipe choices into activation.
- [Observation](../src/live/observation.rs) gathers native readiness and samples enabled policies.
- [Mapping](../src/live/mapper.rs) chooses the final owner and applies one coherent controller transaction.

## Verified fighter-specific adapters

| Feature | Supported fighter | Additional activation/readiness |
| --- | --- | --- |
| Melee counter | Lucina | Held Counter mode, validated threat and native down-special readiness |
| Projectile reflection/absorption | Mr. Game & Watch | Configured reflector, valid projectile geometry and non-full bucket |
| Fair follow-up | Kirby | Enabled setting and fresh first-hit fair/landing confirmation |
| Trip follow-up | Kirby | Enabled setting, corroborated fresh trip and target range/facing |

This is not a list of native move capabilities. A fighter having a counter move does not mean the mod has a verified counter adapter. Shared ledge, recipe, spacing, survival and reaction policies still require their own configuration and native readiness; roster registration does not provide a compiled response tape.

## Definitive mode admission

Mode flags are independent observations, not mutually exclusive enum variants:

- **Counter held:** only Counter and GrabDodge are admitted. This deliberately excludes Safety. GrabDodge can displace a committed Counter.
- **Otherwise:** Counter is not admitted without its held mode.
- **Automatic suspended:** no new automatic reaction, OOS, grab dodge/punish, Kirby follow-up or reflector action. Held Spacing permits GrabDodge, subject to the ledge rule.
- **Ledge priority:** new work is limited to ledge-compatible owners: Safety, Ledge, Defense, Turbo and Posture.
- **Commitment:** an already committed owner normally survives a change in automatic admission; new competitors do not steal it. Safety can interrupt except while Counter is held.
- **L hold takeover:** a new held mode displaces another commitment except Safety, or GrabDodge already serving held Spacing.

An enabled watch with no actionable output is not necessarily a commitment. Literal sequence release and pending native receipts may reserve an owner even when no action button is requested.

## Selection priority

Priority is applied after admission/commitment checks, never instead of them:

| Owner | Priority |
| --- | ---: |
| Safety | 103 |
| Counter | 101 |
| Spacing | 100 |
| GrabDodge | 99 (102 under held Counter/Spacing) |
| OptionRead | 98 |
| RollRead | 97 |
| Ledge | 95 |
| OutOfShield | 92 |
| Trip | 90 |
| Fair | 80 |
| Trump | 70 |
| Reflect | 35 |
| Defense | 30 |
| Turbo | 10 |
| Posture | 5 |

Spacing, Defense, Turbo and Posture do not receive the full exclusive gameplay mask. Other owners do. `None` leaves a stick manual; a neutral vector actively owns neutral input.

Safety internally chooses mash, imminent tech, DI and SDI according to their delivery/deadline rules. It is not permission to modify native physics or force fighter status.

## Lifecycle fences

Every proposal must still pass runtime enablement, selected human controller/fighter identity, session ticket, exact mapper update, observation sequence and request expiry. Settings changes and teardown revoke stale work. Input history is restored after native mapping; proposals, mapped receipts and observed native acceptance must not be conflated.

Host tests validate these represented contracts. They do not certify Switch ABI compatibility, live timing, or online behavior.
