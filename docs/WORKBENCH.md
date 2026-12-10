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
and destination before replacing a whole catalog. Default direct uploader behavior
stages an inactive sequence file; guided transfers can select different behavior.
See [sequence configuration](SEQUENCE_FILES.md) and verify the chosen operation.

## Troubleshooting

- Missing Cargo/Skyline: configure the existing toolchain before building.
- FTP failure: check the chosen device, server, port and target path; do not bypass backups.
- No telemetry: confirm a compatible sender rather than changing the game plugin implicitly.
- Failed operation: inspect the bounded local output and preserve partial-update evidence.
