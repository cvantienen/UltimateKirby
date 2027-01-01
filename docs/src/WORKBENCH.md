# Workbench

Run `python3 tools/workbench.py` from the repository root. Python 3.11+ supplies TOML support. Workbench manages named Switch MCP servers over stdio and serves MkDocs at a dynamic localhost URL. Choose **Docs** to open the current URL. If MkDocs is missing, follow [documentation setup](DEVELOPMENT.md#documentation-maintenance). Starting Workbench does not build or deploy plugins.

| Task | Where to go |
| --- | --- |
| Edit a fighter | **Edit & transfer** → choose the individual TOML file, review the diff, and save |
| Package or install | **Build & releases** → build the Standard pair or deploy via MCP or FTP |
| Transfer configuration | **Edit & transfer** → choose direction and scope, preview, then confirm |
| Analyze a recording | **Game Logger** → connect live, replay `.kbtm` or import `.bin` |

Use the sidebar to switch tools without discarding a draft. Under **Build & releases → Release activity**, filter the latest 30 runs by action, version, target or outcome. Filtering affects the timeline only. Choose **View operation output** to inspect a run, then **Return to current log** to resume live output.

Run `python3 tools/workbench.py --web --offline-smoke` for the local UI smoke test. Offline playback does not require a console. The dashboard and Game Logger share `theme.css`. Python renders the timeline and bundled HTMX refreshes it locally; no CDN or Node runtime is needed. To rebuild browser dependencies, run `npm ci && npm run bundle` in `tools/workbench_ui`.

## Switch servers

In **Build & upload**, choose **FTP · enter IP address** for anonymous FTP (port `5000` by default), or select a named FTP or Switch MCP server. **All MCP servers** excludes FTP. Both methods use the same Standard build. If `templates.toml` is absent from the package, uploads preserve existing Switch templates and continue with any selected fighter files.

Workbench reads enabled stdio entries under `mcpServers` (or `servers` if `mcpServers` is absent) in `~/.copilot/mcp-config.json`. Use `switch`, `switch` followed by digits, or `switch-` or `switch_` followed by letters, digits, hyphens or underscores. Choose a distinct name for each console and check the selected name before deploying.

To use another file, set `KIRBY_SWITCH_MCP_CONFIG` to the path of a trusted JSON file outside the checkout before starting Workbench. The entries specify local commands to launch, so use only configurations you trust.

## Live Editor

1. In the mod, press **Minus**, navigate to **Connections**, then choose **L + R3 → Toggle Live Editor**. This listener is off at startup and independent of the Game Logger.
2. In Workbench open **Live Editor**, enter the Switch’s private IPv4 address and the 12-character code displayed on the Connections page. Pair on a trusted network only. Port `42421` authenticates requests and replies with HMAC-SHA256 but does **not** encrypt the TOML. Never expose the port publicly.
3. Choose **Edit live fighter**, select a fighter and load its SD file. Inspect sequences, existing settings and inherited values. Use **Override** to write a default into the draft. The raw TOML remains editable. Named presets live under `presets/<fighter>/` in Workbench state. Saving, renaming or switching a preset does not change the Switch.
4. Preview the diff and confirm **Save fighter**. The assist plugin checks the loaded revision and fighter ownership, rejects conflicting in-game edits, writes and verifies just the canonical `fighters/<id>.toml`, then refreshes the runtime selection. The client waits for an acknowledgement. If it is lost, reconnect and reload before trying again. An accepted save may finish even if the connection closes.
5. Disconnect and toggle Live Editor off when done. A new connection needs the current code. Sessions expire after 15 minutes without requests. Only one client can edit at a time. The code rotates on disconnect or after five failed attempts.

The worker does not depend on a Training or battle callback to receive requests. Network availability and timing in lobbies, Arenas and active play still require hardware verification. No operation changes native fighter mechanics. Use offline Training for initial checks.

## Configuration transfers

Close Smash, select the intended destination and confirm readiness under **Build & releases**. MCP checks the foreground application. [FTP](BUILD.md#optional-ftp-fallback) cannot check game status and must be selected individually. Keep backups enabled.

| Goal | Action | Configuration source |
| --- | --- | --- |
| Send saved edits without installing plugins | **Edit & transfer** → select direction and scope → preview → confirm | The selected folder or matching TOML files. Choose **Computer** as the source to send local edits. Reversing direction overwrites local files. |
| Build and install both plugins | **Build + Upload** | A fresh package built from `deployment/ultimate/kirby_assist/` |
| Install an existing build | **Upload built** | `deployment/Standard/ultimate/kirby_assist/`, even if you edited the source since building |
| Check installed plugins | **Verify installed** | No configuration checks or writes |

Both upload actions preserve configuration by default. Select fighter files, templates, or both **before each upload**. Selected files replace whole TOMLs, including saved overrides. A missing packaged `templates.toml` leaves the Switch copy unchanged. The readiness and replacement boxes reset after submission, even if the operation later stops. **Build only** never writes to the Switch.

Check the upload log for **Plugins only** or the package path and counts of changed and identical files. These counts describe the comparison before writing, not proof of success. If a recipe still looks old, preview a transfer from **Computer** to the Switch to compare the saved source with the destination without writing. If the console is unavailable, check that it is awake, reachable and not occupied by another client.

The local configuration lives in `deployment/ultimate/kirby_assist/`, not the generated [Standard package](BUILD.md#install-or-transfer). Transfer fighter files (`fighters/*.toml`) and optional `templates.toml`, not settings or appearance. [Migrate older recipes](SEQUENCE_SYNTAX_CHEATSHEET.md#migrating-older-recipes) before transferring. Validate local files without writing:

```sh
python3 tools/sequences/sequence_sources.py --check
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
```

## Game Logger

Use **Spectator view** to enlarge the arena, collapse Sources and suspend the detailed inspector, player cards and chart drawing without stopping capture. **Show dashboard** restores the current sample. Live preview buffers roughly 60–140 ms to absorb uneven packet delivery. Recorded playback loads upcoming `.kbtm` samples in advance. **Smooth positions** uses neighboring observations only across continuous ticks; pausing, stepping, joints and collision layers use sampled positions.

Shield strength, capture rings, object motion, trails and stage art are visual aids, not proof of a hit. Scene cards show reported mode, mapped buttons and available result entries. A missing fighter frame is not reconstructed from stale combat data.

Watching alone uses an in-memory preview. Only **Start recording** creates a clip, directly in `~/Downloads/game-<id>.kbtm` on the computer running Workbench. No second clip is stored in `battle-logs/`. The header shows **REC** and the sample count. A clip includes current scene/menu context for replay, not earlier fighter frames. Stopping before any new observation discards the empty clip.

On wide screens, scroll through fighter values and expanded native reads beside playback. **Freeze data** holds only the searchable field list, not playback or recording. **Sample data** identifies a frozen sample or an active filter. Switching sources clears both. With no filter, **Raw** displays the complete decoded sample ready to copy. During recording, stop or disconnect before switching sources. Downloads retain the clip’s filename.

Live scene and menu labels follow the displayed sample. Connection statistics describe the latest poll. **Preview missed** counts samples that expired from the rolling preview between polls, not every sample skipped during rendering. This is separate from reader drops and does not establish recording loss. **Closed** or **Error** means the displayed sample is no longer updating.

**Player HUDs** use slot and object ID, not player tags. The two circles show main and secondary stick direction; `?` means unavailable. Filled button labels are active game inputs, not evidence of a physical press. Under **Controller inputs**, physical and mapped reports show set bit numbers separately. Mapped axes use signed 8-bit scale; the numeric readings remain authoritative.

**Recent samples** plots up to 180 displayed observations by session time. Choose damage, speed, sample interval or unavailable query count. Points do not interpolate missing values. Seeking backward or changing matches clears the plot. Use **Pin filter** to watch matching fields above the dashboard while inspecting other data. Pins follow the displayed sample even when the field list is frozen. **Show all data** resumes the inspector, clears search and event filters, opens details and shows decoded JSON. Use the width and height sliders to adjust the layout.

**Zoom** narrows the scrubber around the playhead. Markers show timed events from the current event page within the visible range; select one to jump to its recorded sample. For overlapping markers, use the event list. **Follow** tracks playback and manual seeks. Paging through events pauses following without pausing playback. Check **Follow** to resume tracking, or **Find playhead** to locate the current sample once. Opening another recording turns Follow back on.

- **Live TCP telemetry**: Enable [Telemetry](TELEMETRY.md) on a trusted LAN. Enter the Switch’s private IPv4 address and choose **Connect** to view without saving. The query count tracks distinct registered query types seen since connection, not a percentage of game coverage. **Stop recording** finalizes the same file in Downloads without disconnecting. Disconnect or peer closure also finalizes an active recording. Recording stops at 4 GiB or one million samples. Choose **Disconnect** before starting another receiver.
- **Save query coverage**: Download a JSON list of observed and unobserved battle query names for the whole live connection, including time outside recorded clips. Unobserved queries may require a different fighter, object or situation. This is not proof of a failed read.
- **Replay .kbtm**: Choose a local [stream archive](TELEMETRY.md) (up to 4 GiB and one million samples). After indexing, play or seek by time. No console or frame extraction is needed.
- **Import .bin**: Open an existing recording for local playback and raw or JSON export.

Local `.bin` imports are deduplicated by SHA-256 in `battle-logs/` under Workbench state. Import one v9, packed v10 or streamed match `.bin` at a time (24 MiB per part; 4 GiB and 4,096 parts per streamed match). Quality is embedded. Playback shows observed samples; incomplete captures retain warnings. Damage and stock events do not establish attacker attribution.

## Local files and backups

Workbench uses `--state-dir` first, then `KIRBY_ASSIST_STATE_DIR`, then a sibling folder named `<checkout>-workbench-state/` beside the checkout selected by `--project`. Existing files are not moved. To reuse an earlier state folder, pass its path with `--state-dir`.

Build history points to the output files. It does not keep an extra NRO per run. Backups go directly in the checkout’s parent directory, not in Workbench state or the generated SD layout. See [Build and release](BUILD.md) for the backup location and how to skip a source backup.

An error naming `.preferences-…` means Workbench failed to save local preferences before uploading. Workbench recreates missing state and log folders, but cannot restore deleted history. Keep the state folder writable and exclude it from cleanup while Workbench is running. Restart Workbench after updating, then retry Upload with the desired configuration replacements checked.

## Network boundaries

Workbench and MkDocs use local HTTP. Plugin and TOML transfers use a named MCP server over stdio or explicitly selected FTP. Direct FTP by IP is for release operations; use a named FTP device for **Edit & transfer**. After restarting, reselect FTP rather than relying on a saved target. Live Editor (TCP 42421) and Game Logger (read-only TCP 42420) use separate connections.
