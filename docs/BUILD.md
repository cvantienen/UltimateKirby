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

The existing builder assembles/validates sequences, compiles Standard, checks the
NRO header, and packages installation files and documentation. It also creates
source/archive backups; packaging is broader than compilation.
Outputs include `releases/Standard/`, the versioned Standard ZIP, and a sibling
`Latestbuild-<version>/` directory. Python 3.9+ is supported; older Python uses
`tomli` from `requirements-docs.txt`.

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
Default upload stages `sequences.upload.txt`, not active `sequences.txt`.
`--preserve-sequences` skips sequences; active replacement requires
`--replace-sequences --smash-closed`.

The uploader backs up selected existing files and verifies transferred bytes.
A partial failure is not an atomic rollback. Retain backups and keep Smash closed
until installation is complete. Do not install duplicate copies of this plugin.
