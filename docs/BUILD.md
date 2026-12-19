# Build and release

Install Rust, cargo-skyline, its Switch toolchain, and the matching ImGui static shim. The build links the shim from `lib/libimgui_smash.a`.

| Task | Local command |
| --- | --- |
| Host policy and adapter tests | `cargo test --manifest-path crates/kirby_assist_core/Cargo.toml` |
| Switch-target compile check | `cargo skyline check` |
| Compile an NRO | `cargo skyline build --release` |
| Build and package Standard | `python3 tools/release/build.py` |
| Build and package Diagnostic | `python3 tools/release/build.py --diagnostic` |

The Standard release NRO is `target/aarch64-skyline-switch/release/libkirby_assist.nro`; Diagnostic uses `target/diagnostic/aarch64-skyline-switch/release/libkirby_assist.nro`. The packager publishes the selected mode under `Latestbuild-<version>/Standard/` or `Diagnostic/` beside the project, with a flat NRO, installation instructions, release summary, validation metadata, and semantically validated local configuration. It does not create a release ZIP or bundle the documentation. By default, it also replaces one external source ZIP; `--no-backup` skips that backup. Source backups omit private configuration and canonical data, so restoring one alone does not provide a self-contained rebuild. Keep the root Cargo version and matching package metadata together. Configuration transfer remains an explicit separate operation.

## Diagnostic build

Guarded hurtbox/grab readers and additional collision diagnostics are compiled only with the `diagnostic` feature; Standard retains baseline battle recording without those optional native reads.

Standard enables all five system gates and follows the normal feature settings. Diagnostic defaults the gates below to `false`. Enable one at a time and fully restart Smash between trials. Test ATTACK tracking last.

```toml
[settings]
diagnostic_assistance_enabled = false
diagnostic_menu_enabled = false
diagnostic_master_switch_enabled = false
diagnostic_recording_enabled = false
diagnostic_attack_tracking_enabled = false
```

Recording also needs `battle_log_enabled = true`. Diagnostic menu display requires the ImGui host. The old `diagnostic_live_execution` and `diagnostic_additional_systems` keys are rejected. Use an artifact built for the selected Standard or Diagnostic mode.

## Install or transfer

Fully close Smash. Keep verified backups and only one installed NRO. For manual installation, see [Install](INTEGRATION.md). For FTP, start with a local dry run or a read-back check. Replace `SWITCH_IP` and `VERSION` with your values.

```sh
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION --dry-run
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION --verify-only
python3 tools/release/upload_switch.py SWITCH_IP -v VERSION
```

Use `--diagnostic` for a matching Diagnostic package. The default upload replaces and verifies the plugin only. Use [a separate configuration sync](WORKBENCH.md#configuration-transfers) when transferring TOML. Test controller input on the device after install. [Development checks](DEVELOPMENT.md#verification)
