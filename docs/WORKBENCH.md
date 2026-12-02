# Interactive build and sequence workbench

From the project directory, run:

```sh
python3 tools/workbench.py
```

This opens a responsive dashboard served only on your computer, using Python's
standard library. Keep the terminal open; **Close** stops the launcher and its
bundled broker, flushing capture output. No build/upload, FTP connection or UDP
subscription happens merely by opening it. In **Connections**, explicitly start
a telemetry view/capture, then connect the Switch when needed. No external broker,
Node service or host Cargo build is required for telemetry. Standalone helper
commands remain available. Training LAN connects only on explicit request through
the bundled broker and Training edit permissions.
Starting a telemetry view does not grant write permission.

For browser checks without device traffic:

```sh
python3 tools/workbench.py --web --offline-smoke
```

The server blocks operations, helpers and
all device connections; only read-only views, local telemetry capture lifecycle
and Close remain available. The amber banner identifies this mode. Use a fresh
`--state-dir` and `KIRBY_ASSIST_LOG_DIR` to keep test state separate from normal
operation history and captures.

Four sections—Home, Live monitor, Edit & transfer, and Build & releases—organize
the tools in the compact sidebar, with page tabs inside each workflow. **Sidebar** hides or restores navigation;
its state and the last page are remembered locally. Neutral charcoal surfaces, smaller
controls and tighter spacing leave more room for observations:

- **Build & upload** — Set the version and build/upload to either or both Switches.
- **Fighter editor** — Change one fighter's sections with a diff preview.
- **Training telemetry** — Inspect read-only feature and observation cards, filters,
  charts and exact field references, without tables.
- **Connections** — The definitive setup location for FTP destinations, the
  Training editor/logs endpoint and optional in-memory token, and telemetry
  receiver start/stop and explicit subscription. Other pages link here.
- **Config edits & game logs** — Complete-file editor and bounded live logs;
  connection setup links to **Connections**.
- **Raw stream monitor** — Independent telemetry and Diagnostic text panes with
  include/exclude filters, wrap, follow, freeze, clear, copy and export. Expand either
  pane or use **Separate window** to open each stream in its own browser window.
- **Split source files** — Split a combined `sequences.txt` into `fighters/*.txt`.
- **Transfer sequences** — Copy a whole file or one fighter between computer and Switches.
- **Deployment history** — Outcome totals, recent-operation charts, searchable run
  timeline and saved logs. Each bar represents one operation, not its duration.
- **Advanced helpers** — Run the original scripts with their own arguments.

The header shows the current `Cargo.toml` version. **Build & upload** shows the
last verified upload for each Switch. The output console appears below operation
pages; **Training telemetry** uses that space for its embedded dashboard.

### Compact logs and local UI assets

The resizable operation console uses compact monospace lines. **Filter** narrows
visible lines without changing stored output; **Freeze** keeps the display stable
while operations continue and **Resume** shows the newest output. **Wrap** toggles
line wrapping, and **Follow** tracks the bottom until you scroll up. **Copy visible**,
**Copy selection** and **Export** copy/download plain text without decorative markup.
Selecting text outside the selected log is not copied by **Copy selection**.
Diagnostic live logs offer the same copy/export, wrapping and follow controls.
**Freeze display** stops visible updates, not the server-side log drain or disk capture.
History logs stay visible until a new operation starts or **Return to current log**
is pressed. Filters apply to exports and copies; they do not delete stored logs.

Lucide icons and Chart.js are bundled locally in `tools/workbench_ui/vendor/`;
no CDN, remote fonts or images are requested. The workspace emblem is an original
inline SVG. Python remains standard-library-only and launching needs no npm step.
To reproduce the bundled libraries or run the focused DOM regressions:

```sh
npm ci --prefix tools/workbench_ui --ignore-scripts
npm run bundle --prefix tools/workbench_ui
npm test --prefix tools/workbench_ui
python3 -m unittest discover -s tools -p test_workbench_gui.py
```

The lockfile pins library versions and bundled license files accompany the assets.
Asset routes are allowlisted and retain localhost Host/Origin checks; API requests
still require the session token. Telemetry remains self-contained for standalone use.

## Read-only Training telemetry dashboard

Start Workbench from the repository root:

```sh
python3 tools/workbench.py
```

In **Connections**, choose **Start telemetry + capture** to open the bundled
viewer and capture writer without sending network traffic. Enter the Switch's
private IPv4 with port **4244**, then choose **Connect Switch explicitly**.
Only Connect opens the shared **computer UDP 4245** socket and subscribes to the
Switch. Editor, logs and timing share this broker; they do not create competing
UDP receivers. Timing and log reception require an existing explicit connection
and never reconnect implicitly. No AutoSmash installation or external broker
URL is required.
Occupied-port errors are visible; existing services are never killed. Stop
competing clients yourself. **Stop** detaches the view without disconnecting;
**Disconnect all** stops the connection and flushes capture. Closing Workbench
also shuts down its owned broker.

ASMS heartbeats establish the shared peer lease. ASOBv2 supplies basic fighter
observations, ASCT context, ASLG native logs and optional ASDT typed diagnostic
fields. The detailed embedded viewer and terminal field/assist tables remain
available through the protected local bridge; absent ASDT fields stay unknown.
The old standalone Rust UDP receiver exits with migration instructions instead
of binding a competing socket. Editor access still requires explicit Training
permissions; observing heartbeats/logs never grants write access.

The bridge is loopback-only with exact Host/Origin and launch-capability checks,
fixed editor operations, bounded bodies and no arbitrary forwarding endpoint.
UDP remains unauthenticated and unencrypted: use only a trusted private LAN,
allow inbound computer UDP 4245, and never forward router ports. FTP release
transfers remain separate and require Smash closed. No view sends gameplay commands.

Object and publication-group selectors determine which observation is displayed.
The field search filters names, wire types and source labels, not collection on
the Switch. Schema reference works without live samples; available-only hides
missing values. Field references preserve exact raw words and explain sources.
Numeric and throughput charts retain bounded browser history, not a full packet
capture. Freeze stops display updates, not reception or freshness clocks; CSV
exports contain only visible rows. Staleness starts at 250 ms, and records expire
at one second. Publication timestamps and sequences are not game frames or
network latency. Sequence gaps and sender drops are separate diagnostics.

Object labels identify fighters versus other engine categories and retain kind/object IDs;
unknown fighter names are never guessed. **Active game flags** shows fresh true Boolean
observations across the selected object's groups. Missing/stale observations are not false.
Assist cards can be filtered by name or enabled/proposing state. Wire metadata and charts
are hidden by default and available through explicit toggles; exact values remain in the
field reference and exports.

### Durable incoming stream archives

Native ASLG logs have bounded broker retention (256 records; dashboard shows the
latest 128). Explicitly connected Workbench log capture still appends validated
batches to `tools/logs/diagnostic.txt`, syncing before advancing its cursor.
Sender drops and truncated records are reported; dropped UDP packets cannot be
recovered from this live tail. Existing archive readers remain available.

Starting a Workbench telemetry view enables the broker-owned append-only
`tools/logs/telemetry.txt` raw datagram archive. Records retain exact `wire_hex`,
receipt timestamp, source, ASMS/ASOB/ASCT/ASDT/ASLG family and decoded fields,
including malformed/reordered packets from the selected peer. The bounded writer
syncs completed batches and reports queue drops/write errors. Capture keeps
running when one view detaches, since other views share the broker; broker
shutdown flushes and closes it. Archives and importer formats remain compatible.

## Choose the workflow before pressing a button

This is host tooling, not a Rust gameplay module. Opening the GUI does not build
or connect, but explicit reads of Switch files do contact FTP; previews can also
run the host Rust sequence parser. `--dry-run` means no FTP only where the exact
helper promises it. For the beginner runtime/tutorial use
`crates/kirby_assist_core/docs/DEVELOPER_GUIDE.md` and [Development](DEVELOPMENT.md).

| Workflow | Configuration authority | Writes / limit |
| --- | --- | --- |
| Build only | Current repository split sources | Version/build outputs; no guided upload |
| Guided Ship / Upload built | Validated first-selected-device active snapshot | Imports repository sources and replaces selected active Switch files |
| Direct `upload_switch.py` default | Current repository sources | Stages inactive `sequences.upload.txt` alongside release payload |
| Transfer whole file | Explicit reviewed source | Replaces all destination recipes/settings |
| Transfer one fighter | Explicit reviewed source fighter | Preserves other fighters; destination merge requires existing file |
| Verify installed | Expected selected payload | Reads remote bytes; not a gameplay or compatibility test |

Do not mix these workflows assuming all uploads preserve active settings. Keep
Smash closed for device writes and review both configuration scope and binary
variant. A docs-only task must not launch any of these operations.

## Quick build and upload

1. On **Ship**, enter the version or click **+1** to increase its last
   number. Select **Both switches** (default), **Switch 1 only**, or **Switch 2 only**.
   Device routes `switch1` (.106) and `switch2` (.142) both use Standard; they are
   not build variants.
2. Close Smash and open FTP on the selected Switches. Check the ready box once
   for this GUI session.
3. Click **Build + Upload**, or press Enter in the version field. It updates
   `[package].version`, temporarily stages the validated first-selected-device configuration for
   the build/preflight, then imports that configuration into split sources and
   uploads Standard to selected devices with active sequence replacement. A failed build
   prevents the guided upload stage; staging restoration is a separate local step.

The tool's historical default Cargo home is
`/private/tmp/kirby-assist-build-cargo`; before running it under a workflow that
forbids temporary-directory writes, change **Build & connection settings** to an
approved project-local cache such as `.cargo-home`. This documentation update
does not run the tool or alter its default. The same panel controls FTP ports. Settings are
remembered. **Build only**, **Upload built** and **Verify installed**
are available without the terminal prompt sequence. Upload/verify actions use
the entered built version without changing the source version. A source version
selected before a failed build stays selected for retry; it is not marked shipped.

**Guided Ship and Upload built replace active `sequences.txt`.** They first read
and validate the first selected device's active file as the authoritative
configuration, stage that snapshot during build/upload preflight, then import it
into repository split sources and replace active files on the chosen targets.
Selecting only Switch 2 reads Switch 2 and does not contact Switch 1. With both
devices selected, Switch 1 supplies the source snapshot. This differs
from the direct upload helper's default inactive staging. **History** retains logs and the last verified
upload for each Switch. Verified deployment requires an exact completion receipt
whose count and read-back paths match the planned SHA-256 manifest; a completion
marker alone is not proof of upload. A partial upload is reported as a failure with individual
target results; the other Switch is still attempted.

## Shared heartbeat timing

Connections and CLI timing actions now observe ASMS acknowledgments from the
same broker socket, not KART probes on a second port. The action selects a
60–1000 Hz shared heartbeat rate and shows bounded RTT percentiles, jitter,
throughput and observed sequence gaps. This changes the shared stream rate;
stopping a timing view does not stop the broker. RTT includes both network
directions and scheduling, not one-way latency or game input delivery.
Sequence gaps are not proven permanent packet loss.

## Training LAN editor and live Diagnostic logs

All builds use the same broker connection: Switch **UDP 4244** ↔ computer
**UDP 4245**. ASRQ carries the existing bounded HTTP-style status/load/save
payloads through the established heartbeat peer, not a Switch TCP listener.
No old KALE 4242 or KATM 4243 listener/client is retained.

1. Start Workbench and its bundled telemetry view as described above.
2. In Training, explicitly enable the NETWORK send/read or receive/write action
   appropriate to the installed build. Write permission, open editor, matching
   loaded revision and exact local preview/confirmation remain mandatory.
   Leaving Training or revoking permission cancels pending edits.
3. Open Training LAN, enter the same private Switch IPv4 and port **4244**, then
   connect explicitly. Only host/port preferences persist; optional token stays
   in memory. An active broker targeting another Switch rejects the connection:
   disconnect the current peer before explicitly connecting a different Switch.
4. Load the complete file, preserve unknown/unrelated sections, edit fighter
   recipes or tuning, then validate and preview. Universal settings and
   templates are startup contracts and cannot be changed through live saves.
   Saving requires the Training editor open, the loaded revision, and explicit
   confirmation of the exact validated text. Rejected/stale saves disconnect.
5. Save acknowledgment confirms the recoverable disk transaction and catalog
   reload, not gameplay success. Pending native input cancellation/menu reset
   occurs on the next mapper update. Load again before another edit. If any
   acknowledgment is lost, disk may have changed: reconnect and reload manually,
   never automatically resubmit a save.

ASRQ uses bounded 1024-byte stop/wait chunks, same-transaction retries at
150 ms, and Switch heartbeat session identity. Request IDs increase monotonically;
completed IDs have a bounded replay cache and high-water protection. One editor
transaction runs at a time; replies expire within 12 seconds. Status/load/save
allow a bounded 12-second client budget. Sequence files remain at most 512 KiB.
A response proves the final upload arrived even if its ACK was lost; duplicated
response chunks are acknowledged without reexecuting the edit. If a save result
is lost or invalid, disconnect and reload manually—never resubmit automatically.

## Editing one fighter

**Edit fighter** changes a single fighter's recipes and settings without copying
whole files. Choose the file — the repository source, or a Switch active/staged
file — and click **Read file**. That one read becomes the snapshot every later
step compares against; the fighter list is filled from it.

Pick a fighter, click **Open fighter**, and its sections appear in the text box.
**Preview changes** validates the result with the current parser and shows a
unified diff of only that fighter. **Save fighter…** then writes it. Other
fighters and `[universal.settings]` are preserved and checked independently; an
edit that would alter another fighter is rejected before any write.

Editing the repository `sequences.txt` writes back through the split sources, so
the edit itself lands only in `fighters/<fighter>.txt`. As with any source
import, a few other fighter files can pick up trailing-blank-line normalization;
recipe content and section order are unchanged. Clearing the text box entirely
deletes that fighter from the file. **Revert edits** restores the loaded text
and drops any pending preview. Changing the file, fighter or text invalidates
a preview.

A local repository edit does not need the ready checkbox. A Switch destination
still requires Smash closed, FTP open and the ready box on **Ship**.
Saving keeps a recovery backup and verifies the written bytes, and `fighter-load`,
`fighter-preview` and `fighter-save` are recorded in History.


## Breaking a combined file into fighter sources

**Break down** splits one combined `sequences.txt` into the individual
`fighters/<fighter>.txt` files the build assembles from. Use it after
downloading Training edits from a Switch, or to import any new sequence file
into the repository sources.

Choose the combined file (a Switch active/staged file or a file on this
computer), confirm the repository universal source to write beside, then click
**Preview split**. The preview lists each fighter file as new, replaced,
deleted or unchanged, with its section count — nothing is written yet.
**Write source files…** then applies it after a confirmation that names the
deletions. Any source content or fighter-file membership change after preview
cancels the import; preview again rather than overwriting newer local edits.

Fighters present in `fighters/` but absent from the combined file are deleted,
so the sources always match the file you split. Every replaced file is copied
to `.mod-workbench/source-breakdowns/<timestamp>/` first, and the sources are
re-assembled and compared against the imported bytes afterwards; a mismatch
rolls the whole import back.

The standalone helper also previews without writing:

```sh
python3 tools/sequences/sequence_sources.py --import-file /path/to/downloaded.txt --dry-run
python3 tools/sequences/sequence_sources.py --import-file /path/to/downloaded.txt
```

On **Transfer**, choose source and destination, optionally enter a fighter ID,
then **Preview transfer**. **Confirm replacement…** shows the actual destination
and scope before replacing anything. Changing a transfer field invalidates that
preview. Whole-file replacement overwrites every fighter; one-fighter transfer
replaces only that fighter's saved recipes/settings. Validation, backups,
concurrent-edit checks and readback verification use the existing transfer helper.

**Helpers** runs the original helper scripts with entered arguments; start with
`--help`. This is explicit command execution, not a harmless documentation link;
read the exact helper flags before authorizing builds or transfers. Switch writes require the ready checkbox, and sequence writes also
require confirmation. `sequence_sources.py` is available here for assembling and
checking the split sources; its `--import-file` rewrites the repository fighter
files, so it is confirmed like other sequence writes while `--check` is not.
Interactive terminal interfaces have been removed; use the web controls or
noninteractive standalone helper commands.

Only one operation runs at a time. Build/upload output streams into the window
and the existing journal. Closing the launcher waits for an active operation to
finish rather than interrupting a transfer. `--gui` explicitly selects the GUI;
`--history` remains a read-only terminal command.

## Tool organization

- `tools/workbench.py`: browser launcher.
- `tools/workbench_app/`: web backend, operation history and log/transport adapters.
- `tools/release/`: Switch mod build and upload helpers.
- `tools/sequences/`: fighter editor, validation, source assembly and transfer helpers.
- `tools/maintenance/`: standalone reference, documentation and safety tools.
- `tools/workbench_ui/`: browser assets and frontend dependencies.
- `tools/tests/`: all Python and JavaScript tool tests, grouped by feature.

Run Python tests with `.venv/bin/python -m pytest tools/tests` and frontend tests
with `npm --prefix tools/workbench_ui test`. Build/upload commands now use their
feature-folder paths; `tools/workbench.py` remains unchanged as the public launcher.

## Sequence transfers

The repository's `deployment/ultimate/kirby_assist/sequences.txt` is the universal
source beside `fighters/*.txt`. Reading that path assembles all fighters; writing
a downloaded combined file to it imports the individual sources with backups and
readback verification. Build/upload/validation commands use current sources,
not an older generated bundle. See [source layout and named templates](SEQUENCE_FILES.md).

To replace the active Switch file, choose **Transfer / replace sequences → FROM
Local computer file → TO the Switch → ACTIVE sequences.txt → Whole file**.
Review the preview, then type `TRANSFER`. This replaces every active recipe and
saved fighter setting; choose **One fighter** to preserve the other fighters.

Choose FROM, TO, then one fighter or the whole file. A fighter transfer replaces
all that fighter's recipes and saved settings while preserving other fighters.
Use the fighter ID from your section headers. The destination must already exist
for a fighter merge; a whole-file transfer can create a file.

Switch endpoints offer **active `sequences.txt`** and **staged
`sequences.upload.txt`**. Staged files do not become active automatically.
Validation uses the current source parser; it does not prove compatibility with
an older installed plugin.

Review the destination and result hash before typing `TRANSFER`. Close Smash on
involved Switches first so in-game saves cannot race the transfer. The workbench
rechecks both files, makes local recovery snapshots and verifies destination
bytes after writing. Existing remote destinations also receive a verified
`.workbench.bak` before replacement. A failed remote replacement attempts to
restore the original; inspect the reported recovery path if restoration fails.
A failed first upload to a nonexistent destination can leave a partial file.
The standalone `sync_sequences.py` helper selects its source with
`--from switch1|switch2` (default `switch2`), independently of the Standard build.
It retains `--fighter`, `--interactive`, `--port` and `--dry-run`, and caps destination snapshots and
concurrency rechecks at 512 KiB, and stops read-back verification immediately
if the remote file exceeds the expected result length.

## History and recovery

Local state lives in `.mod-workbench/`:

- `history.jsonl`: operation status, version, target, hashes and results.
- `logs/`: original helper output, including failures.
- `artifacts/`: content-addressed copies of build/upload payloads.
- `sequence-backups/`: source, prior destination and proposed transfer bytes.
- `fighter-edits/`: validated single-fighter results and their recovery backups.
- `source-breakdowns/`: the fighter sources replaced by each breakdown import.
- Preferences and a lock preventing concurrent workbenches using this directory.

Guided uploads are marked shipped only after the original uploader reports full
verification. During source-device synchronization, repository sources are backed up and
staged for preflight, with restoration around that temporary stage. Failed guided
uploads may attempt repository rollback when the source device was not successfully updated;
inspect the reported per-target and rollback outcomes. These steps are not an
atomic transaction across the repository and two consoles. Actual payload hashes are retained from its output. Hash equality proves byte
identity for that payload/readback, not native input acceptance, compatibility or
protection against later edits. Advanced
helper runs are logged but do not populate the guided last-shipped summary.
Manual commands run outside the workbench are not imported into history. A run
without a completion record has unknown status; verify before retrying writes.

History, artifacts and transfer backups are excluded from source release ZIPs.
Keep them for recovery; they can grow with new builds. To inspect history without
building or contacting FTP:

```sh
python3 tools/workbench.py --history
```

See [build and release](BUILD.md) for package contents and existing direct
build/upload commands. Original helper confirmations and validation remain in
place. The workbench does not deploy unrelated plugin patches automatically.

## Direct sequence upload helper

The standalone helper also offers both destinations:

```sh
python3 tools/sequences/upload_sequences.py --upload
python3 tools/sequences/upload_sequences.py --replace --smash-closed
```

The first stages `sequences.upload.txt`, preserving the active file. The second
backs up and replaces the whole active file using the shared transfer/recovery
path; close Smash on both Switches first. Add `--file PATH` to select a source or
`--dry-run` to preview without connecting. No flag keeps the original staged-copy
behavior. Guided Workbench transfers still provide endpoint/fighter selection and
history; direct helper uploads do not create Workbench shipped-release records.
