# Kirby Assist

Kirby Assist uses two matching Skyline plugins for Super Smash Bros. Ultimate. `libgame_reader.nro` observes battles and optionally streams telemetry. `libkirby_assist.nro` runs the menu and assist policies, temporarily overlaying standard controller inputs for the selected local player. Smash retains control of moves, physics, hitboxes and fighter state.

| Start here | Use it to |
| --- | --- |
| [Install](docs/INTEGRATION.md) | Install the pair and preserve your SD configuration |
| [Controls and editor](docs/CONTROLS.md) | Open the menu, assign buttons, edit recipes, and save rules |
| [Settings](docs/SETTINGS_REFERENCE.md) · [Recipe syntax](docs/SEQUENCE_SYNTAX_CHEATSHEET.md) | Edit TOML or look up an action |
| [Assist features](docs/ASSISTS.md) · [Fighters](docs/FIGHTERS.md) | Check activation and fighter-specific support |
| [Workbench](docs/WORKBENCH.md) · [Build](docs/BUILD.md) · [Development](docs/DEVELOPMENT.md) | Work locally, inspect recordings, or change the code |
| [Troubleshooting](docs/DIAGNOSTICS.md) · [Telemetry](docs/TELEMETRY.md) | Check a session or capture observations |

## Quick start

1. Install both NROs from the same Standard release with NRO Hook and the matching ImGui host. Preserve `sd:/ultimate/kirby_assist/fighters/*.toml` and optional `templates.toml`. Shared `configs.toml` is retired; [migrate templates](docs/SETTINGS_REFERENCE.md#migration).
2. Check the [controller bindings](docs/CONTROLS.md#controller-layouts) for the first local controller. Restart Smash after editing files.
3. In offline Training, press **Minus** to open the menu. Hold **L** and use the D-pad to select or adjust, ZL/ZR to change pages and R3 for Actions. Release navigation buttons before returning to gameplay.

## Observe a session

The reader starts on; TCP starts off. For live viewing on a trusted private LAN, enable TCP on **Telemetry**, run `python3 tools/workbench.py` and open **Game Logger**. [Workbench](docs/WORKBENCH.md#game-logger) also plays local `.kbtm` archives without a console.
