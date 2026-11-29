# Autosmash — standalone Smash Ultimate network starter

A clean starting point for a **read-only Skyline telemetry mod** and a **local computer dashboard**. Native observations use verified public bindings; there are no move changes, automation policies, or controller-output writes. See [observation coverage](docs/OBSERVATIONS.md) for exactly what is readable, unavailable, and labeled.

## Included

- A Switch worker that starts when Skyline loads the mod, listens continuously on UDP **4244**, and sends fresh diagnostic snapshots to the computer on UDP **4245**.
- A computer worker that listens on **4245** and continuously sends to the Switch on **4244**. The two directions do **not** wait for replies before sending.
- A Switch overlay visible at startup. **Minus hides/shows the card without stopping networking**. It only reads controller buttons; it does not consume Minus, which may also perform its normal game action.
- A dependency-free Node.js live dashboard with player cards, local character artwork/reference GIFs, world-coordinate plotting, bounded analysis histories, readable field/action labels, connection health, and the existing explicit build/upload controls. See [LIVE_DASHBOARD](docs/LIVE_DASHBOARD.md) for coverage and interpretation limits.
- Fixed-size versioned packets, bounded memory/work, private-IPv4 peer checks, stale-peer recovery, and retry after socket failures.
- Beginner-oriented source comments, setup instructions, a complete wire-format reference, and host-only tests.

**“Always on” means while Smash, this plugin, and the dashboard are running and the Switch is awake.** UDP cannot guarantee delivery, ordering, zero downtime, or a particular latency. No packets can reach an unknown/offline computer. The Switch begins sending after a valid desktop heartbeat tells it the computer address; it stops targeting that address after three seconds of silence but keeps listening. Hiding either UI does not disable the workers.

## Start here

1. Follow [SETUP](docs/SETUP.md) for prerequisites and installation.
2. Run `npm --prefix dashboard start` from this folder to launch the computer dashboard ([scripts](dashboard/package.json)).
3. Enter the Switch's private LAN IPv4 address and start/apply the connection.
4. Begin at **100 packets/second per direction**. Increase rates only after measuring stability; the maximum is **1000**, not an unlimited busy loop.
5. See [PROTOCOL](docs/PROTOCOL.md) before replacing the example data with your own application fields.

The folder is self-contained: copy `autosmash/` elsewhere to begin a new project. Parent Kirby Assist files are not modified. The pinned native ImGui shim is included, but its separate renderer must already be installed on the Switch; see [vendor/README](vendor/README.md).

## Layout

| Path | Purpose |
| --- | --- |
| `src/lib.rs` | Skyline entry point, startup settings, worker/overlay startup |
| `src/configuration.rs` | Fixed ports and validated startup settings |
| `src/protocol.rs` | Platform-independent 64-byte packet encoding/validation |
| `src/transport.rs` | Nonblocking worker, peer lease, timing history, recovery |
| `src/overlay.rs` | Read-only network status and physical Minus detection |
| `config/config.toml` | Switch startup defaults to upload to the SD card |
| `dashboard/` | Local web UI, computer transport, build/upload tooling |
| `tests/transport_tests.rs` | Actual host UDP and configuration/protocol regressions |
| `tests/dashboard.test.mjs` | Desktop regression tests |
| `vendor/` | Matching native client shim and optional external renderer source patch |

## Focused validation without building a Switch mod

From this folder, run the isolated host tests (TOML parsing uses the real serde/toml dependencies):

```sh
cargo test --manifest-path tests/Cargo.toml --test starter -- --test-threads=1
node --test tests/dashboard.test.mjs
```

The UDP regression temporarily binds **loopback 4245** and refuses to silently use another port. Stop an existing dashboard first. Production transport never permits loopback; tests enable it explicitly.

Host tests are not hardware certification. The Switch NRO, native overlay ABI, scene coverage, suspension recovery, and real FTP deployment require the separate console acceptance checks in [SETUP](docs/SETUP.md). No Switch build or upload was performed when creating this template.

## In-game menu

Five pages: Connection, Observations, Widget examples, Appearance settings, and About. Minus toggles at any scene where the host renders; R3 cycles pages; D-pad up/down selects and left/right adjusts or activates Save/Reset. Buttons still reach Smash. Appearance applies immediately in memory; select Save to persist to SD `config.toml`. Writes run on a bounded background worker using a flushed temporary file and rename, with failure status displayed. Styling is scoped with paired ImGui pushes/pops and never alters the host input configuration. Network settings remain startup-only. See [MENU](docs/MENU.md).
