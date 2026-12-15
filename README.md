# Kirby Assist

Input-only Rust Skyline plugin for Super Smash Bros. Ultimate. It reads game facts,
evaluates configured assistance, and simulates controller inputs for the selected
local human fighter. It does not change native moves, hitboxes, physics, or status.

## Start here

- [Install and verify](docs/INTEGRATION.md)
- [Controls](docs/CONTROLS.md) and [settings](docs/SETTINGS_REFERENCE.md)
- [Sequence syntax](docs/SEQUENCE_SYNTAX_CHEATSHEET.md)
- [Features and reference guides](docs/index.md)
- [Architecture and source map](docs/ARCHITECTURE.md)

## Configuration

Use one `sd:/ultimate/kirby_assist/configs.toml` for `[settings]`, `[menu]`
appearance preferences and `[template.id]` starters. Fighter settings and recipes
remain in independent `fighters/<name>.toml` files. Menu saves update only
`[menu]`, preserving settings/templates; central file transfers replace the whole
file. Old `config.toml`, `config.txt` and `menu.json` are not read or migrated.
See the [configuration guide](docs/SEQUENCE_FILES.md).

## Local validation

```sh
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml
cargo skyline build --release
.venv-docs/bin/python -m mkdocs build --strict
```

The core suite tests portable logic and host adapters. The release build checks
native integration and produces an NRO; neither proves on-device behavior.
See [build and release](docs/BUILD.md) before packaging or installing.

## Boundaries

- Game reads, derived predictions, configuration, and runtime history are distinct.
- Ownership selects one proposal; mapped delivery and native move confirmation differ.
- Saved overrides are not replaced merely because Rust defaults change.
- Native [v8 Battle Logs](docs/WORKBENCH.md#battle-recordings) retain bounded
  observations and loss/coverage metadata, not a full game replay or UDP stream.
- [Workbench](docs/WORKBENCH.md) imports or explicitly retrieves recordings;
  desktop transport tools do not establish native plugin streaming support.
- Builds, uploads, commits, and pushes are separate explicit operations.
