# Local Workbench

Launch the existing desktop UI from the project directory:

```sh
python3 tools/workbench.py
```

Workbench uses a black/charcoal theme with neutral navigation and chart accents.
The header wraps long project paths on narrow screens.

Workbench provides local sequence editing, build/release operations, transfer tools,
and recorded Battle Logs analysis. Live monitoring and telemetry/capture have been removed. Opening it does not itself authorize a build, upload,
or device mutation. Keep the launcher running; Close ends its owned services.

## Code organization

- `tools/workbench.py`: launcher, preferences, release/transfer workflows, and Training session.
- `tools/workbench_app/workbench_controller.py`: background jobs and immutable edit/transfer previews.
- `tools/workbench_app/workbench_gui.py`: authenticated loopback HTTP routes and service lifetime.
- `tools/workbench_app/workbench_battle.py`: recorded Battle Logs decoding and local library.
- `tools/workbench_app/workbench_broker.py`, `workbench_local_broker.py`, and `workbench_wire.py`: optional Training transport; no telemetry collection or archive capture.
- `tools/workbench_ui/index.html`: static workspace markup; `dashboard.js` handles presentation and `operations.js` handles interactive operations.
- `tools/tests/workbench/` and `tools/tests/web/`: Python workflow and browser regression tests, separate from production code.

Bootstrap CSS is loaded with one pinned CDN link. Local styling and bundled Lucide/Chart.js remain available without that CDN; Bootstrap JavaScript is not needed.
Native HTML disclosures replace generated layout. JavaScript remains necessary for asynchronous operations, preview invalidation, clipboard access, and recorded playback. Navigation alone never initiates device operations.

## Workflows

| Task | Boundary |
|---|---|
| Edit sequences | Review the diff and explicitly save; device/catalog replacement is separate |
| Build/package | Uses local release tools; see [Build](BUILD.md) |
| Transfer files | Explicit FTP operation; close Smash before active replacement |
| Offline UI check | `python3 tools/workbench.py --web --offline-smoke` |

## Battle Logs

Open **Battle Logs** in Workbench navigation. The page keeps read-only FTP
retrieval separate from local analysis:

1. Set the saved Switch host and FTP port under **Build & releases → FTP destinations**.
2. Choose the Switch on Battle Logs and click **List game logs**. Only
   `/ultimate/kirby_assist/battle_logs/*.bin` recordings are offered; unfinished
   temporary files are ignored.
3. Choose a recording and click **Download & analyze**, or import a `.bin`
   already downloaded to your computer. Neither action modifies Switch files.
4. Scrub measured time, step samples, or play at 0.25×–4× speed. Select an event
   to jump to its observation. Filter status transitions, damage increases,
   stock losses, and observation gaps.
5. Export the original binary or decoded JSON for further investigation.

Validated recordings persist in `battle-logs/` inside the selected workbench
state directory. SHA-256 identities deduplicate imports and downloads. The local
library displays up to 500 newest recordings; the API pages observations and
events rather than returning an entire match on each playback request.

The decoder follows the game's `KBRYREC` version 1 binary format (maximum 8 MiB),
including optional shield, jumps, stocks, controller values and stage ID. Unknown
native statuses and fighter kinds retain numeric IDs. Unsupported, malformed,
out-of-order, or incomplete files are rejected without archiving them. Gap,
truncation, missing-fighter and unconfirmed-end warnings remain visible.

Playback is a **recorded position map**, not a native Smash replay: no inferred
frames, interpolation, stage platforms, hitboxes, move execution, or physics.
Damage increases do not identify the attacker or prove a combo; stock decreases
are observed counts, not attributed kills. Events are not inferred across long
observation gaps or absent fighter samples. Controller presses cannot be
reconstructed when the game did not record input metadata. Offline smoke mode
permits local import/playback but blocks FTP. Opening Workbench never initiates
FTP retrieval automatically.

## Networking limitation

The current Rust plugin has no native UDP telemetry/editor implementation.
The retained Training connection transport does not supply a sender.
Do not assume the plugin streams because a desktop page or packaging description
mentions it. See [networking status](UNIFIED_NETWORKING.md).

Local browser HTTP, device FTP, and optional Training UDP transport are different channels.
A read-only view is not permission to modify device files.

## Sequence safety

Preserve authored names, defaults, settings and active device files. Compare source
and destination before replacing a whole catalog. Default direct uploads send and verify **only the plugin**, without configuration
reads, staging, or backups. Configuration sync is a separate explicit operation
after plugin verification; choose repo→Switch or Switch→repo, never timestamps.
See [sequence configuration](SEQUENCE_FILES.md) and verify the chosen operation.

## Troubleshooting

- Missing Cargo/Skyline: configure the existing toolchain before building.
- FTP failure: check the chosen device, server, port and target path; do not bypass backups.
- Failed operation: inspect the bounded local output and preserve partial-update evidence.

## Split TOML desktop workflow

Python 3.11+ is required for stdlib `tomllib`. The editable deployment is
`deployment/ultimate/kirby_assist/config.toml` (`[universal.settings]` and
`[template.id]`) beside `fighters/<name>.toml` (for example
`[kirby.settings]` and `[kirby.neutral.id]`). Text, action and enum values
are quoted TOML strings; numbers and booleans are typed. There is no assembled
fighter file. Build/package never read, assemble or validate configuration; source ZIPs also
exclude deployment configuration.

Plugin upload is the fast default:

```sh
python3 tools/release/upload_switch.py 192.168.1.142 -v 1.7.6
```

Optional configuration sync starts **after** plugin upload/read-back verification:

```sh
python3 tools/release/upload_switch.py 192.168.1.142 -v 1.7.6 --config-direction repo-to-switch --fighter kirby --confirm-config --smash-closed
```

For a separate read-only preview (FTP reads only), then an explicitly confirmed
configuration sync, use:

```sh
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch2 --fighter kirby --dry-run
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch2 --fighter kirby --confirm
```

Omit `--fighter` for the configuration folder. Transfers overwrite selected files,
not unselected fighters; `menu.json` remains separate and preserved unless
`--include-menu` is explicitly supplied. Source and destination are rechecked
after preview. Every existing selected configuration file is backed up and
verified before the first configuration overwrite. Plugin failures prevent
optional sync; config failures do not undo an already verified plugin.

Workbench Ship follows the plugin-only path. Edit & transfer provides explicit
folder/fighter previews and confirmations. For the fighter editor, select an
individual `fighters/<name>.toml`; the legacy combined live editor is disabled.
Neither `config.txt`, `sequences.txt`, nor `sequences.upload.txt` is transferred.

Legacy migration is a local, explicit import only (no runtime fallback):

```sh
python3 tools/sequences/sequence_sources.py --import-file path/to/sequences.txt --dry-run
python3 tools/sequences/sequence_sources.py --import-file path/to/sequences.txt
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
```

Explicit configuration validation, imports, transfers and edited drafts invoke
the existing offline Rust host validator with frozen TOML bytes. It checks the
exact runtime parser and catalog semantics (actions, names, tuning keys and limits)
before any configuration overwrite. This may compile the host validator; it never
builds the Switch plugin. Mod-only builds/uploads do not invoke it.

Import previews enumerate newly created, changed and removed TOML files; applying
an import backs up old sources, rechecks them and verifies independent outputs.
Keep the original export for legacy-parser regression tests, never deployment.
