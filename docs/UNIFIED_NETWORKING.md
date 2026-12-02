# Unified Kirby Assist UDP networking

Kirby Assist owns one always-running UDP socket on the Switch. The Standard build includes it; runtime activation, not build selection, controls streams.

```text
Desktop broker :4245  -- heartbeat / reliable requests -->  Kirby Switch :4244
Desktop broker :4245  <-- observations / logs / responses -- Kirby Switch :4244
```

This replaces separate Switch editor/telemetry/echo listeners. FTP deployment is
still separate because it installs files while Smash is closed; local browser
HTTP remains the desktop UI/control channel, not another Switch transport.

## One owner on each device

Run **Kirby Assist or standalone AutoSmash**, never both as competing stream
plugins. Both use Switch 4244; both observe the same native command-query hook.
Kirby now publishes the AutoSmash-compatible observations through its existing
observer rather than installing a second observer hook.

On the computer, Workbench's bundled Python broker owns UDP 4245. Workbench
editing, telemetry, logs and timing share that broker. No external AutoSmash
service is required. Do not launch an old standalone UDP receiver or benchmark
alongside it. If binding fails, the error is reported without killing another
service or silently changing ports.

## Start the bundled desktop broker

From the repository root:

```sh
python3 tools/workbench.py
```

Opening Workbench does not open UDP or subscribe to a Switch. In Connections,
**Start telemetry + capture** opens the local viewer/capture; **Connect Switch
explicitly** opens computer UDP **4245** and subscribes to the entered private
Switch IPv4 on UDP **4244**. Timing and log reception require that connection
and cannot reconnect it implicitly. **Stop** detaches a view; **Disconnect all**
stops the shared connection and flushes capture. Closing Workbench also stops
its owned broker.

The old standalone Rust UDP viewer no longer opens a competing socket; it prints
migration guidance. Detailed views, timing, logs and reliable editor operations
use the bundled broker and protected loopback UI. Raw `wire_hex` archives remain available through the
broker-owned desktop capture path (`tools/logs/telemetry.txt`); no Switch SD log
files are created by this capture. Archive lines contain bounded `records` batches.
Each new record includes wall-clock `received_unix_us` for archive freshness and
monotonic `received_at` for local timing. Older monotonic-only captures remain
readable but cannot establish wall-clock freshness.

## Continuous diagnostics versus authorized edits

The stream starts with the plugin, independent of Training or menu visibility.
The desktop supplies a private IPv4 target and continuously sends its heartbeat.
The Switch learns that computer address and expires its peer lease after three
seconds without valid heartbeat data. It keeps listening and can recover without
opening a menu. Socket errors cause retry; suspension or shutdown cannot provide
uptime.

Remote configuration/sequence operations remain **explicitly authorized**:
Training must be fresh, the editor must be open when required, and local drafts
must be saved/discarded. Receiving permission remains separate from reading.
Closing the editor or leaving Training revokes edit authorization; it does not
stop observation or log streaming. A successful file operation still does not
prove cross-file/runtime atomicity; existing reload/save rules apply.

## Data and log behavior

- **ASMS:** AutoSmash-compatible heartbeat, sequence, example value and timestamp
  acknowledgements. Each packet is 64 bytes; acknowledgements measure round-trip
  time, not reliable delivery or one-way latency.
- **ASCT:** AutoSmash-compatible fresh game context or explicit unavailability.
- **ASOB:** AutoSmash-compatible copied fighter measurements. Each validated
  callback can copy its fighter's scalar observations, capped at one sample per
  fighter per 50 ms; the independent global 8 ms throttle limits heavier
  roster/detail collection, not scalar sampling of other fighters. Native
  pointers are never sent; stale observations are omitted.
- Extended diagnostic fields are optional typed snapshots, not arbitrary network
  commands. Values retain their existing diagnostic schema/meaning.
- Text recording remains independently controlled. There is no disconnected
  backlog: events produced without an active text subscription are omitted, and
  the next active subscription receives a `TEXT LOSS` count and event-time range.
  Session/toggle changes invalidate queued and in-flight reports.
- **ASLG v2 / ASLA v2:** complete UTF-8 reports up to 256 KiB are split into
  1024-byte chunks with a 56-byte header. One report is sent at a time, with each
  chunk retried every 100 ms for at most eight attempts until its matching ACK.
  The sender queue holds at most 16 reports / 512 KiB. Overflow, oversized reports,
  retry exhaustion and session invalidation are explicit unrecoverable losses.
  The receiver reassembles before decoding UTF-8 and suppresses duplicate delivery;
  incomplete reports expire after 1.5 seconds of inactivity. ACK means receiver
  RAM admission, not durable disk storage. Capture must be enabled separately;
  its overflow, disabled intervals and write failures are reported separately.
  Mod RAM/menu histories still have their own display/retention limits.
- **ASLG v1:** older best-effort, potentially truncated text remains readable by
  the updated desktop. Old receivers cannot ACK v2; update mod and desktop together.
- **ASDT v2:** the existing typed payload uses a dedicated raw sequence so other
  packet families cannot create false gaps. Raw delivery remains best-effort;
  sender discarded/failed samples and receiver provisional/confirmed gaps are
  distinct, overlapping observations, not a combined network-loss percentage.
  Legacy ASDT v1 stays readable with gap inference disabled.
- **ASRQ v1:** reliable editor transactions use a 28-byte header, Switch-session
  binding, monotonically increasing transaction IDs, and at most 1024-byte chunks.
  One transaction is active at a time; retries run at 150 ms and expire at 12
  seconds. A bounded 64-entry completion cache and replay high-water protection
  prevent completed requests from being executed again.
  Retrying a request must not execute a completed save twice.
  Packet/body limits, transaction timeout, session/generation checks and existing
  validation protect that path.

The desktop retains at most 2,048 stream identity/group replay watermarks.
At capacity it automatically evicts the least recently accepted identity, admitting
new or evicted identities only above their packet family's historical sequence
maximum. Retained identities keep their own ordering checks. Sender ASOB/ASDT
sequence numbers are globally comparable across objects/groups within a session.
Consequently, reordered first publications below that family cutoff are dropped
conservatively; later newer publications are admitted. Tracking resets only when
the connection/session closes or reconnects. Sequence-counter wrap is not treated
as a new epoch: reconnect explicitly rather than accepting wrapped old identities.

Game callbacks only copy observations or attempt bounded queue publication.
Rendering never waits for network I/O. File parsing/writes belong to the bounded
editor worker, not the socket pump. UDP may drop, reorder, or duplicate snapshots;
log drop counts and observed gaps must not be confused with confirmed link loss.

## Local-network scope and safety

Peers must be private IPv4; fixed ports and a one-hop outgoing TTL constrain normal
LAN traffic. This is not encryption or cryptographic authentication, and does not
prove invisibility to console software or Nintendo telemetry. Use a trusted local
network. It is not an online-safe or ban-prevention guarantee.

The desktop dashboard uses loopback HTTP and explicit mutation controls. Build and
upload remain separate user actions; merely starting telemetry performs neither.

## Validation boundary

Host regressions should cover all-build stream startup/publication, protocol
compatibility, malformed/session/peer rejection, bounded log queues, reliable
transfer retry/duplicate suppression, permission revocation during writes, and
preserved desktop edit/load/save features. Console ABI, hook chaining, renderer
compatibility, real LAN throughput and FTP deployment still require device tests.
No Switch NRO build or deployment is performed as part of this source refactor.
