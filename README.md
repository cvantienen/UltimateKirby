# Kirby Assist

Kirby Assist is an input-only Skyline plugin for Super Smash Bros. Ultimate. It uses match observations to submit controller inputs for the selected local player. Smash retains control of moves, physics, hitboxes, and fighter state.

| Start here | Use it to |
| --- | --- |
| [Install](docs/INTEGRATION.md) | Set up the plugin and preserve your SD configuration |
| [Controls and editor](docs/CONTROLS.md) | Open the menu, assign buttons, edit recipes, and save rules |
| [Settings](docs/SETTINGS_REFERENCE.md) · [Recipe syntax](docs/SEQUENCE_SYNTAX_CHEATSHEET.md) | Edit TOML or look up an action |
| [Assist features](docs/ASSISTS.md) · [Fighters](docs/FIGHTERS.md) | Check activation and fighter-specific support |
| [Workbench](docs/WORKBENCH.md) · [Build](docs/BUILD.md) · [Development](docs/DEVELOPMENT.md) | Work locally, inspect recordings, or change the code |

Press **Minus** to open or close the menu, including while saving. Hold **L** to navigate: D-pad Up/Down selects, Left/Right adjusts, and ZL/ZR changes pages. Release held directions before switching between navigation and gameplay; navigation held during a save must also be released before it resumes. Pages remember their selection. **R3** opens a compact command list; editor commands are grouped into **Sequence**, **Step**, and **More**. **Sequence → Steps** shows a compact step list, and **Sequence settings** jumps to global settings. Step deletion requires confirmation; Undo retains up to 16 edits. Use **Open rule list** to edit reactions. Local menus support editing and saving, and live sequence tests require active Training gameplay.

The menu and editor respect the same window dimensions. **UI scale** adjusts panel dimensions and spacing; **Text size** independently adjusts the font. Minimum on-screen dimensions preserve readability. Appearance starts with basic controls; **R3 → Advanced appearance** exposes detailed placement and surface settings.

Start with `sd:/ultimate/kirby_assist/configs.toml` and independent `fighters/<profile>.toml` files below the same directory. [Configuration layout](docs/SETTINGS_REFERENCE.md#files-and-precedence)
