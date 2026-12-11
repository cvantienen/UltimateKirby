# Build and release

## Compile locally

With Rust, cargo-skyline, its Switch toolchain, and the matching ImGui static shim:

```sh
cargo skyline build --release
```

Output: `target/aarch64-skyline-switch/release/libkirby_assist.nro`.
The shim defaults to `lib/libimgui_smash.a`; `IMGUI_SMASH_LIB_DIR` can select it.
Use the version in root `Cargo.toml`; do not assume an older artifact matches current source.

## Test on the host

```sh
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml
```

Use selected targets while editing. Full-suite and release-build success do not
verify native ABI correctness, controller routing, or actual in-game timing.

## Package

```sh
python3 tools/release/build.py
```

The builder compiles Standard, checks the NRO header, and packages the plugin
and maintained documentation. It does not assemble or validate device
configuration. Source archives omit deployment configuration and private/generated
state; packaging is broader than compilation.
Outputs include `releases/Standard/`, the versioned Standard ZIP, and a sibling
`Latestbuild-<version>/` directory. Desktop TOML configuration tools require Python 3.11+ with stdlib `tomllib`.

**Packaging metadata and bundled install text may contain historical networking
claims. They do not prove current native telemetry support.** No native UDP
transport is implemented in the current Rust source; see [networking status](UNIFIED_NETWORKING.md).

## Install separately

Close Smash fully, start the device FTP server, and explicitly authorize transfer:

```sh
python3 tools/release/upload_switch.py <SWITCH_IP> -v <VERSION> --dry-run
python3 tools/release/upload_switch.py <SWITCH_IP> -v <VERSION> --verify-only
python3 tools/release/upload_switch.py <SWITCH_IP> -v <VERSION>
```

Dry-run checks local inputs without connecting. Verify-only reads remote files.
Default upload sends and verifies **only the plugin**, with no configuration
reads, staging or backup delay. To sync configuration explicitly **after** the
plugin is verified:

```sh
python3 tools/release/upload_switch.py <SWITCH_IP> -v <VERSION> --config-direction repo-to-switch --confirm-config --smash-closed
python3 tools/release/upload_switch.py <SWITCH_IP> -v <VERSION> --config-direction switch-to-repo --fighter kirby --confirm-config
```

Configuration is `config.toml` beside independent `fighters/<name>.toml`, never a
combined file. Omit `--fighter` for the config folder; `menu.json` remains separate
and untouched unless `--include-menu` is supplied. Configuration previews, source
and destination rechecks, and verified backups occur after plugin verification
and before config overwrites. No timestamp comparison chooses authority.
`config.txt`, `sequences.txt` and `sequences.upload.txt` are never transferred.
See [Workbench](WORKBENCH.md) for local legacy import and standalone sync.

A partial config failure is not atomic and does not roll back an already verified
plugin. Retain backups and keep Smash closed during device configuration writes.
Do not install duplicate copies of this plugin.
