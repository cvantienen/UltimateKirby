# Build and release

Install Rust, cargo-skyline, its Switch toolchain, and the matching ImGui static shim. The build links the shim from `lib/libimgui_smash.a`.

| Task | Local command |
| --- | --- |
| Host policy and adapter tests | `cargo test --manifest-path crates/kirby_assist_core/Cargo.toml` |
| Switch-target compile checks | `cargo skyline check` and `(cd crates/game_reader && cargo skyline check)` |
| Build and package both plugins | `python3 tools/release/build.py` |

Standard is the only release. The packager builds `libkirby_assist.nro` from the project root (policy, menu and controller overlays) and `libgame_reader.nro` from `crates/game_reader` (native battle hooks and TCP). Running `cargo skyline build --release` at the root alone builds only the assist plugin.

Find both NROs, configuration, instructions, summary and validation metadata in `Latestbuild-<version>/Standard/` beside the project. Use `--no-backup` to skip the source backup ZIP. Back up private configuration separately.

The pair uses compiled gameplay defaults. Only `fighters/*.toml` and optional `templates.toml` are deployed as configuration. The reader starts on; [TCP telemetry](TELEMETRY.md) is off by default. Use **Telemetry** to change either for the session.

## Install or transfer

Fully close Smash. Back up both plugins and replace them together. Never mix releases. For manual installation, see [Install](INTEGRATION.md). For FTP, start with a local dry run or a read-back check. Replace `SWITCH_IP` and `VERSION` with your values.

```sh
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION --dry-run
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION --verify-only
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION
```

The default upload replaces and verifies both plugins without changing TOML. Use [configuration sync](WORKBENCH.md#configuration-transfers) separately. [Verify input in offline Training](DEVELOPMENT.md#verification) after installation.
