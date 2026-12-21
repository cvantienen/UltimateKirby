# Kirby Assist

Kirby Assist is an input-only Skyline plugin for Super Smash Bros. Ultimate. It uses match observations to submit controller inputs for the selected local player. Smash retains control of moves, physics, hitboxes, and fighter state.

| Start here | Use it to |
| --- | --- |
| [Install](docs/INTEGRATION.md) | Set up the plugin and preserve your SD configuration |
| [Controls and editor](docs/CONTROLS.md) | Open the menu, assign buttons, edit recipes, and save rules |
| [Settings](docs/SETTINGS_REFERENCE.md) · [Recipe syntax](docs/SEQUENCE_SYNTAX_CHEATSHEET.md) | Edit TOML or look up an action |
| [Assist features](docs/ASSISTS.md) · [Fighters](docs/FIGHTERS.md) | Check activation and fighter-specific support |
| [Workbench](docs/WORKBENCH.md) · [Build](docs/BUILD.md) · [Development](docs/DEVELOPMENT.md) | Work locally, inspect recordings, or change the code |
| [Skyline diagnostics](docs/DIAGNOSTICS.md) · [Battle recording](docs/TELEMETRY.md) | Debug a live session or inspect saved observations |

## Quick start

1. Install one NRO with NRO Hook and the matching ImGui host. Keep your existing `sd:/ultimate/kirby_assist/configs.toml` and `fighters/` when updating only the plugin.
2. Check the [controller bindings](docs/CONTROLS.md#controller-layouts) and `player_index`. Restart Smash after editing files.
3. In offline Training, press **Minus** to open the menu. Hold **L** and use the D-pad to select or adjust, ZL/ZR to change pages and R3 for Actions. Release navigation buttons before returning to gameplay.

## Debug a session

With Diagnostic installed, run `cargo skyline listen --ip SWITCH_IP` before launching Smash. Replace `SWITCH_IP` with the console address. Find `[diag] [kirby_assist]` and compare requested and active systems. See [Skyline diagnostics](docs/DIAGNOSTICS.md) for common failures.

## Development

The core crate owns portable policies, configuration and menu state. The Switch adapter validates observations and temporarily overlays standard controller reports. Missing or stale observations block assistance. Check [runtime flow and verification](docs/DEVELOPMENT.md) before changing input behavior.

Run `python3 tools/workbench.py` for the local editor, transfers and playback. [Build and release](docs/BUILD.md) covers packaging, backups and installation. Plugin uploads leave configuration untouched unless you explicitly select a transfer.
