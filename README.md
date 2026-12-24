# Kirby Assist

Kirby Assist uses two matching Skyline plugins for Super Smash Bros. Ultimate. `libgame_reader.nro` observes battles and optionally streams telemetry. `libkirby_assist.nro` runs the menu and assist policies, temporarily overlaying standard controller inputs for the selected local player. Smash retains control of moves, physics, hitboxes and fighter state.

| Start here | Use it to |
| --- | --- |
| [Install](docs/src/INTEGRATION.md) | Install the pair and preserve your SD configuration |
| [Controls and editor](docs/src/CONTROLS.md) | Open the menu, assign buttons, edit recipes, and save rules |
| [Settings](docs/src/SETTINGS_REFERENCE.md) · [Recipe syntax](docs/src/SEQUENCE_SYNTAX_CHEATSHEET.md) | Edit TOML or look up an action |
| [Assist features](docs/src/ASSISTS.md) · [Fighters](docs/src/FIGHTERS.md) | Check activation and fighter-specific support |
| [Workbench](docs/src/WORKBENCH.md) · [Build](docs/src/BUILD.md) · [Development](docs/src/DEVELOPMENT.md) | Work locally, inspect recordings, or change the code |
| [Troubleshooting](docs/src/DIAGNOSTICS.md) · [Telemetry](docs/src/TELEMETRY.md) | Check a session or capture observations |

Helpers are shared across fighters unless noted. Idle crouch starts off. Every fighter can configure tilt turning; only Kirby and Lucina default to turning for down tilt. Only Kirby has automatic trip and first-hit forward-air follow-ups. Automatic counters and reflectors are retired; manual down-special recipes still work.

## Quick start

1. Install both NROs from the same Standard release with NRO Hook and the matching ImGui host. Preserve `sd:/ultimate/kirby_assist/fighters/*.toml` and optional `templates.toml`. Shared `configs.toml` is retired; [migrate templates](docs/src/SETTINGS_REFERENCE.md#migration).
2. Check the [controller bindings](docs/src/CONTROLS.md#controller-layouts) for the first local controller. Restart Smash after editing files.
3. In offline Training, press **Minus** to open the menu. Hold **L** and use the D-pad to select or adjust, ZL/ZR to change pages and R3 for Actions. Release navigation buttons before returning to gameplay.

## Local tools

Run `python3 tools/workbench.py` to manage named Switch MCP servers over stdio and open the local MkDocs site via **Docs**. See [docs setup](docs/src/DEVELOPMENT.md#documentation-maintenance) for first use.

Run `python3 tools/release/build.py` (optionally `--no-backup`) to rebuild the SD layout in `deployment/Standard/` without changing `deployment/ultimate/kirby_assist/`. Keep `VALIDATION.json` local. Close Smash and select the intended server in [Workbench](docs/src/WORKBENCH.md) to deploy.

## Observe a session

The reader starts on; TCP starts off. For live viewing on a trusted private LAN, enable TCP on **TCP**, run `python3 tools/workbench.py` and open **Game Logger**. [Workbench](docs/src/WORKBENCH.md#game-logger) also plays local `.kbtm` archives without a console.
