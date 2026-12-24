# Workbench

Run `python3 tools/workbench.py` from the repository root. Python 3.11+ supplies TOML support. The local UI includes recipe editing, build and release controls, configuration transfer, and live or recorded battle observations. Launching it does not start an FTP transfer or build.

| Task | Where to go |
| --- | --- |
| Edit a fighter | **Edit & transfer** → choose the individual TOML file, review the diff, and save |
| Package or install | **Build & releases** → build or upload the matching Standard pair |
| Transfer configuration | **Edit & transfer** → choose direction and scope, preview, then confirm |
| Analyze a recording | **Game Logger** → connect live, replay `.kbtm` or import `.bin` |

Run `python3 tools/workbench.py --web --offline-smoke` for the local UI smoke test. Offline mode supports local playback and blocks FTP.

## Configuration transfers

The combined recipe importer has been removed. [Migrate older recipes](SEQUENCE_SYNTAX_CHEATSHEET.md#migrating-older-recipes) before transferring. Run `python3 tools/sequences/sequence_sources.py --check` to validate local configuration without writing files.

Direct plugin uploads verify both NROs by default. Close Smash before writing device files. Full sync selects `fighters/*.toml` and optional `templates.toml`; absent templates leave the destination untouched. The templates-only scope (`--config-part config` for the uploader) requires that file. There is no settings or appearance transfer.

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch1 --fighter kirby --dry-run
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch1 --fighter kirby --confirm
```

Use `switch1` or `switch2` for the saved destination. Omit `--fighter` to select the configuration folder. To write to the Switch, select `repo-to-switch`, close Smash and add `--smash-closed --confirm`. The tools preview differences, validate with the host parser, recheck source and destination, and back up existing selected files before overwriting. Configuration failures do not roll back a separately verified plugin upload. [Build and upload](BUILD.md#install-or-transfer)

## Game Logger

- **Live TCP telemetry**: On a trusted private LAN, leave the reader on and enable TCP in [Telemetry](TELEMETRY.md). Enter the Switch’s private IPv4 address and choose **Connect**. The live view draws the latest fighter positions and shows scene and overlay changes. Use Record, Stop and Download to keep a `.kbtm` clip on the Mac. Choose **Disconnect** before starting another receiver.
- **Replay .kbtm**: Choose a local [stream archive](TELEMETRY.md) (up to 4 GiB and one million frames). After indexing, play or seek by time. No console or frame extraction is needed.
- **Import .bin**: Open an existing recording for local playback and raw or JSON export.

Local `.bin` imports are deduplicated by SHA-256 in `battle-logs/` under Workbench state. Import one v9, packed v10 or streamed match `.bin` at a time (24 MiB per part; 4 GiB and 4,096 parts per streamed match). Quality is embedded. Playback shows observed samples; incomplete captures retain warnings. Damage and stock events do not establish attacker attribution.

## Local files and backups

Workbench state defaults to a sibling folder named `<checkout>-workbench-state/`. Build history points to the output files. It does not keep an extra NRO per run. Configuration transfers keep host recovery copies by default. Use `--no-backup` only if you already have a verified copy.

## Network boundaries

Workbench uses local HTTP for its interface and explicit FTP for plugin and TOML transfers. Optional desktop Training transport needs its own compatible peer. Live game telemetry uses a separate read-only TCP client.
