# Build and release

Install Rust, cargo-skyline, its Switch toolchain, and the matching ImGui static shim. The build links the shim from `lib/libimgui_smash.a`.

| Task | Local command |
| --- | --- |
| Host policy and adapter tests | `cargo test --manifest-path crates/kirby_assist_core/Cargo.toml` |
| Switch-target compile check | `cargo skyline check` |
| Compile an NRO | `cargo skyline build --release` |
| Build and package Standard | `python3 tools/release/build.py` |
| Build and package Diagnostic | `python3 tools/release/build.py --diagnostic` |

The packager writes the NRO, configuration, instructions, summary and validation metadata to `Latestbuild-<version>/Standard/` or `Diagnostic/` beside the project. Both modes replace the same source backup ZIP. Use `--no-backup` to skip it. Keep canonical data and private configuration separately.

## Diagnostic build

Diagnostic adds [Skyline Listen](DIAGNOSTICS.md) output to the Standard runtime. Both use the same native reader, menu, master switch and ATTACK tracking. Both read `enabled` and `battle_log_enabled` from `[settings]` in `sd:/ultimate/kirby_assist/configs.toml`.

Old Diagnostic feature switches and recording intervals are ignored. If an installed configuration relied on those switches, review the shared settings before launch. Rebuild old Diagnostic packages before using the uploader.

## Install or transfer

Fully close Smash. Keep verified backups and only one installed NRO. For manual installation, see [Install](INTEGRATION.md). For FTP, start with a local dry run or a read-back check. Replace `SWITCH_IP` and `VERSION` with your values.

```sh
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION --dry-run
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION --verify-only
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION
```

Use `--diagnostic` for a matching Diagnostic package. The default upload replaces and verifies the plugin only. Use [a separate configuration sync](WORKBENCH.md#configuration-transfers) when transferring TOML. Test controller input on the device after install. [Development checks](DEVELOPMENT.md#verification)
