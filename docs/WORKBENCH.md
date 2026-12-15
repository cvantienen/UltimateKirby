# Local Workbench

Launch the existing desktop UI from the project directory:

```sh
python3 tools/workbench.py
```

Workbench provides local sequence editing, build/release operations, transfer tools,
and recorded Battle Logs analysis. Desktop live monitoring/raw stream capture
views are removed; native binary battle recording is implemented separately.
Opening Workbench does not itself authorize a build, upload or device mutation. Keep the launcher running; Close ends its owned services.

## Code organization

- `tools/workbench.py`: launcher, preferences, release/transfer workflows, and Training session.
- `tools/workbench_app/workbench_controller.py`: background jobs and immutable edit/transfer previews.
- `tools/workbench_app/workbench_gui.py`: authenticated loopback HTTP routes and service lifetime.
- `tools/workbench_app/workbench_battle.py`: recorded Battle Logs decoding and local library.
- `tools/workbench_app/workbench_broker.py`, `workbench_local_broker.py`, and `workbench_wire.py`: optional Training transport; no telemetry collection or archive capture.
- `tools/workbench_ui/index.html`: static workspace markup; `dashboard.js` handles presentation and `operations.js` handles interactive operations.
- `tools/tests/workbench/` and `tools/tests/web/`: Python workflow and browser regression tests, separate from production code.

Local styling and bundled icons/charts work without the pinned Bootstrap CSS CDN;
JavaScript is required for operations and playback. Navigation never initiates
device operations.

## Workflows

| Task | Boundary |
|---|---|
| Edit sequences | Review the diff and explicitly save; device/catalog replacement is separate |
| Build/package | Uses local release tools; see [Build](BUILD.md) |
| Transfer files | Explicit FTP operation; close Smash before active replacement |
| Offline UI check | `python3 tools/workbench.py --web --offline-smoke` |

In **Build & releases**, the build selector offers only **Standard** and
**Diagnostic**, defaulting to Standard each launch. Diagnostic retains the working
same-binary feature test using five independent `[settings]` booleans:
`diagnostic_assistance_enabled`, `diagnostic_menu_enabled`,
`diagnostic_master_switch_enabled`, `diagnostic_recording_enabled`, and
`diagnostic_attack_tracking_enabled`. All default off. Enable one at a time and
restart Smash without rebuilding; test experimental ATTACK tracking last.
Recording additionally requires `battle_log_enabled`. Remove the two retired
Diagnostic keys; startup rejects them with migration guidance. Earlier numbered stages are retired; existing packages are
left on disk and should not be confused with the newly built Diagnostic.

Build, upload, preview and verify share the selection and require matching package
metadata. Rebuild Diagnostic before its first upload; old no-startup Diagnostic
packages are rejected. Preserve plugin/configuration backups and leave configuration
replacement unchecked unless explicitly requested. Standard remains a separate
full-featured build, not a claim that all additional systems are device-validated.
See [Diagnostic testing](BUILD.md#diagnostic-same-binary-passivelive-test).

Transfer paths are remembered across launches. Changing an endpoint resets its path
to the local configuration default or `/ultimate/kirby_assist` on the Switch;
review the path before previewing. Central configuration replacement always
transfers the complete `configs.toml`; it is not a menu-only save.

Plugin uploads with configuration synchronization reject unsupported custom remote
roots or FTP credentials before any plugin upload. Local `.diagnostic-backups`
are excluded from packaged source archives.

<a id="battle-recordings"></a>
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

The decoder accepts `KBRYREC` versions 1–8 with a 128-byte header and a
24 MiB cap, including recordings above the default 18 MiB native budget.
Current recordings include optional fighter/stage/controller data,
bounded attack-observed objects, typed auxiliary query results and loss/coverage
TLVs. Unknown native statuses and fighter kinds retain numeric IDs. Unsupported,
malformed, out-of-order or structurally incomplete files are rejected without
archiving; valid partial/truncated recordings retain warnings. Gap, missing-fighter,
unconfirmed-end and incomplete-loss-detail evidence remain visible.
The wire reference is `crates/kirby_assist_core/docs/TELEMETRY.md`.

### Native recording contract

Startup `[settings]` accepts `battle_log_enabled` (Rust default `true`)
and `battle_log_max_mib` (1–24, default 18). When enabled, the native runtime
preallocates **one buffer of the configured MiB size**; the same allocation is
recycled after saving, not replaced with a fixed budget.
The byte cap includes the header; the record limit is 100,000. Append/finish do
not allocate, access native state or perform file I/O. A full buffer truncates
rather than recycling within that match. A worker saves/recycles the single
buffer only after observed inactive phase and 500 ms grace; missing callbacks
alone do not establish match end. Startup/save failure or a skipped later match
while the buffer is pending/writing remains possible.

Current v8 retains the **128-byte**, little-endian `KBRYREC` header/records with
bounded TLVs (`u16` kind, `u32` length):

| Kind | Payload |
| --- | --- |
| 1 | 72-byte typed query: object, update/time, ID/type/source, five arguments and value |
| 2 | Controller prefix, optional mapped-capture timestamp and present 32-byte physical/mapped states |
| 3 | 16-byte scope/query-drop/controller-drop/unavailable counts |
| 4 | 64-byte loss reason/domain, known flags, count, generation/update/time ranges and query/controller counts |

Scalar query IDs extend through 50 in v8; IDs 38–41 (reserved launch X/Y,
total hit status, attacker entry) were added in v5. Queries retain boolean,
sign-extended i32, u64 or f32-bit values; source 1 means native. These are actual instrumented reads,
not guaranteed fields per sample. Geometry TLVs 5/6 retain attack/shape evidence; they do not establish exhaustive
native geometry capture. In v8, controller flag bit 4 marks a detached local
mapper packet with unknown update/fighter, and bit 5 inserts a mapped-capture
elapsed timestamp immediately after flags. The extension schema bounds queries at 256,
controllers at eight and loss TLVs at 64. Query/loss extensions add no new native
scans; existing baseline/object/controller sampling still has workload.

Header byte 15 is a loss-reason bitmap, 121 a domain bitmap; 122/124/126 hold
saturated u16 omitted query/controller/unavailable counts. Flag bit 5 marks
saturation, bit 6 incomplete/unavailable loss detail. The winner-entry mask at
120 requires authoritative-result flag bit 4; it is not a kill/object-ID ledger.
Loss reasons distinguish contention, invalid/stale observations, queue/buffer
exhaustion, excluded scope and update discontinuity. Counts overlap with header/
coverage summaries: do not sum blindly. Unknown ranges and lower bounds remain
explicit; times are observations, not synthesized missing-frame intervals.

Scope bits identify scalar lease (1), controller callback (2) and bounded objects
(4), not all native APIs. Auxiliary values depend on the valid synchronous lease
and callers' queries; geometry/direct reads are excluded. At most 32 remembered
attack-observed weapons/items are sampled, not all allocations. DEAD/REBIRTH
packets retain identity/status, with unavailable combat facts rather than a live
pose. Neither whole-body hit status nor attacker-entry queries form a complete
hurtbox or causal-attribution model. Source/host checks do not certify device
ABI, complete capture, performance or online compatibility.

Playback is a **recorded position map**, not a native Smash replay: no inferred
frames, interpolation, stage platforms, hitboxes, move execution, or physics.
Damage increases do not identify the attacker or prove a combo; stock decreases
are observed counts, not attributed kills. Events are not inferred across long
observation gaps or absent fighter samples. Controller records preserve measured
values where present, not complete press/edge histories: physical held bits and
unnormalized mapped axes differ, and mapped triggers are explicitly unavailable.
Auxiliary reads are callback-lease observations, not all APIs or every-frame facts;
loss/coverage counts overlap and must not be summed blindly. Offline smoke mode
permits local import/playback but blocks FTP. Opening Workbench never initiates
FTP retrieval automatically.

## Networking limitation

**Native binary battle logging and networking are different boundaries.**
The current plugin implements a bounded v8 `KBRYREC` recorder and idle file-save
worker, not the historical unified UDP transport, ASOB/ASRQ/ASLG sender or remote
editor. Earlier always-running Switch streams, fixed UDP ports and delivery
protocols are not current setup instructions.

Recordings are retrieved explicitly over FTP or imported locally; they are not
live telemetry or full-game replays. See the
[recording contract](WORKBENCH.md#battle-recordings).

Desktop Workbench retains only the optional Training editor transport; the live monitor,
telemetry viewer, and capture tooling have been removed. The transport requires a compatible peer; its presence does not mean Kirby Assist
publishes that data. FTP installation is separate and remains available through
explicit release tools.

See [Workbench](WORKBENCH.md), [build/install](BUILD.md), and
[observations](OBSERVATIONS_AND_TIMING.md). Restoring native transport would be a
new implementation task, not a documentation or layout change.

Local browser HTTP, device FTP, and optional Training UDP transport are different
channels. A read-only view is not permission to modify device files.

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
`deployment/ultimate/kirby_assist/configs.toml` (`[settings]`, `[menu]` and
`[template.id]`) beside `fighters/<name>.toml` (for example
`[kirby.settings]` and `[kirby.neutral.id]`). Text, action and enum values
are quoted TOML strings; numbers and booleans are typed. There is no assembled
fighter file. Build/package never read, assemble or validate configuration; source ZIPs also
exclude deployment configuration.

Plugin upload is the fast default:

```sh
python3 tools/release/upload_switch.py 192.168.1.142 -v VERSION
```

Optional configuration sync starts **after** plugin upload/read-back verification:

```sh
python3 tools/release/upload_switch.py 192.168.1.142 -v VERSION --config-direction repo-to-switch --fighter kirby --confirm-config --smash-closed
```

For a separate read-only preview (FTP reads only), then an explicitly confirmed
configuration sync, use:

```sh
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch2 --fighter kirby --dry-run
python3 tools/sequences/sync_sequences.py --direction switch-to-repo --target switch2 --fighter kirby --confirm
```

Omit `--fighter` for the configuration folder. Transfers overwrite selected files,
not unselected fighters. A central configuration transfer replaces all of
`configs.toml` together: `[settings]`, `[menu]` and templates. It does not merge
menu preferences or offer a separate `--include-menu` flag. Fighter-only transfers
leave the central file untouched. Source and destination are rechecked
after preview. Every existing selected configuration file is backed up and
verified before the first configuration overwrite. Plugin failures prevent
optional sync; config failures do not undo an already verified plugin.

Workbench Ship follows the plugin-only path. Edit & transfer provides explicit
folder/fighter previews and confirmations. For the fighter editor, select an
individual `fighters/<name>.toml`; the legacy combined live editor is disabled.
Neither `config.txt`, `sequences.txt`, nor `sequences.upload.txt` is transferred.

Validate the current TOML documents before syncing:

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
```

Old `config.toml`, `config.txt` and `menu.json` are not read, transferred or
automatically migrated. Author the current sections directly; do not rename an
old document and expect its old section layout to be accepted.

Explicit configuration validation, imports, transfers and edited drafts invoke
the existing offline Rust host validator with frozen TOML bytes. It checks the
exact runtime parser and catalog semantics (actions, names, tuning keys and limits)
before any configuration overwrite. This may compile the host validator; it never
builds the Switch plugin. Mod-only builds/uploads do not invoke it.

Import previews enumerate newly created, changed and removed TOML files; applying
an import backs up old sources, rechecks them and verifies independent outputs.
Keep the original export for legacy-parser regression tests, never deployment.
