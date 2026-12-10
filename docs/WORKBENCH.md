# Local Workbench

Launch the existing desktop UI from the project directory:

```sh
python3 tools/workbench.py
```

Workbench uses a black/charcoal theme with neutral navigation and chart accents.
The header wraps long project paths on narrow screens.

Workbench provides local sequence editing, build/release operations, transfer tools,
and monitoring/capture views. Opening it does not itself authorize a build, upload,
or device mutation. Keep the launcher running; Close ends its owned services.

## Workflows

| Task | Boundary |
|---|---|
| Edit sequences | Review the diff and explicitly save; device/catalog replacement is separate |
| Build/package | Uses local release tools; see [Build](BUILD.md) |
| Transfer files | Explicit FTP operation; close Smash before active replacement |
| View/capture telemetry | Requires a compatible external sender and explicit connection |
| Offline UI check | `python3 tools/workbench.py --web --offline-smoke` |

## Networking limitation

The current Rust plugin has no native UDP telemetry/editor implementation.
Workbench's broker and historical monitoring controls do not supply a sender.
Do not assume the plugin streams because a desktop page or packaging description
mentions it. See [networking status](UNIFIED_NETWORKING.md).

Local browser HTTP, device FTP, and telemetry UDP are different channels.
A read-only view is not permission to modify device files. Capture on the computer
is not durable logging on the Switch.

## Sequence safety

Preserve authored names, defaults, settings and active device files. Compare source
and destination before replacing a whole catalog. Default direct uploads send and verify **only the plugin**, without configuration
reads, staging, or backups. Configuration sync is a separate explicit operation
after plugin verification; choose repo→Switch or Switch→repo, never timestamps.
See [sequence configuration](SEQUENCE_FILES.md) and verify the chosen operation.

## Troubleshooting

- Missing Cargo/Skyline: configure the existing toolchain before building.
- FTP failure: check the chosen device, server, port and target path; do not bypass backups.
- No telemetry: confirm a compatible sender rather than changing the game plugin implicitly.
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
