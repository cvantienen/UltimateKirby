# Kirby Assist

Kirby Assist is an input-only Skyline plugin for Super Smash Bros. Ultimate. It uses match observations to submit controller inputs for the selected local player. Smash retains control of moves, physics, hitboxes, and fighter state.

| Start here | Use it to |
| --- | --- |
| [Install](docs/INTEGRATION.md) | Set up the plugin and preserve your SD configuration |
| [Controls and editor](docs/CONTROLS.md) | Open the menu, assign buttons, edit recipes, and save rules |
| [Settings](docs/SETTINGS_REFERENCE.md) · [Recipe syntax](docs/SEQUENCE_SYNTAX_CHEATSHEET.md) | Edit TOML or look up an action |
| [Assist features](docs/ASSISTS.md) · [Fighters](docs/FIGHTERS.md) | Check activation and fighter-specific support |
| [Workbench](docs/WORKBENCH.md) · [Build](docs/BUILD.md) · [Development](docs/DEVELOPMENT.md) | Work locally, inspect recordings, or change the code |

The compact bookmarks and **Actions** dropdown share the top bar. Fighter settings uses one page: select a category to expand or collapse its settings, then adjust the displayed values with the D-pad. The sequence editor keeps the step list beside the focused fields when space permits; create, rename, save and other context-specific commands live in **Actions**.

Press **Minus** to open or close the menu, including while saving. Hold **L** to navigate: D-pad Up/Down selects, Left/Right adjusts, and ZL/ZR changes pages. Release navigation directions and ZL/ZR before switching back to gameplay; buttons used for navigation remain reserved until released, including during a save. Pages remember their selection. **R3** opens the context-specific **Actions** list, or expands/collapses the selected fighter category. **Browse steps** switches editor focus to the step list, and **Sequence settings** opens global sequence fields. Step deletion requires confirmation; Undo retains up to 16 edits. Use **Open rule list** to edit reactions. Local menus support editing and saving, and live sequence tests require active Training gameplay.

The menu and editor respect the same window dimensions. **UI scale** adjusts panel dimensions and spacing; **Text size** independently adjusts the font. Minimum on-screen dimensions preserve readability. Appearance offers Dracula, Monokai, Nord, Solarized Dark and High contrast schemes with coordinated surfaces, text and status colors. Layout presets and the Hide battle HUD option have been removed; the default battle badge remains. Obsolete scalar appearance fields are rejected rather than migrated. Remove those fields from an older configuration before saving.

## Runtime boundaries

The core crate owns portable policies, fighter capabilities, configuration and
menu state. The Switch adapter reads native observations, publishes copied
requests and temporarily overlays standard controller reports. Training handoff
passes physical buttons directly; it does not substitute reduced settings or
rewrite gameplay inputs through compatibility wrappers.

## Battle assistance ownership

Shared assistance policies remain independent of fighter-only modes. Kirby's
Fair1 and confirmed tilt-trip follow-ups are dispatched by the Kirby adapter;
other fighters do not evaluate or retain those follow-ups. Fighter-only menu
controls and tuning use the same capability predicates as their policies.

Incomplete or mismatched roster entries and unknown fighter situations do not
authorize combat assistance. Spacing rejects unavailable target observations,
and out-of-shield hit admission resets when the controlled actor changes.

## Recording and configuration recovery

Battle-log completeness describes observations within the fixed capture scope,
not full simulation coverage or verified deterministic replay. Intentionally
uninstrumented scope remains marked in the recording; dropped or unavailable
geometry and other capture losses still prevent a complete-coverage report.

Malformed reaction recipes are disabled as entire recipes at startup, rather than
falling back to manual activation. Their TOML remains unchanged for repair.
Valid appearance saves can repair malformed appearance fields while preserving
extensions; unrelated invalid settings or templates must still be corrected
before saving. Interrupted appearance saves restore the original configuration,
including repairable appearance fields, without weakening settings or template
validation. Training shortcuts take priority over menu handling even when the
local fighter observation is temporarily unavailable.

## Host configuration validation

The core crate contains portable Rust code, runtime assets and tests; project
documentation lives in the root `docs/` directory. Its active configuration
validator is a host binary, not an example:

```sh
cargo run --offline --manifest-path crates/kirby_assist_core/Cargo.toml --bin validate_sequences -- --toml --owner config < configs.toml
```

The workbench uses this same validator before saving or uploading configurations.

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
