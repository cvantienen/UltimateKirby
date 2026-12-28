# Build and release

Install Rust, cargo-skyline, its Switch toolchain, and the matching ImGui static shim. The build links the shim from `crates/kirby_assist/lib/libimgui_smash.a`.

| Task | Local command |
| --- | --- |
| Host policy and adapter tests | `cargo test --manifest-path crates/kirby_assist_core/Cargo.toml` |
| Switch-target compile checks | `(cd crates/kirby_assist && cargo skyline check)` and `(cd crates/game_reader && cargo skyline check)` |
| Build and package both plugins | `python3 tools/release/build.py` |

Standard is the only release. The packager builds `libkirby_assist.nro` from `crates/kirby_assist` (policy, menu and controller overlays) and `libgame_reader.nro` from `crates/game_reader` (native battle hooks and TCP). There is no root plugin manifest. Build either plugin with `cargo skyline build --release` inside its directory. Each has its own lockfile and `target/aarch64-skyline-switch/release/` directory.

For an isolated source build, keep the sibling directories `game_reader_api` (including `schema/`) and `switch_socket` beside either plugin. Assist additionally needs `kirby_assist_core` (including `resources/`) and its own `lib/`. Neither build reads the other plugin’s implementation. The complete checkout is required for paired integration tests and release packaging. Only the runtime NROs go on the console, not the SDK or the socket crate.

The combined build creates a fresh `deployment/Standard/` with these paths relative to the SD root:

- `atmosphere/contents/01006A800016E000/romfs/skyline/plugins/` — both matching NROs.
- `ultimate/kirby_assist/` — configuration copied from `deployment/ultimate/kirby_assist/`. The build leaves the source files untouched.

`deployment/Standard/VALIDATION.json` is a local build record. Do not copy it to the SD card. Edit the source configuration, not the generated package: the next build replaces the package.

The build writes `kirby_assist-<version>-source.zip` in the checkout’s parent directory. Run `python3 tools/release/build.py --no-backup` to skip this source backup. Back up private configuration separately.

The pair uses compiled gameplay defaults. Only `fighters/*.toml` and optional `templates.toml` are deployed as configuration. The reader starts on; [TCP telemetry](TELEMETRY.md) is off by default. A standalone reader build needs only `libgame_reader.nro` at runtime, plus the optional manually managed `/ultimate/game_reader/telemetry.conf` for TCP startup. Packaging does not overwrite it.

Build the reader alone with `(cd crates/game_reader && cargo skyline build --release)`. The process-local ABI is version 7: Assist looks up `game_reader_subscribe_v7` when `common` loads. Use matched builds; a missing or incompatible reader leaves Assist input disabled. KBTM v1 recordings remain compatible. The neutral `crates/game_reader_api` crate owns the callback layout, snapshot identity and recording schema. Game Reader has no Cargo dependency on Assist and does not request a fighter-data provider. TCP capture works without a subscriber.

## Install or transfer

Building does not deploy. Fully close Smash and back up both plugins and your SD configuration. Run `python3 tools/workbench.py`, select the named Switch MCP server for the destination, and deploy the Standard pair together. Review [configuration transfers](WORKBENCH.md#configuration-transfers) before replacing any saved recipes.

For setup prerequisites, see [Install](INTEGRATION.md). Never mix releases. [Verify input in offline Training](DEVELOPMENT.md#verification) after installation.

### Optional FTP fallback

For anonymous FTP, choose **FTP · enter IP address** in Workbench, enter the Switch’s private IPv4 address and port (default `5000`), close Smash, confirm readiness and select **Build + Upload**. No JSON or MCP is required. Workbench remembers the address and port. For named devices or custom logins, use the configuration below.

Keep MCP as the default. If MCP is unavailable, run an FTP server rooted at the SD card **only on a trusted private LAN**. FTP sends files and credentials in clear text. Never expose it to the internet. Create `~/.config/ultimatekirby/ftp.json` outside the checkout (or set `KIRBY_SWITCH_FTP_CONFIG` to another external file) and restrict it to your account (`chmod 600`):

```json
{
  "ftp-desk": {"host": "192.168.1.42", "port": 5000}
}
```

Use `ftp-` names and direct numeric IPv4 addresses in `10/8`, `172.16/12` or `192.168/16`. Port defaults to 5000; optional `user` and `password` fields override anonymous login. Restart Workbench. **Configured (FTP)** means the name is available, not that the console was contacted. Select the FTP name explicitly; there is no automatic failover. Close Smash completely and check the ready box before writing: FTP cannot verify game status.

Use a server supporting passive binary transfers, `SIZE`, `NLST` and rename. Keep backups enabled to save the original files in a verified ZIP beside the checkout. Workbench stages the pair and selected configuration on the SD card, verifies by read-back and attempts rollback on failure. If recovery is incomplete, keep Smash closed and use the reported transaction suffix and backup to recover before retrying. Stop the FTP server when finished.
