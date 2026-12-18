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

## Recording and configuration recovery

Battle-log completeness describes observations within the fixed capture scope,
not full simulation coverage or verified deterministic replay. Intentionally
uninstrumented scope remains marked in the recording; dropped or unavailable
geometry and other capture losses still prevent a complete-coverage report.

Malformed reaction recipes are disabled as entire recipes at startup, rather than
falling back to manual activation. Their TOML remains unchanged for repair.
Valid appearance saves can repair malformed appearance fields while preserving
extensions; unrelated invalid settings or templates must still be corrected
before saving.

## Build and upload outputs

`python3 tools/release/build.py` builds Standard and writes only to the sibling
`Latestbuild-<version>/Standard/` directory: the NRO, validation/installation
metadata, and deployable `ultimate/kirby_assist/configs.toml` plus `fighters/*.toml`.
Diagnostic uses `--diagnostic` and its own folder. No release tree or release ZIP
is generated inside the project. Copy the NRO into the Skyline plugin directory
and `ultimate/` to the SD root; NRO Hook and the matching ImGui host remain separate prerequisites.

By default, each version folder also contains **one shared source ZIP**, replaced
by either build mode. Generated artifacts, dependency caches, local state, data,
private files and deployment copies are excluded; excluded directories are not traversed.
Use `--no-backup` to skip source backup, or `--no-backup --upload` to build and
upload without backups. Existing backups and older version folders are not deleted.
Workbench has the same **Create source / configuration recovery backups** checkbox.

Uploads are plugin-only unless configuration replacement is explicitly selected.
Configuration uploads retain host-side recovery copies by default; `--no-backup`
on either uploader or the sync CLI disables those copies without bypassing
confirmation, change rechecks or read-back verification. No `.workbench.bak`
files are written to the Switch. Workbench state defaults to the sibling
`kirby_assist_v2-workbench-state/` directory (named after the checkout), not the
project, and build history records output paths rather than duplicate NRO snapshots.
Existing in-project backups/state are not automatically migrated or removed.

Start with `sd:/ultimate/kirby_assist/configs.toml` and independent `fighters/<profile>.toml` files below the same directory. [Configuration layout](docs/SETTINGS_REFERENCE.md#files-and-precedence)
