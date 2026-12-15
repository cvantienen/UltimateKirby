# Extending Kirby Assist

Keep native reads in `src/`, portable decisions in `crates/kirby_assist_core/`
and all assistance at the controller-input boundary. Never write native fighter
status, physics, hitboxes, move definitions or animation rates.

<a id="beginner-guide-follow-the-code-before-changing-it"></a>
## Follow one behavior

1. Name the fighter/controller, mode, installed configuration and reproducible
   trigger. Separate absent detection, policy rejection, lost ownership, stale
   output, missing mapper delivery and missing native acceptance.
2. Locate the owner using [Code map](ARCHITECTURE.md#source-map). Read one path through
   configuration → observation → policy → retained state/reset → mapper/receipt.
3. Fix the smallest owning layer. Reuse existing clocks, parser, ownership and
   native-read cache; do not create parallel implementations.
4. Preserve missing/invalid-fact refusal, fresh human input, controller routing,
   session/settings fences and cancellation. Retain copied values/IDs only.
5. Add focused regressions for the changed behavior and a nearby refusal or
   interruption case. Run only the smallest relevant authorized check.

The core guide `crates/kirby_assist_core/docs/DEVELOPER_GUIDE.md`
explains Rust/API essentials. The live plugin
uses separate callbacks, not the generic example's synchronous frame loop.

## Add a capability

Define required facts and their units, admission, commitment, completion,
interruption and handback first. Gate expensive queries behind cheap eligibility;
use `src/game_reader/live/game_reads/frame.rs` for callback-local reuse. Keep permissions/contact
checks live and turn facts into copied contexts before retention.

Wire every stage: policy state/output, configuration/menu if needed, observation,
reset/cancel, owner intent, mapper delivery and matching receipt. A new scenario,
module, tuning key or menu row alone is not an installed feature. Runtime wrappers
can group state/output/receipt, but share existing orchestration and locks.

Use `fighters/` for genuinely character-specific rules, including extracted
Ganondorf helpers; prefer data or authored recipes when no unique machine is
needed. Append stable tuning fields rather than reordering serialized indices.
See [ownership](ACTION_OWNERSHIP.md), [timing](OBSERVATIONS_AND_TIMING.md) and
[safety](RUNTIME_SAFETY.md).

## Configuration changes

Recipes have explicit holds, releases, waits and predicates; native startup is
not automatically inserted. `[settings]`, fighter overrides and Rust
setting defaults can differ. Startup reads `configs.toml` and independent
`fighters/<name>.toml`; legacy combined catalogs are not runtime fallbacks.
External edits require a restart; explicit Training saves update disk and then
live results through the serialized save path. Keep root menu cache, input
routing and completion handling in their respective child modules; completion
must match fighter/recipe identity and preserve newer unsaved edits.
Follow [fighter configuration](FIGHTER_CONFIGS.md) and
[sequence syntax](SEQUENCE_FILES.md).

## Focused checks (reference only)

```sh
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml --offline --test shared_observations
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml --offline --test action_ownership
```

Choose the target/filter matching the actual change. Nested `tests/unit/` files
remain library tests with private access; native exact-source harnesses supply
stubs. Preserve harness-local `owned_menu_tests!` suite ownership so included
menu suites are not duplicated. Inspect a source-contract checker's current
markers before trusting it after file moves.

Do not run broad checks, fetch dependencies, build/deploy/upload to the Switch,
change versions or generate assets unless authorized. Documentation workflows
are in [Maintaining](MAINTAINING.md); host checks do not establish device behavior.
Existing host/build evidence does not establish device ABI, input acceptance,
online behavior, frame time, temperature or perfect refactor parity.

## Coding-assistant handoff

Give the exact source owner, reproducible setup, expected versus actual input,
active configuration, missing observations and smallest relevant check. A coding
assistant is not the in-game policy engine. Provider-specific histories and quotas
are not project architecture. Preserve unrelated changes and do not infer permission
for builds, uploads, remote operations or code removal from a documentation task.
