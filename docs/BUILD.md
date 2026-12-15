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
transport is implemented in the current Rust source; see [networking status](WORKBENCH.md#networking-limitation).

## Diagnostic: same-binary passive/live test

Only **Standard** and **Diagnostic** are current build choices. Both now use the
same retained runtime gate and deferred startup function: initialize configuration,
resolve native bindings, wait for `common`, install the command hook, then enable
selected systems. Mapper/ATTACK hooks remain deferred until a validated fighter
callback. Standard forces all five system gates ON; Diagnostic reads its switches.
Normal feature preferences and recording enablement remain effective in both.
Earlier numbered stages and the separate Standard startup callback are retired.
Shared source behavior does not guarantee identical binary layout or device stability.
Existing generated packages remain on disk, but must not be mistaken for current builds.

```sh
python3 tools/release/build.py --diagnostic
python3 tools/release/upload_switch.py <SWITCH_IP> -v <VERSION> --diagnostic --dry-run
```

Rebuild and upload Diagnostic once. In the existing `[settings]` table:

```toml
diagnostic_assistance_enabled = false
diagnostic_menu_enabled = false
diagnostic_master_switch_enabled = false
diagnostic_recording_enabled = false
diagnostic_attack_tracking_enabled = false
```

All switches default off and affect only Diagnostic. With everything off, the
command and mapper hooks call the game unchanged. Enable assistance first to
restore tested input assistance, then menu, master switch and recording one at
a time. Fully restart Smash between changes without rebuilding/replacing the NRO.
Recording also requires `battle_log_enabled = true` and uses `battle_log_max_mib`.
ATTACK tracking is experimental: like Standard, it installs the projectile-source
hook once after the first validated mapper installation, following `common` loading;
test it last. Menu can run without assistance; recording and
master-switch monitoring also have independent installation gates. Explicit
Training saves can start temporary workers. A menu being visible does not enable
assistance, and a master switch being installed does not enable disabled features.

Remove the old `diagnostic_live_execution` and `diagnostic_additional_systems` keys;
they now produce migration errors. Their replacements are assistance and the
three independent menu/master/recording switches respectively. Do not duplicate
the settings table. Startup prints all five flags. Standard ignores these new
switches, selects all five systems, and follows its normal feature configuration
through the shared startup path. Tests are not device certification.

Enable `diagnostic_menu_enabled` and press Minus on the configured controller to
open the menu. Late registration retains the normal host setup callback and uses
an optional dynamically resolved context getter if the host already initialized.
Missing/null context skips drawing safely; the boot log reports whether the
late-context fallback export was found.

Diagnostic uses the Cargo feature `diagnostic`, isolated `target/diagnostic`,
`releases/Diagnostic/` and matching versioned/sibling packages. Old no-startup
Diagnostic packages are not compatible with the new diagnostic identity; rebuild
before uploading. Uploaders reject mismatched stage metadata before connecting.
Retired diagnostic flags are no longer supported. No version bump is required.
Keep verified plugin/configuration backups, fully close Smash before replacement,
and authorize upload separately. Builds and host checks are not device verification.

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

Configuration is `configs.toml` beside independent `fighters/<name>.toml`, never a
combined fighter file. Omit `--fighter` for the config folder. A central transfer
replaces the whole `configs.toml`, including `[settings]`, `[menu]` and templates;
fighter-only transfers leave it untouched. There is no separate menu transfer or
`--include-menu` flag. Configuration previews, source
and destination rechecks, and verified backups occur after plugin verification
and before config overwrites. No timestamp comparison chooses authority.
`config.txt`, `sequences.txt` and `sequences.upload.txt` are never transferred.
See [Workbench](WORKBENCH.md) for current TOML validation and standalone sync.

A partial config failure is not atomic and does not roll back an already verified
plugin. Retain backups and keep Smash closed during device configuration writes.
Do not install duplicate copies of this plugin.
