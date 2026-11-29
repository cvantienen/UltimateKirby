# Setup, build, upload, and acceptance checklist

## 1. Required software and hardware

### Switch

- A homebrew-capable Switch with a compatible Atmosphere installation and **Skyline** for Smash Ultimate (`01006A800016E000`). This kit does not install custom firmware or bypass hardware restrictions.
- Smash Ultimate and a Skyline/native toolchain combination compatible with your console setup. There are no Smash executable offsets or fighter SDK dependencies in this starter.
- For the default overlay build: one matching **imgui-smash renderer host** installed as a Skyline plugin. See [native provenance](../vendor/README.md). A missing or incompatible host can prevent loading; use the headless feature option for isolation.
- An awake Switch and computer on the same trusted private IPv4 LAN. USB alone is not a UDP network connection. Wired Ethernet is usually more stable than busy Wi-Fi.
- For upload: an FTP server on the Switch, normally port **5000**, reachable while **Smash is completely closed**. FTP setup and credentials depend on your homebrew server. Do not expose FTP or UDP ports to the internet.

### Computer

- **Node.js 22 or newer** for the dashboard. It uses built-in modules; there are no npm runtime dependencies to install.
- **Rust**, a compatible nightly/toolchain for `cargo-skyline`, and **cargo-skyline** with its Switch target/standard library installed. Follow the official Skyline toolchain setup for the versions you select. `cargo skyline build --release` must work independently; a normal desktop Cargo build is not a substitute.
- **curl** with FTP support for guarded deployment tooling.
- A browser for the local dashboard. Allow inbound UDP **4245** from your Switch in the computer firewall. Allow computer-to-Switch UDP **4244**. The browser HTTP server stays on loopback, not on the LAN.

Prerequisites are documented, not automatically installed. No dependency download or console build was needed for the host-only Rust validation performed when this kit was created.

## 2. Configure the stream

The fixed transport ports preserve Kirby Assist's familiar numbers but use a new protocol. **Do not run Kirby Assist's diagnostic streams and Autosmash simultaneously**: both would compete for Switch ports 4244/4245 or dashboard bind addresses. Remove/disable the conflicting plugin before installing this network-only starter; this uploader does not remove other mods for you.

Edit [config/config.toml](../config/config.toml):

```toml
outgoing_packets_per_second=100
example_application_value=42
overlay_controller_player_index=0
```

- Packet rate: 1–1000, default 100. This is a target rate, not a throughput guarantee.
- Example number: unsigned 64-bit integer; values above 9223372036854775807 must be quoted decimal strings in TOML. This exists only to demonstrate application data.
- Controller index: 0–7; 0 is player one, also checking handheld controls. GameCube controllers lack Minus; use a supported Joy-Con/Pro controller to hide/show the overlay.
- Transport settings are read once when Smash starts; menu appearance can be explicitly saved while running. Missing/invalid files use all defaults and display a fallback warning; restart Smash after uploading changes.
- Both ports are constants in [configuration.rs](../src/configuration.rs) and must match the desktop protocol if changed for a fork.

## 3. Start the dashboard

Run the `start` script from [dashboard/package.json](../dashboard/package.json) using Node/npm. Open the loopback URL printed by the server, enter the Switch's private IPv4 address, and apply the connection settings. The dashboard can run before the Switch plugin; it continues heartbeats and detects the Switch when it appears. Closing the browser tab does not stop the Node worker; stopping its process does.

Use metrics to confirm that sent **and** received packet counts rise. An outgoing counter alone does not prove the Switch is reachable. [PROTOCOL](PROTOCOL.md) explains RTT, jitter, observed gaps, and why one-way latency is not measured.

## 4. Build only when you request it

From the standalone `autosmash/` folder:

```sh
cargo skyline build --release
```

The expected artifact is `target/aarch64-skyline-switch/release/libautosmash.nro`. If your toolchain outputs elsewhere, confirm its location rather than uploading a stale binary. The dashboard build control runs this fixed command and shows output/errors. It does not install missing toolchains silently.

Optional isolation build, without any Switch UI dependency:

```sh
cargo skyline build --release --no-default-features
```

This retains both network directions but intentionally has **no overlay**. Default builds include the overlay. The native shim lives in `vendor/`; `IMGUI_SMASH_LIB_DIR` can override that directory with an authorized compatible shim.

## 5. Upload explicitly with Smash closed

Use the dashboard upload control only after a successful selected build, and explicitly confirm that Smash is closed. Start your Switch FTP server and verify its private IPv4 address/port. Only these destination files belong to the starter:

```text
/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libautosmash.nro
/ultimate/autosmash/config.toml
```

Existing files must be downloaded, backed up, and hash-verified **before replacement**. The uploaded files must also be read back for verification. Ambiguous missing-file/FTP errors must stop deployment rather than being treated as permission to overwrite. Backup/verification protects file replacement; it does not make a multi-file FTP deployment atomic or prove runtime safety. If deployment fails midway, keep Smash closed and restore the verified backups or complete the upload before launching it.

The uploader does not replace the ImGui host, modify other mods, upload source archives, or reboot the console. FTP is unencrypted; only use a trusted LAN. Restart Smash after installation, and watch for Skyline loading errors if the overlay host is absent.

## 6. Console acceptance checks (not yet performed)

1. Start Smash with only compatible required plugins. Confirm Autosmash appears without entering Training or a battle.
2. Confirm the dashboard receives role-2 packets and Switch receives role-1 packets; both counters increase continuously at idle and during scene changes.
3. Press/release Minus once: card hides. Counters continue rising. Press again: card returns. Holding Minus must not flicker the overlay. Its ordinary in-game action is not suppressed.
4. Stop/restart the dashboard. After the three-second lease, stale state should clear; a valid heartbeat should automatically restore the stream.
5. Disconnect/reconnect Wi-Fi. Confirm recovery without enabling a menu. Errors may recreate the socket/session; this is expected.
6. Suspend/resume the Switch. No uptime is promised while suspended; confirm fresh streaming resumes instead of replaying queued old snapshots.
7. Measure at 100 Hz first, then increase gradually. Compare actual receive rates and RTT/gaps. Do not interpret saturation as a reason to remove receive budgets or sleeps.
8. Confirm ordinary gameplay is unchanged: no fighter/controller output hooks exist. Test native renderer compatibility across menu/battle/end-of-match transitions separately.
9. Exercise a deployment with existing files and verify both backups and final readback. Do not first test overwrite behavior on irreplaceable files.

Host-only tests exercise real local UDP, protocol validation, continuous sending without per-packet requests, timing acknowledgements, lease expiry, and session restart. They cannot certify the native renderer, NRO linker imports, console firmware compatibility, or real FTP hardware behavior.
