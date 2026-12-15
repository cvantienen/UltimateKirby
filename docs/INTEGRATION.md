# Installation and compatibility

## Requirements

- An existing compatible Atmosphere/Skyline setup and Super Smash Bros. Ultimate.
- One current Kirby Assist NRO and the matching ImGui host/shim setup.
- Correct controller mapping for the configured layout; see [controls](CONTROLS.md).

A successful build does not certify every internal game layout or another plugin's hooks.

## Install

1. Fully close Smash.
2. Build/package using [Build](BUILD.md), or use a verified matching artifact.
3. Copy the package's `atmosphere/` and `ultimate/` directories to the SD root.
4. Ensure only one Kirby Assist plugin is installed; do not keep renamed older copies.
5. Preserve your saved sequence catalog and overrides unless replacing them intentionally.
6. Start Smash and verify controller ownership and one feature at a time.

Plugin destination:
`atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro`.
Startup configuration is `ultimate/kirby_assist/configs.toml` plus independent
`ultimate/kirby_assist/fighters/<name>.toml`. Missing fighter files leave empty
menus. The central file owns `[settings]`, `[menu]` appearance preferences and
`[template.id]` recipes. Old `config.toml`, `config.txt`, `menu.json` and
`sequences.txt` are not read or automatically migrated. Menu saves update only
`[menu]`, preserving settings/templates. Preserve configuration during
plugin-only replacement; see [Workbench transfer boundaries](WORKBENCH.md).

The native loader validates catalogs, mapper signature and manager prerequisites
before installing hooks. Failed prerequisites can leave assistance unavailable
rather than partially installed.

## Controller-input boundary

The mapper temporarily overlays controller buttons/sticks, calls normal native
mapping, then restores physical memory. These are simulated software inputs—not
USB/Bluetooth packets or fighter-status commands. Normal game lockouts still apply.

## Training Modpack

The plugin recognizes the installed Training Modpack filename and actual Training
mode separately. Hook installation is deferred to fighter callbacks; recognized
Training shortcuts can receive physical passthrough. See [training controls](TRAINING_MONITOR.md).
This is an implementation strategy, not universal compatibility certification.

## Troubleshooting

| Symptom | Check |
|---|---|
| Nothing activates | Runtime master switch, local human route, layout, valid catalog and compatible executable |
| Old behavior remains | Installed artifact versus current source; duplicate plugin copies |
| Saved changes disappear | Explicit save completion and which catalog was installed |
| A feature stops during another mode | Ownership priority, held-mode exceptions and native readiness |
| Desktop telemetry receives nothing | Current Rust has no native UDP transport; see [status](WORKBENCH.md#networking-limitation) |

## Verification boundary

Host tests validate policy and stubbed native adapters. Builds validate integration.
Only device testing establishes current in-game behavior. No online-safe,
ban-prevention, electrical-equivalence, or perfect-prediction guarantee is made.
