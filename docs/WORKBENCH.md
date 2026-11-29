# Interactive build and sequence workbench

From the project directory, run:

```sh
python3 tools/workbench.py
```

This opens a responsive dashboard served only on your computer, using Python's
standard library. Keep the terminal open; **Close** stops the launcher and its
managed telemetry receiver. No build/upload or FTP connection happens merely by
opening it. In **Connections**, explicitly start telemetry reception when needed;
this may compile its **host** viewer with the existing offline Cargo cache. All
original helper commands still work independently. Training LAN connects only on
explicit request to the separately activated Diagnostic server. Starting the
computer receiver never activates the Switch stream.

Ten icon-labelled pages are available in the compact left sidebar (a horizontally
scrollable navigation strip on narrow screens). **Sidebar** hides or restores navigation;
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

The GUI does not start the receiver automatically. In **Connections**, choose
**Start telemetry receiver**, wait for readiness, enter the Diagnostic Switch's
current private IPv4 and telemetry UDP port (default 4243), then choose
**Subscribe explicitly**. No pairing file or manual key is required. First startup
may compile the host example using offline Cargo; missing dependencies are
reported, not downloaded. **Training telemetry** reports receiver status and links
to setup rather than duplicating connection controls. **Open full dashboard**
opens the same token-protected Workbench dashboard in another window, with setup
still linked to **Connections**. Closing Workbench stops its owned receiver; it
does not toggle the Switch mode. The terminal UI likewise puts FTP, editor/logs
and telemetry setup together under **Connections**.

Explicitly enable **Send live telemetry** in Diagnostic Training → Network each
session. No FTP/build-ready checkbox is needed. Computer connection, Receive
config edits and Send live telemetry are independent permissions. FTP transfers
use TCP; Training editor/logs and telemetry use UDP. Desktop tooling requires
numeric RFC1918 IPv4 destinations and checks for a direct physical LAN route
before sending traffic, rejecting gateways and VPN interfaces when detected.
These checks are not an absolute isolation guarantee against bridging,
transparent tunnels or route changes. The independently launched standalone
Rust viewer does not perform the desktop route checks. Traffic is **not
authenticated or encrypted by default**; use a trusted private LAN and never
forward router ports. Embedded and full Workbench views use token-protected
same-origin routes; the standalone receiver retains localhost Host/Origin
protections. Neither view can send gameplay commands.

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

Workbench appends two independent newline-delimited JSON text archives (never truncates
on launch), ignored by Git:

- `tools/logs/telemetry.txt`: every datagram from the explicitly selected telemetry
  endpoint after subscription, including invalid/reordered packets, exact `wire_hex`,
  receive wall-clock timestamp, and decoded IDs/field words when valid. Recording occurs
  in the Rust receiver, not browser snapshot polling. Standalone receiver capture can be
  enabled with `KIRBY_TELEMETRY_CAPTURE=/absolute/path/telemetry.txt`.
- `tools/logs/diagnostic.txt`: validated native event batches, source, receive UTC timestamp,
  connection generation, cursor/restart and native dropped counters. A server-side worker
  drains the native ring about every 100 ms while explicitly connected, independently of
  selected pages, filters or frozen displays. CLI log reads append through the same client.

Each completed record is appended and synced before continuing (Diagnostic cursor advances
only after a successful sync). New files use owner-only permissions. Capture failures stop
telemetry or disconnect Diagnostic and surface an error rather than silently dropping data.
Already synced records survive abrupt process termination; a crash during a write can leave
an incomplete final JSON line. Filesystem/hardware failures cannot be guaranteed away.
Native queue loss, packets never delivered to the computer, and observations before connection
cannot be recovered. Per-packet syncing prioritizes durability and can reduce throughput;
watch the stream counters. Archives grow until you manage them manually; no automatic rotation
or deletion occurs. Raw panes read bounded 256 KiB tails while archives retain earlier records.
Do not share captures casually: they contain game activity and private device addresses.

See [Training monitor](TRAINING_MONITOR.md) for measurement interpretation.

## Choose the workflow before pressing a button

This is host tooling, not a Rust gameplay module. Opening the GUI does not build
or connect, but explicit reads of Switch files do contact FTP; previews can also
run the host Rust sequence parser. `--dry-run` means no FTP only where the exact
helper promises it. For the beginner runtime/tutorial use
`crates/kirby_assist_core/docs/DEVELOPER_GUIDE.md` and [Development](DEVELOPMENT.md).

| Workflow | Configuration authority | Writes / limit |
| --- | --- | --- |
| Build only | Current repository split sources | Version/build outputs; no guided upload |
| Guided Ship / Upload built | Validated Silent active snapshot | Imports repository sources and replaces selected active Switch files |
| Direct `upload_switch.py` default | Current repository sources | Stages inactive `sequences.upload.txt` alongside release payload |
| Transfer whole file | Explicit reviewed source | Replaces all destination recipes/settings |
| Transfer one fighter | Explicit reviewed source fighter | Preserves other fighters; destination merge requires existing file |
| Verify installed | Expected selected payload | Reads remote bytes; not a gameplay or compatibility test |

Do not mix these workflows assuming all uploads preserve active settings. Keep
Smash closed for device writes and review both configuration scope and binary
variant. A docs-only task must not launch any of these operations.

## Quick build and upload

1. On **Ship**, enter the version or click **+1** to increase its last
   number. Select **Both switches** (default), **Silent only**, or **Diagnostic only**.
2. Close Smash and open FTP on the selected Switches. Check the ready box once
   for this GUI session.
3. Click **Build + Upload**, or press Enter in the version field. It updates
   `[package].version`, temporarily stages the validated Silent configuration for
   the build/preflight, then imports that configuration into split sources and
   uploads selected variants with active sequence replacement. A failed build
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
and validate Silent's active file as the authoritative configuration, stage that
snapshot during build/upload preflight, then import it into repository split
sources and replace active files on the chosen targets. Silent must be reachable
for that guided synchronization even if only Diagnostic is selected. This differs
from the direct upload helper's default inactive staging. **History** retains logs and the last verified
upload for each Switch. Verified deployment requires an exact completion receipt
whose count and read-back paths match the planned SHA-256 manifest; a completion
marker alone is not proof of upload. A partial upload is reported as a failure with individual
target results; the other Switch is still attempted.

## Training LAN editor and live Diagnostic logs

Diagnostic builds provide the editor/status/log service on **UDP 4242** and
read-only telemetry on **UDP 4243**. Silent builds provide only two NETWORK actions:
**Send saved fighter configs to computer** and **Receive fighter configs from computer**,
both using UDP 4242. Press Send, connect explicitly in Workbench, and load the saved
file. Edit/validate/preview locally; then press Receive in-game immediately before
confirming Save on the computer. Receive can start without enabling Send first.
Each action closes after one config response (with a 500 ms completion-ack retry
window) or a ten-second safety timeout, including incomplete/malformed traffic.
The status handshake is retained solely for editor compatibility, never extends
the timeout, and exposes no telemetry port. Network log access and UDP 4243/4244
are absent from silent builds. Keep the Training editor open and local drafts clean;
closing it, leaving Training, or losing fresh observations stops transfer.

The steps below describe the persistent **diagnostic** connection. There is no Switch TCP/HTTP listener,
transport selector, fallback, DNS, proxy, discovery, or automatic reconnect.
The browser Workbench and local telemetry viewer still use loopback HTTP;
HTTP-style request/response framing inside UDP is not a TCP service.

1. Use the Switch's current numeric RFC1918 IPv4 address on a trusted LAN.
   No SD pairing/setup file or manual key is required. Guest Wi-Fi/client
   isolation or firewall rules can block UDP 4242/4243. Private addressing is
   not authentication, encryption, or proof of internet isolation. Switch replies
   and telemetry use IPv4 TTL 1: ordinary IP routers cannot forward them beyond
   the local link. Tunnels, bridging, and other software traffic still require
   network-level isolation; this is not a guarantee about all Switch traffic.
2. In the diagnostic build, enter Training, open the Kirby Assist menu with Minus,
   select the **NETWORK** category, and enable **Workbench connection / logs
   (UDP 4242)**. All Switch connection controls live in that category, not in
   fighter tuning or button settings. Finish/discard local unsaved drafts first.
   **Allow computer to save config edits** is separate optional write permission;
   leave it OFF for status, sequence reads, and live logs.
   STARTING means worker/network initialization is in progress; LISTENING means
   the UDP socket is ready. If activation stops, inspect the retained status
   and reactivate manually. Leaving Training revokes permission. Network/SD
   work stays off controller/render callbacks; OS socket initialization cannot
   be forcibly cancelled, so authorization is checked again before requests.
3. Open Training LAN, enter the Switch address and UDP port 4242, and connect
   explicitly. Workbench saves only host/port. Legacy HTTP transport requests
   are rejected rather than silently routed through another transport.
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

UDP uses bounded 1024-byte chunks, same-ID fragment retries, and complete-response
validation. Status/log reads have a two-second total deadline; full-file reads
and saves allow ten seconds. Disconnect cancels pending fragment retries and
invalidates delayed results. Sequence files are at most 512 KiB, status/save
replies below 8 KiB, and logs at most 64 KiB / 64 entries. An unfinished transfer
or unconfirmed download holds its slot for at most 12 seconds; another client
cannot evict its reply. The updated client retries an acknowledged completion notice after
validating the entire framed response. Use matching updated app/game versions:
older clients lack completion notices and older servers lack completion ACKs.
Lost completion acknowledgments disconnect safely; reconnect and reload manually,
without resubmitting saves.
Completed request IDs are retained throughout activation, up to 4096 requests;
at capacity the service stops and requires explicit reactivation instead of
forgetting IDs and risking duplicate saves. This is bounded replay protection,
not authenticated networking. Use a trusted isolated LAN.

Backend loopback Host/Origin/session-token protections remain intact. State
polling uses a separate lock and is not held during Switch I/O. Host regression
tests do not certify Switch networking or guarantee absence of hardware crashes.

Logs poll while explicitly connected and not paused, including startup/errors.
**Clear view** is local only; **Pause polling** stops log reads, not gameplay.
The text filter and log renderer use plain text, never peer-supplied HTML. The
browser view keeps at most 512 entries / 128 KiB. **Native live-ring loss
(overwrites/truncation)** counts loss in the bounded native live ring, not the
source queues. Source queue losses appear as separate event lines. A lower valid native cursor indicates a server
restart; Workbench resets its view/cursor and accepts the sorted retained batch.
An **event** means an assist decision/request;
**mapper delivery** means controller input reached the mapper, not that the game
accepted a move. **Game confirmation** needs a later observed state. Missing
observations or dropped/gapped queue entries cannot prove success or failure.

`python3 tools/workbench.py --cli` also offers **Training LAN editor / live logs**:
explicit connect, read a complete file to a new computer file, preview/save that
edited file, read one new log batch, and disconnect. No secret command-line
argument is used; the terminal asks privately. No automatic writes or retries.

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

The same flow is item 5 in `--cli`, which opens `$VISUAL`/`$EDITOR` on a scratch
copy (or waits while you edit it) and asks for `SAVE` after showing the diff.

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
deletions.

Fighters present in `fighters/` but absent from the combined file are deleted,
so the sources always match the file you split. Every replaced file is copied
to `.mod-workbench/source-breakdowns/<timestamp>/` first, and the sources are
re-assembled and compared against the imported bytes afterwards; a mismatch
rolls the whole import back.

The same flow is **Break down a combined file into fighter sources** in `--cli`,
which prints the summary and asks for `BREAKDOWN`. The standalone helper also
previews without writing:

```sh
python3 tools/sequence_sources.py --import-file /path/to/downloaded.txt --dry-run
python3 tools/sequence_sources.py --import-file /path/to/downloaded.txt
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
Helpers that need interactive terminal input can still be used through the
original terminal interface:

```sh
python3 tools/workbench.py --cli
```

Only one operation runs at a time. Build/upload output streams into the window
and the existing journal. Closing the launcher waits for an active operation to
finish rather than interrupting a transfer. `--gui` explicitly selects the GUI;
`--history` remains a read-only terminal command.

## Terminal operations (`--cli`)

- **Build** selects silent, diagnostic or both and delegates to the existing
  build helper. It requires `BUILD` confirmation and does not upload.
- **Upload a built release** previews the existing uploader plan for each chosen
  Switch. Type `UPLOAD` only with Smash fully closed and FTP open. Each target
  has a separate result, so one failure cannot be mistaken for success on both.
- **Ship: build, then review/upload** offers upload only after a successful build.
- **Validate** runs the existing sequences validator against your selected file.
- **Edit one fighter's sequences** reads a chosen file once, opens that fighter's
  sections in `$VISUAL`/`$EDITOR`, shows a diff and asks for `SAVE` before writing.
- **Break down a combined file into fighter sources** splits one `sequences.txt`
  into `fighters/*.txt`, prints the per-file summary and asks for `BREAKDOWN`.
- **Transfer / replace sequences** copies one fighter or a whole file between computer,
  silent and diagnostic endpoints in either direction.
- **Verify installed release** uses the existing read-only verification command.
- **History** shows recent runs, logs and the last verified guided upload per
  Switch. **Original helpers** exposes their existing advanced arguments.

Preferences remember the local sequences path, edited file/fighter, FTP ports,
cargo cache and last successfully built version. Enter keeps a displayed default;
`-` clears the custom cargo cache. The workbench's default file is the assembled bundle at
`deployment/ultimate/kirby_assist/assembled/sequences.txt`; source-aware helpers
resolve it through the split sources. Defaults select silent `192.168.1.106`
and diagnostic `192.168.1.142`, with FTP port `5000`. Saved GUI preferences can
change addresses/ports; the current code validates distinct IPv4 routes.
Do not treat those local defaults as verified reachable devices.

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
The standalone `sync_sequences.py` helper also caps destination snapshots and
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
verification. During Silent synchronization, repository sources are backed up and
staged for preflight, with restoration around that temporary stage. Failed guided
uploads may attempt repository rollback when Silent was not successfully updated;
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

See [build variants](BUILD_VARIANTS.md) for package contents and existing direct
build/upload commands. Original helper confirmations and validation remain in
place. The workbench does not deploy unrelated plugin patches automatically.

## Direct sequence upload helper

The standalone helper also offers both destinations:

```sh
python3 tools/upload_sequences.py --upload
python3 tools/upload_sequences.py --replace --smash-closed
```

The first stages `sequences.upload.txt`, preserving the active file. The second
backs up and replaces the whole active file using the shared transfer/recovery
path; close Smash on both Switches first. Add `--file PATH` to select a source or
`--dry-run` to preview without connecting. No flag keeps the original staged-copy
behavior. Guided Workbench transfers still provide endpoint/fighter selection and
history; direct helper uploads do not create Workbench shipped-release records.
