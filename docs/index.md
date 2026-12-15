# Kirby Assist

Kirby Assist observes Smash and simulates controller input. Native physics, moves,
hitboxes, and fighter status remain controlled by the game.

## Use the mod

| Goal | Guide |
|---|---|
| Install and check compatibility | [Installation](INTEGRATION.md) |
| Learn controller behavior | [Controls](CONTROLS.md), [menu](LEDGE_MENU.md) |
| Configure modes and fighter values | [Settings](SETTINGS_REFERENCE.md), [fighter settings](FIGHTER_SETTINGS.md) |
| Edit input sequences | [Sequence files](SEQUENCE_FILES.md), [syntax](SEQUENCE_SYNTAX_CHEATSHEET.md), [editor actions](EDITOR_ACTION_CHEATSHEET.md) |
| Find fighter-specific information | [Fighters](FIGHTERS.md) |
| Build/package or use local tools | [Build](BUILD.md), [Workbench](WORKBENCH.md) |
| Inspect recorded fight observations and coverage | [Workbench battle logs](WORKBENCH.md) |

## Understand a feature

- [Spacing and attacks](AUTO_SPACING.md), [counter](AUTO_COUNTER.md), [reflection](PROJECTILE_REFLECT.md)
- [Out of shield](OUT_OF_SHIELD.md), [grab dodge](GRAB_DODGE.md), [reactions](REACTION_RULES.md)
- [Ledge assistance](LEDGE_TRAP.md), [ledge trump](LEDGE_TRUMP.md)
- [Auto tech](AUTO_TECH.md), [mash](ANALOG_MASH.md), [DI/SDI](DI_SDI.md)

A listed guide may describe limitations or historical behavior; it is not proof
that an old feature or transport is currently active.

## Develop and maintain

Read [architecture](ARCHITECTURE.md), [source map](ARCHITECTURE.md#source-map),
[observation provenance](OBSERVATIONS_AND_TIMING.md), and
[development](DEVELOPMENT.md). [Safety](RUNTIME_SAFETY.md) explains the runtime fences.

Host tests and release builds are local evidence, not Switch compatibility or
online-safety guarantees. See [documentation maintenance](MAINTAINING.md) for validation.
