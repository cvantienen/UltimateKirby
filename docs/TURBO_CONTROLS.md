# Turbo t-bag and configurable buttons

Supplied-file values below are existing documentation snapshots, not reverified
deployment assets; inspect your active SD file. Rust/parser behavior is source-checked.

**Turbo t-bag** is a retained held built-in role, not a fresh picker/default or global D-pad macro.
It alternates Down/crouch and a small facing-direction creep input. Holding its
assigned button admits it; releasing stops it. Grounded movement readiness and
higher-priority owners can suppress it, so a physical hold is not a guaranteed
crouch on every game frame. In menus, the same button retains menu semantics
rather than secretly running gameplay automation.

## Configure without confusing a role and a tape

Use [Controls](CONTROLS.md) for the current bindings/layout and Buttons editor.
The current picker does not offer Turbo as a fresh default. Retained Turbo
source/bindings are separate from the visible Default/Ledge trump/L mode swap/
Counter picker. R3 defaults to L mode swap; other empty slots use Default after
saved defaults/manual recipes resolve. `normal` labels Default, not Short hop.

A role invokes a helper; a tape requests literal inputs. Retained
`builtin = turbo_teabag` can be loaded on a supported fighter button row, but
is not offered by the current picker. Remove the old slot if moving a binding.

```ini
[universal.settings]
turbo_walk_strength = 0.35
```

This is the currently supplied universal creep value; Rust fallback is 0.45.
It is normalized stick strength, not guaranteed world speed. The parser accepts
0.05–0.6, but the current Turbo helper caps output strength at 0.45. Merge only the key
into your actual settings section; saving/reloading is documented in
[Sequence files](SEQUENCE_FILES.md). Changing it does not change native crouch
animation rate or introduce a physics speed multiplier.

Legacy `r3_turbo`, `l3_turbo`, `dpad_turbo` and `turbo_phase_frames` are rejected
saved names; remove them rather than expecting no-effect compatibility. D-pad slots
are ordinary configurable bindings. Ledge trump is a separate one-shot role;
Spacing uses L mode swap; the old saved spacing/Auto-defense helper names are rejected. Do not infer
role assignment from the button name or old hard-coded D-pad descriptions.

## Timing and handback

Each distinct accepted local update advances phase; repeated polls do not
establish a simulation-frame count. Turbo stays below safety, committed recipes,
defense and posture-sensitive control paths. Release, menu/handoff, invalid
controller scope, unavailable ground movement and global/mode suspension remove
its output. The mapper restores raw controller storage after composing the
winning request. A current native crouch does not prove the next generated input
will be accepted during recovery.

## Beginner extension and testing

A saved crouch tape does not inherit Turbo's admission checks. Preserve release,
duplicate/stop accounting, readiness and higher-owner handback in source changes.
Test interruption and Training/menu handoff separately; rapid cycling is not proof
of native timing. See [input recipes](INPUT_RECIPES.md) and [ledge trump](LEDGE_TRUMP.md).
