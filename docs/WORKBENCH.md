# Workbench

Run `python3 tools/workbench.py` from the repository root. Python 3.11+ supplies TOML support. The local UI includes recipe editing, build and release controls, configuration transfer, and Battle Logs playback. Launching it does not start an FTP transfer or build.

| Task | Where to go |
| --- | --- |
| Edit a fighter | **Edit & transfer** → choose the individual TOML file, review the diff, and save |
| Package or install | **Build & releases** → select Standard or [Diagnostic](DIAGNOSTICS.md) and use a matching artifact |
| Transfer configuration | **Edit & transfer** → choose direction and scope, preview, then confirm |
| Analyze a recording | **Battle Logs** → import a local file or explicitly retrieve a device log |

Run `python3 tools/workbench.py --web --offline-smoke` for the local UI smoke test. Offline mode supports local playback and blocks FTP.

## Configuration transfers

The combined recipe importer has been removed. [Migrate older recipes](SEQUENCE_SYNTAX_CHEATSHEET.md#migrating-older-recipes) before transferring. Run `python3 tools/sequences/sequence_sources.py --check` to validate local configuration without writing files.

Direct plugin uploads send and verify the NRO by default. Transfer TOML separately. Check the destination and close Smash before writing active device files. A fighter-only transfer leaves the central file alone. A central transfer replaces all of `configs.toml`, including settings, appearance, and templates.

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch1 --fighter kirby --dry-run
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch1 --fighter kirby --confirm
```

Use `switch1` or `switch2` for the saved destination. Omit `--fighter` to select the configuration folder. To write to the Switch, select `repo-to-switch`, close Smash and add `--smash-closed --confirm`. The tools preview differences, validate with the host parser, recheck source and destination, and back up existing selected files before overwriting. Configuration failures do not roll back a separately verified plugin upload. [Build and upload](BUILD.md#install-or-transfer)

## Battle Logs

1. Set the Switch host and FTP port in **Build & releases → FTP destinations**.
2. Open **Battle Logs** and choose **List game logs**, then **Download & analyze**. You can also import a local `.bin`.
3. Scrub measured time, step samples, or filter observed status, damage, stocks, and gaps.
4. Check **Native query observations** for fighter meters, enabled transition terms, command sources and timing. Check contact and damage separately.
5. Export the original recording or decoded JSON when needed.

Device reads are limited to completed `/ultimate/kirby_assist/battle_logs/*.bin` files. The decoder supports only `KBRYREC` v9 with a 24 MiB import cap. Local files are deduplicated by SHA-256 in the workbench state's `battle-logs/` folder.

Import one v9 `.bin` file; recording quality is embedded, so old recordings and quality-sidecar imports are unsupported. Playback charts recorded observations. Unknown statuses retain numeric IDs, and incomplete recordings show coverage warnings. Damage and stock events are observations without automatic attacker attribution. [Recorder format and limits](TELEMETRY.md)

## Local files and backups

Workbench state defaults to a sibling folder named `<checkout>-workbench-state/`. Build history points to the output files. It does not keep an extra NRO per run. Configuration transfers keep host recovery copies by default. Use `--no-backup` only if you already have a verified copy.

## Network boundaries

Workbench uses local HTTP for its interface and explicit FTP for device file operations. Optional desktop Training transport needs its own compatible peer. The native plugin records files locally. The earlier live UDP telemetry and remote editor are retired.
