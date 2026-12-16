# Kirby Assist

Kirby Assist is an input-only Skyline plugin for Super Smash Bros. Ultimate. It uses match observations to submit controller inputs for the selected local player. Smash retains control of moves, physics, hitboxes, and fighter state.

| Start here | Use it to |
| --- | --- |
| [Install](docs/INTEGRATION.md) | Set up the plugin and preserve your SD configuration |
| [Controls and editor](docs/CONTROLS.md) | Open the menu, assign buttons, edit recipes, and save rules |
| [Settings](docs/SETTINGS_REFERENCE.md) · [Recipe syntax](docs/SEQUENCE_SYNTAX_CHEATSHEET.md) | Edit TOML or look up an action |
| [Assist features](docs/ASSISTS.md) · [Fighters](docs/FIGHTERS.md) | Check activation and fighter-specific support |
| [Workbench](docs/WORKBENCH.md) · [Build](docs/BUILD.md) · [Development](docs/DEVELOPMENT.md) | Work locally, inspect recordings, or change the code |

Press **Minus** to open the menu. Hold **L** to navigate, then press **R3** for Actions. Use **Open rule list** to edit reactions. Local menus support editing and saving, and live sequence tests require active Training gameplay.

Start with `sd:/ultimate/kirby_assist/configs.toml` and independent `fighters/<profile>.toml` files below the same directory. [Configuration layout](docs/SETTINGS_REFERENCE.md#files-and-precedence)
