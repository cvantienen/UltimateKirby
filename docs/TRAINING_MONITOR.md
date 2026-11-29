# Training handoff and honest monitoring

This guide covers supported controller handoff and how to interpret diagnostics.
It is not a record of one console's crash, installed host hash or a promised GPU
fix. No monitor, overclock preset, renderer patch or Switch upload is installed
by a documentation update.

## Menu versus Training passthrough

Use [Controls](CONTROLS.md) for current navigation. Minus opens the ledge home or
closes a page. Actual Training match entry starts hidden; non-Training lightweight
selection/navigation is different and does not expose editing/save/test tools.
Do not assume hidden X/Y always mean an assisted hop/finisher: selected saved
bindings determine their behavior.

Recognized Training Modpack save/load shortcuts hand physical input through
while held and resume on release. Sticky menu/recording shortcuts retain the
handoff until you finish that external interaction and make a fresh Minus press.
Standard ZL+Up/Down save/load is not a claim that arbitrary custom shortcuts are
recognized. Keep monitor and Training shortcuts distinct from assist bindings.
An OS overlay capturing input can prevent the game from receiving it at all;
this mapper cannot restore events never delivered to Smash.

On entering passthrough, `src/live/training.rs::enter_passthrough` cancels pending
assist output once, then maintains controller association/timestamps while the
handoff continues. `finish_passthrough` resumes saved state for ordinary release
or requests the menu after modal handoff. It does not rearm every consumed button
recipe or force a paused native move. Global/mode/fighter selection still applies.

## Enable diagnostic observation, not a physics experiment

Silent and diagnostic builds share input-only behavior and Training RAM
logging/instrumentation. Silent networking is limited to manually activated,
time-bounded fighter-config transfers; both telemetry transports and remote log
access are diagnostic-only. Use the Performance gauge/diagnostic controls documented in
[Controls](CONTROLS.md) and [Settings reference](SETTINGS_REFERENCE.md).
There are no plugin SD/console diagnostic log files. RAM logs reset across
Training sessions; copy evidence before leaving. Buffered queues can drop
messages; a missing line is not proof the path did not execute.

A repeatable trial:

1. Fix stage, fighter, opponent, positions, damage and chosen recipe. Disable
   unrelated helpers and record that baseline selection.
2. Reproduce one feature's real trigger, then compare its OFF and ON runs. Merely
   standing idle does not exercise collision prediction or receipt delivery.
3. Keep menu/editing windows separate from gameplay. Change one range/delay/flag
   at a time and allow a fresh measurement window.
4. Compare request, mapped acknowledgment and actual native move observation.
   They are different events: neither a proposal nor mapping proves success.
5. Compare diagnostic instrumentation ON/OFF, then silent independently. Instrumentation
   has its own overhead and cannot certify unchanged whole-system performance.

## Diagnostic-only continuous stream

The diagnostic build additionally starts an independent read-only **UDP 4244**
listener when Smash loads. Silent builds exclude this feature. It does not use
Training permissions, remote-edit settings, or the Training telemetry queue.
A viewer sends `KATM SUBSCRIBE 1` to the Switch on port 4244 from its receiving
socket and renews at least once per second. Only one private IPv4 subscriber is
accepted; it expires after three seconds without renewal. No broadcast or data
transmission occurs without a subscriber. Replies use IPv4 TTL 1.

Packets use the unauthenticated `KATM` telemetry format. Callback-driven collection
has an **8 ms minimum interval** (at most 125 batches/second; actual callback timing
can be slower). This is not an engine-frame counter or guaranteed once-per-frame
capture. UDP work runs on its separate nonblocking worker with a 1 ms polling
sleep and at most 64 snapshot packets plus four log packets per iteration.
A preallocated 512-packet FIFO replaces the old 32-packet queue, which could not
hold a complete 16-fighter/32-projectile observation batch. Queue saturation,
producer contention and send/encoding failures increment the snapshot drop counter;
log drops remain separate. No retransmission or unbounded buffering is added.

The shared validated collector sends common object state, all eight attack-slot
groups (including inactive slots), fighter-specific guarded work/transition facts,
and discovered weapon/item state and geometry. Diagnostic fighter group **29** adds
previous motion frame, motion-ended/looped flags, next status, status-changing,
previous situation and kinetic type. Controller/mapped-input publications and
available assist policy/resolved feature details now reach UDP 4244 without
requiring the separate Training UDP 4243 subscription. Policy remains throttled
at 16 ms and resolved labels at 100 ms; those are copied existing evidence, not
new native probing. Unavailable fields remain null.

This does **not** expose every native field, arbitrary memory, every collision
event, or every weapon/item: discovery is bounded to existing validated roster
and attack callbacks. No new game hook or physics/input change is introduced.
Public [skyline-smash getter bindings](https://github.com/ultimate-research/skyline-smash/blob/d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435/src/cpp.rs)
verify the added scalar ABIs, not universal runtime safety. The inspected
[sv_information bindings](https://github.com/blu-dev/smash-rs/blob/ddacc5e19ccf8616783b6ad29265a99afd59e83b/src/app/sv_information.rs)
do not supply a verified global frame identity. Small existing packets avoid
large UDP fragmentation; [RFC 8085](https://www.rfc-editor.org/rfc/rfc8085.html#section-3.2)
still requires accounting for path limits and loss. Safe maximum throughput and
native ABI compatibility must be validated on-device. Rebuild the diagnostic
plugin and restart the updated Workbench receiver for group 29; an old receiver
rejects that group. In menus/loading or when
no validated fighter callback exists, a once-per-second empty heartbeat uses
object ID `4294967295` and kind `-1`; it is not a fighter observation. The
listener stays available outside Training, including battles, but online
compatibility and performance require device validation. No gameplay inputs or
native state changes are issued. UDP loss is possible and no zero-overhead
claim is made. Network-level isolation remains necessary for an absolute home
network boundary.

## Diagnostic UDP round-trip benchmark

Diagnostic builds also start an independent **UDP 4245** echo listener when the
plugin loads. It stays available outside Training and never invokes game APIs,
changes input, or accepts gameplay/config commands. Silent builds do not compile
this listener. Only explicitly started computer probes produce replies.

In browser Workbench, open **Connections → Diagnostic UDP round-trip benchmark**.
In terminal Workbench, open **Live monitor → Connection setup → Diagnostic UDP
round-trip benchmark**. The plain `--cli` menu also has a named UDP 4245 speed test.
Enter the Diagnostic Switch's numeric private IPv4, choose **60–1000 probes/sec**
(default 1000), and explicitly start. Stop ends probes and closes the client socket;
Workbench shutdown also stops it. Three seconds without valid replies stops the
client without reconnecting. Keep the computer and Switch on a trusted direct LAN;
no pairing, encryption, discovery, or router port forwarding is provided.

Fixed **32-byte** request/reply packets carry magic `KART`, version 1, request type
1/reply type 2, zero reserved bits, random session ID, sequence and echoed computer
monotonic timestamp. The Switch accepts one private IPv4 sender at a time (three
second inactivity lease), replies without amplification, caps replies at 200 per
100 ms and processes at most 64 requests per worker iteration. Nonblocking socket
I/O and a 1 ms worker sleep keep all benchmark work off game callbacks. Neither
side retries old probes or sends catch-up bursts.

The displays report sent/received/lost/pending counts, median/p95/p99/maximum RTT,
mean adjacent RTT difference (jitter), payload throughput and replies within
**16.67 ms**. RTT uses one computer clock and includes both network directions,
Switch worker scheduling and computer receive scheduling; it is not one-way delay
or snapshot-to-input-consumption time. Percentiles/jitter/frame percentage use the
most recent 4096 valid replies. Counts and throughput cover the current run; a
250 ms unanswered probe is classified lost, and pending probes are classified
unanswered on stop. OS scheduling may reduce the actual probe rate below the
selected rate. Under-frame timing and hardware safety require on-device testing.

## Read-only telemetry dashboard

Launching `python3 tools/workbench.py` starts the local telemetry receiver alongside
the browser workbench. Open **Training telemetry** in the sidebar to use the
embedded dashboard, or choose **Open full dashboard**. First startup can compile
the existing Rust host example using offline Cargo; opening it never builds or
uploads a Switch release. Receiver startup failures appear in the page. Closing
Workbench stops its receiver.

No SD pairing file or manual key is needed. Use **Connections** in Workbench to
select the Diagnostic Switch's home-LAN IPv4 and telemetry UDP port (4243).
On the Switch, open the Training menu's **NETWORK** category and explicitly enable
**Read-only telemetry listener (UDP 4243)**. ON means enabled even before a
subscriber connects; the status distinguishes STARTING, LISTENING, and STREAMING.
Receiver subscription does not activate the Switch mode. The stream is
unauthenticated and unencrypted by default: use only a trusted home LAN.
Training LAN editing and its config-write permission are not needed for telemetry.
Switch datagrams and viewer subscriptions use IPv4 TTL 1 to prevent ordinary
router forwarding. VPN/tunnel/bridge behavior and other Switch traffic still need
router/firewall isolation; private addresses alone cannot guarantee no internet egress.

- **Object** selects an observed battle-object ID, not a controller/player slot.
  Coverage is bounded; absence does not prove an object does not exist.
- **Publication group** selects object state, controller input, or attack slot
  0–7. Groups are separate publications, not an atomic whole-frame snapshot.
- **Field filter** searches names, wire types and source labels in displayed rows.
  It does not change what the Switch samples. **Available values only** hides
  missing values; unavailable is not zero.
- **Schema reference** shows the field catalog even without a live observation.
  Select a field for source/type interpretation and exact raw bits. Native numeric
  IDs are not guessed into names. Physical input precedes mapping; mapped input
  may include existing assistance and is not physical input.
- **Freeze values** freezes the displayed snapshot, not the receiver or game.
  Freshness still ages. Records are stale at 250 ms and expire at one second.
- Numeric charts retain at most 240 browser-observed points over 60 seconds;
  throughput charts retain at most 120. Browser polling can miss publications.
  Approximate graph numbers do not replace exact integer/bit strings in the table.
  **Clear charts** affects only browser history. **Export visible CSV** exports
  the current filtered rows, not all observations or chart history.
- `sample_us` measures sender publication microseconds since activation, and
  `sequence` orders all session publications. Neither is an engine-frame counter,
  synchronized clock, ping or end-to-end latency. Sequence gaps count unseen
  positions; sender drops report a separate queue/worker counter. Do not add them
  into a purported network-loss percentage.

## Centralized stream views

The web Workbench **Stream connection center** appears on Connections, telemetry,
game logs and raw-data pages. It identifies the last archived source endpoint,
receipt time, capture state and archive size together:

- **UDP 4242 — game event logs:** native event batches received through the
  Training computer connection. Connecting alone does not enable log capture.
- **UDP 4243 — Training KATM telemetry:** explicitly enabled in Training → Network.
- **UDP 4244 — continuous diagnostic KATM telemetry:** independent diagnostic
  listener. Choose its preset instead of 4243 when inspecting this stream.

Telemetry selects one endpoint at a time; event-log reception remains independent.
Presets change the destination port only; they never connect or activate a Switch
setting. The embedded dashboard also offers these two telemetry presets.

**Receiver ready** only means the local receiver is available. **Open · waiting /
stale** means capture is enabled without a recent archived receipt. **Closed /
paused · archive retained** means old data remains available, not that the Switch
listener is off. The connection center labels receipts within two seconds as
recent archive activity; detailed telemetry still uses its stricter 250 ms stale
and one-second expiry limits. The source label describes the last archived packet,
not proof that a newly selected endpoint has sent data. Workbench polling failures
replace connectivity badges with an unknown-state warning.

The terminal **Connections** and **Monitor** views share Connection, Event capture,
Receiver, Telemetry capture and Telemetry display indicators. Confirmed subscription
endpoints remain separate from archive **Source** and **Received timestamp**.
**Freeze display only** does not stop telemetry; thawing a frozen log immediately
shows buffered updates. Compact observation rows and a neighboring inspector keep
live values and explanations together, with existing local Kirby artwork.

Raw panes retain independent filters, freeze, clear, copy/export and expansion.
The web **Evidence view** switches between exact archive text and readable latest
records (at most 20): event batches expand into event text, telemetry JSON is
indented with exact values preserved. Copy/export always uses the visible view.
Their latest-record summaries identify object/group/sequence or event batch and
native ring drops without converting unknown IDs into invented names. Freeze,
clear and filters do not stop capture or erase archives. Exact hexadecimal words
are wire bits, not decoded decimal values; null is unavailable, not zero.
The telemetry view uses compact assist rows and a shared rate strip, with field
selection, exact-bit reference and charts kept alongside the observations.

## What measurements mean

- **Microseconds** measure sampled local elapsed time;1000 microseconds is1 ms.
  A nominal60 FPS frame is about16.67 ms shared with Smash and other components.
- Sampled hook/observation times may include nested/original game work. Inclusive
  rows overlap: adding percentages double-counts them.
- Draw-callback gaps include pauses/loading/missed callbacks; they are not a
  verified game FPS counter or simulation-frame clock.
- Retained recipe/menu payload estimates are not total process RAM or allocator
  overhead; growth is a clue, not proof of a heap leak.
- Queue depth/drops/flush time explain logging pressure, not network latency.
- A manually entered external-delay label labels a trial; it does not inject,
  read, learn or compensate Training/online delay.

## Labelled latency and workload trials

A diagnostic external-delay label records the delay chosen in another tool; it
never introduces delay or reads that tool's private configuration. Keep the same
stage, fighter, opponents, recipe and enabled helpers while comparing labelled
trials. Separate setup/menu windows from the repeated interaction, record both
successful and failed attempts, and preserve the corresponding diagnostic windows.
A fixed Training delay does not reproduce online jitter or complete system load.
Mapper acknowledgment may precede a separate queued-input hook, so it cannot
certify final engine consumption or measure network ping.

External CPU/GPU/temperature/fan displays are a separate system measurement.
Temperature stabilizes slowly and cannot attribute cost to one helper. A sampled
CPU-side mod timing cannot diagnose GPU command lifetime, clock stability or a
system-thread abort. Avoid changing clock plugins, renderer hosts, recipes and
monitoring components simultaneously when isolating a problem.

## Freshness and ordering when investigating missed input

The live mapper prepares under shared state, drops the lock before the original
mapper, then rechecks publication before final adjustment/acknowledgment and
restores raw controller storage. Native observations are copied/validated before
policy sampling. A stale35 ms request can be suppressed; a250 ms controller
sample gap resets association. These wall-time safeguards are not online ping
or native move time.

Safety runs first; ordinary committed owners retain admission, while Held
Defense/Counter explicitly preempt nonsafety owners. A mapped Grab receipt can
prevent a competing Special from becoming an accidental throw. Paused/duplicate
native motion must not be mistaken for missed progress. See [Auto tech](AUTO_TECH.md),
[DI/SDI](DI_SDI.md) and [Out of shield](OUT_OF_SHIELD.md) for their different
acknowledgment/confirmation lifecycles.

## Rust extension and useful evidence

A beginner can follow `enter_passthrough` and `finish_passthrough`: they coordinate
state, not file I/O or native physics. Preserve the first-entry cancellation and
session-alive timestamps when changing handoff. Tests should cover ordinary
release, sticky fresh-Minus exit, controller identity and no hidden recipe rearm.
Diagnostics changes belong in their dedicated owner/module, not extra gameplay
polling or synchronous logs here.

For a report, provide build variant/version, controller layout, fighter, active
mode/binding, exact reproducible event, expected versus native result and relevant
bounded diagnostic windows. Protect secrets/private addresses and retain original
crash reports locally. Logs and file validation can narrow a problem; they cannot
prove an installed host matches source or a crash is fixed. Any build, external
source inspection, host replacement or Switch write requires its own requested
workflow.
