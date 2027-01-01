# Live game telemetry

`libgame_reader.nro` can run alone. TCP defaults to **off**. For standalone recording, put `tcp=true` alone in `/ultimate/game_reader/telemetry.conf` on the SD card, then launch the game. This file is read only at startup. Remove it or set `tcp=false` and restart to disable automatic listening. Invalid or oversized files (over 128 bytes) leave TCP off. The game writes no telemetry files.

With the paired plugin installed, use **Connections** → **Actions** with **L + R3**. The **Toggle Assist sampling** control affects only that client, not TCP or other observers. Select **Toggle TCP telemetry** and confirm with **L + R3**. These session controls do not modify the startup file. Disable TCP when finished.

Use a trusted private LAN only. The Switch listens on TCP port **42420**. The read-only stream includes gameplay and controller data without authentication or encryption. Never forward the port. No battle logs are written to the SD card.

## Using the standalone reader from another mod

Build with `cd crates/game_reader && cargo skyline build --release`. Install only `libgame_reader.nro` for read-only recording. No controller policy or controller writes run in this module. If using the separate input plugin, **rebuild and replace both plugins together**: ABI 7 intentionally rejects ABI 6 callbacks.

Use `game_reader_api` and resolve `game_reader_observe_v7` as `Observe` at common-module load. Call it with `VERSION` and a process-lifetime `Observer`. Up to eight observers receive `(validated_tick, *const Baseline, *const Report)` synchronously for a verified local mapper route, without TCP or a selected player. Copy needed fields before returning; never retain pointers, block or reenter. Registration returns false when unavailable, full or incompatible. Observer `update` is the wrapping global tick; its scene generation is independent of TCP. Use the stream for full-roster and spectator capture.

`game_reader_subscribe_v7` is a separate exclusive mapper integration, not required for passive observation. Its final argument is a borrowed native controller pointer (nullable), valid only during this call. Only the external input plugin applies and restores its own button/axis changes around the original mapper. Optional `input::REPORT_ASSISTED` accepts one `AssistedInput` per synchronized mapper call. Flags are consumer-defined; the paired plugin reports menu route (1), assistance route (2), and changed report (4). A route alone does not mean input changed. Absent flags are not zero.

## View or capture

In [Workbench → Game Logger](WORKBENCH.md#game-logger), **Connect** is view-only. **Start recording** writes one `.kbtm` directly to `~/Downloads/` on the computer running Workbench. **Stop recording** finalizes the same clip and keeps the stream live. Disconnect or peer closure also finalizes it. Each clip starts with a fresh hello, current counter baseline and available scene/overlay context, not previous fighter frames. Envelope time and sequence restart at zero; native frame payloads are unchanged. Inspect drops and failures: replay covers received observations, not every stock menu or lost frame. Workbench recording stops at 4 GiB or one million samples. The reader samples selected-controller HID buttons during battle as well as outside it; changes are independent of mapped gameplay input. For CLI capture, disconnect Workbench first. Run one receiver at a time from the checkout root, replacing `SWITCH_IP` with the console’s private IPv4 address:

```sh
python3 tools/receive_telemetry.py SWITCH_IP --archive session.kbtm
```

Omit `--archive session.kbtm` for live statistics only. Stop with Ctrl-C. Use a new filename for each connection, monitor disk space and keep archives private. Open **Replay .kbtm** in Workbench to play the archive directly, or validate offline:

```sh
python3 tools/receive_telemetry.py --replay session.kbtm --validate
```

For lossless streaming compression on the receiving computer, use `--archive session.kbtm.gz` and `--replay session.kbtm.gz --validate`. Gzip preserves repeated polls, envelopes and timestamps. Workbench uses uncompressed `.kbtm`; decompress before importing. The eight-slot queue protects the first frame of each generation and match ends by evicting ordinary packets first. The network worker encodes copied frames and deduplicates identical geometry, not separate input polls. Check drops even on a fast connection.

### Menu artwork in Game Logger

Under the playback canvas open **Menu screenshots & simulated highlights**. Pick a screen, import your own 16:9 PNG, JPEG or WebP (up to 8 MiB and 4096 × 2304), then drag rectangles on the preview. The first rectangle replaces the presets. Undo the last box, reset to presets or remove the image at any time. Images and boxes stay in this browser’s storage for the current Workbench origin; they are not uploaded or included in `.kbtm` files.

Live and replay menus use the matching screenshot or a drawn layout. Pin a screen when multiple pages share a mode. Hover over a choice to enlarge it; recorded D-pad edges simulate focus from the first area in the available playback window. Seeking beyond that window can reset focus. This is an illustration, not recorded video or verified cursor data. Turn off **Simulate focus** for a static view. Battle frames still use the fighter renderer.

## Wire format

Each envelope is a 60-byte little-endian `struct` (`<4sBBHIQQQQQQ`) followed by exactly `payload_len` bytes. Fields: `KBTM`, version 1, kind, reserved zero (u16), payload length (u32, maximum 524288), then six u64s: session ID, sequence (hello 0, then +1 per sent envelope), match generation, microseconds since connection, cumulative drops and cumulative native read failures. Drops and failures are cumulative across connections. Skipped ticks counts gaps between validated counters within the same match across the connection or loaded replay, not necessarily missed simulation frames. TCP read boundaries have no meaning.

| Kind | Payload |
| --- | --- |
| 1 hello | Empty, generation 0 |
| 2 frame | One independent `KBRYREC` v9 Continued sample per validated counter. No raw fallback when unavailable. |
| 3 match end | One winner-mask byte or empty if unknown |
| 4 heartbeat | Empty, generation 0 |
| 5 scene | `<BBBBIII>` phase (unknown, idle, playing, results), Training, initialized, melee, raw mode, validity mask, selected controller buttons. New readers append `<4B8II32s>` (88 bytes total); use an updated receiver. |
| 6 overlay (legacy replay only) | `<BBHi>` Kirby Assist visible, category (0–6, with 5 TCP, 6 Diagnostics, or 255 unknown), reserved zero, fighter kind (-1 unknown) |

The scene extension contains version 1, selected player (0–7), connected HID mask, packed context/status, eight local button masks, and the sequence and name of the last observed menu-related module load. Missing pads decode as null, not neutral. The low nibble is read status (current, mode unavailable, uninitialized, missing/stale phase, unavailable manager). The high nibble is native context ID (0 unknown; 1 hub, 2 Smash, 3 Classic, 4–6 Century/All-Star/Cruel, 7–9 Home-Run Solo/Co-op/Versus, 10 Training, 11 Quickplay, 12 Arena, 13 Spectate). The decoder still accepts 16-byte scenes. A module load is historical evidence, not a visible page. Controller availability alone does not establish an assignment prompt.

On 13.0.5, Classic fighter select reported `0x04010000`. Century and All-Star stage selection reported `0x04020100` and `0x04020200`; Cruel fighter selection reported `0x04020300`. Home-Run Solo, Co-op and Versus fighter selection reported `0x04030100`, `0x04030200` and `0x04030300`. Games & More, the Mob Smash and Home-Run choosers and tutorial pages shared `0x01000000` with the main menu. These are mode labels, not exact screen or cursor identifiers.

### Reusable named stream

```sh
python3 tools/receive_telemetry.py SWITCH_IP --jsonl --archive session.kbtm > live.jsonl
python3 tools/receive_telemetry.py --replay session.kbtm --jsonl > replay.jsonl
```

`--jsonl` writes one JSON object per envelope. The hello includes the query dictionary (IDs, names, result types and arguments), phase, mode and overlay mappings. Events include session, sequence, generation, elapsed microseconds and cumulative loss counters. Frame events contain the decoded frame and quality data; scene and overlay events include raw payload hex. Fields are observations, not a RAM image. A dictionary entry does not imply the query ran. Preserve the binary archive for exact replay. JSON decoding can slow reception; for long captures record binary first and export offline. Python consumers with `tools` on the import path can iterate `telemetry_fields.named_events(receive_telemetry.envelopes(stream))`.

### Online Spectate

Native mode `0x07020000` (scene context 13) was observed across multiple spectated matches. Earlier readers sent this mode with context ID 0. The logger accepts both and labels playback Spectate. Player HUDs stay visible in spectator view. Coverage reports fighters with all 18 effective button selectors and four stick axes against the number of active fighters. Identity-only packets, including eliminated fighters, do not supply neutral inputs. Native entry, roster slot and on-screen order can differ. When the initialized native mode reports Spectate, the reader rejects local fighter sampling for Assist and passive mapper observers. The recorder still captures the roster and marks local polls as unrouted. A mode change during a poll prevents synchronization to the previous mode. The local spectator’s HID mask is not an opponent’s controller. Preview misses, global tick gaps, and transport drops measure different things; check the recording indicator separately from connection status.

### Battle Arena spectating

On 13.0.5, `0x07010200` was observed both in the Arena queue and during a spectated match. It identifies context, not queue position, spectator ownership or active combat. Fighter labels use battle object IDs (`#`) to distinguish identical characters within a match. IDs are not account IDs or player tags. Fighter cards show game-consumed buttons and sticks when observed, not remote physical controller reports. Missing input samples are not neutral inputs. A match end may lack a winner mask.

### Display and timing

The raw pane shows the latest decoded sample alongside playback. Filter by field, ID or value; **Freeze data** holds only the inspector. Expand Fighters and objects or Native reads for details. Numbered JPEGs use the original 103-stage selection order, not native IDs. Missing stages use illustrative scenery; stage 351 uses an animated cave unless overridden.

Skipped ticks are missing global counter values within one generation, not necessarily lost game frames. The coverage download reports gap count, largest gap and gaps coinciding with a drop increase (not proof of causation). Unavailable queries are reported separately by count and affected frames; the stream does not identify individual failed reads. A pause, callback jitter or revalidation may leave a gap even with no transport drops.

Use **Settings** to collapse the source library and display controls. Recording stays accessible in the header. During replay, Space toggles playback, arrows step by sample, Shift + arrows skip five seconds and Home/End jump to the first/last sample. **Freeze data** pauses only the inspector; **Raw** shows original field names and values. A dash means unavailable, not zero. Fighter columns stay in roster-slot order within a match. Scroll horizontally for additional slots.

**Collision shapes** draws sampled hurtboxes (green), attacks (red) and grabs (gold) using world endpoints. Local coordinates require matching joint transforms in that same sample. Unmatched shapes and box-shaped attacks remain in **Native reads** rather than being drawn at guessed positions. Radii, camera, poses and effects are illustrative, not collision results. **Joints** is a separate layer.

Game Logger counts session samples separately from battle frames. Menu samples show scene fields in Native reads and source availability in Read coverage. The timeline includes the selected controller’s HID mask when available. Zero battle queries on a menu does not mean the stream is inactive.

Live polling retains at most 12 recent samples. The canvas follows session timestamps with a short display delay; the inspector shows the latest observation. Slow viewers may skip samples without changing the saved stream. Replay loads a bounded window around the playhead. Pause or step to inspect exact samples. Smooth positions never extrapolates past the latest sample. Trails and smoothing break on missing ticks, capture gaps, scene/overlay events, match or identity changes, stops and jumps over 40 world units (a display heuristic, not teleport detection).

Fighter `frame` is the native **motion** frame, not time in status. A separate status frame is not transmitted. Positions use recorded world X/Y; poses, stage layouts and decorative backgrounds are schematic. Turn off Decorative backdrop and Procedural art for a position map. The legacy overlay reports only visibility, fighter kind and category (Ledge, Buttons, Assists, Fighter, Style, TCP, Diagnostics or unknown). Stock menu pages, selection, settings and transitions between observations are unknown.

### Frame payload

The 256-byte header embeds recording quality and omission counters. The following table describes observation extensions, not envelope kinds.

| Kind | Payload |
| --- | --- |
| 1 | 72-byte scalar query with object, update/time, query ID, type/source, arguments, and value |
| 2 | Controller observation with optional physical/mapped state and mapped-capture timestamp |
| 3 | 16-byte scope and omission counts |
| 4 | 64-byte loss record with reason/domain, flags, count, and bounded timing/identity data |
| 5 / 6 | Bounded attack and shape geometry |
| 0x7001 | `<16s16sI4I>` game and recorder versions, ABI, generation counters for unknown phase, rejected snapshot, initial and final validation failures |
| 0x7002 | `<IQiIIIIiBBQ>` original tick/update, mapper index, NPad, style, controller ID, object, entry, flick jump, validity and external flags; then three `<Q6f>` states (physical, assisted, mapped). Validity bits 1/2/4 indicate assisted state, flags and mapped state. Unknown route: object `0xffffffff`, entry `-1`, flick jump `255`. |
| 0x7003 | `<IffB>` object, ground contact X/Y and passability, not platform extent |
| 0x7004 | `<IHBI>` object, query ID, reason and count. Reasons: unavailable, nonfinite, capacity, unverified manager/entry, unsupported or unstable mode (1–5). Up to 64 distinct issues per frame. |

Switching TCP off invalidates the session immediately. An earlier connection completing its handshake cannot reactivate capture after a restart. The recorder holds an accepted tick open for mapper polls. It queues the frame when the tick changes or play ends, so the last poll can be included even without another battle tick. Join `synchronized_inputs` by generation and **their own** tick and update. Older recordings may carry them in a later frame. A poll crossing ticks can appear only as a detached packet.

The reader checks session, scene, simulation tick and sample age before changing scenes, before collecting supplemental details and before accepting a frame. The worker checks elapsed time at capture completion so a pause or queue delay does not invalidate an otherwise fresh observation.

Only uniquely verified human routes get player IDs. JSONL `quality_report` separates critical failures from optional gaps; `observations` names instrumented failures. Aggregate-only omissions cannot identify a specific failed getter. `stage_observations` groups camera boundaries in SDK order, ledges and passable contacts. `action_state`, `resources` and `recovery` describe observed transitions and meters, not guaranteed legal moves.

`match_class` reports training, battle, unknown or evidence-based online candidates. Quickplay with a routed human, CPU and no time limit suggests warm-up. An all-human Arena roster with unmapped local polls suggests spectating. Neither is proof. Non-playing scene context can identify menus. Results retry on callback for three seconds after leaving play; a new match closes the previous generation even if ranks never became available. Winner bits denote player entries, including ties.

Scalar query IDs and argument types are defined once in `crates/game_reader_api/schema/recording_queries.tsv`, shared by the Rust writer and Python decoder. IDs 46–50 identify kinetic type, global slow rate, world-move seed, current contact mask, and status contact latch. A latch can retain hit/shield evidence between samples. It carries no target, order, or count. Global values are recorded with the active lease.

Header bytes 15 and 121 carry loss reason and domain masks. Bytes 122/124/126 hold saturated omission totals. Flag bit 6 identifies incomplete loss detail; bit 5 identifies saturated omission totals. Scope bits cover scalar lease, controller callback, and bounded objects. Scalar and geometry entries share the byte limit. Each record supports eight controller slots and up to 64 loss TLVs. Controller flags distinguish detached packets and mapped timestamps.

## Coverage

The reader checks up to eight player entries and their verified Ice Climbers partners. It keeps known fighters when another entry is unresolved. An incomplete roster cannot establish a duel. Stocks, HP, controller type, surface contact, match time and stage movement are sampled when available.

| Observation | What it establishes |
| --- | --- |
| Fighters | The three transition masks cover 167 common terms. Workbench lists the enabled terms. A permission alone does not confirm a move started. |
| Resources | Fighter-specific fields include Kirby's copy state, Cloud's Limit, Hero's MP, Steve's materials and other meters. Interpret raw counters only for the matching fighter, move or form. |
| Controls and movement | Previous buttons, press and release masks, main and secondary stick history, energy states and velocity by reserve describe the game’s own state. |
| Objects | ATTACK callbacks, named fighter article slots and the item manager identify objects. An article count can exceed the number of verified identities. Weapon life and owner fields are raw counters and IDs. |
| Attacks | Eight primary slots provide geometry, target masks and attributes. Group-zero hurtboxes and guarded grab slots have separate geometry. Guard, just-shield and absorber flags describe specific slots only. |
| Events | An ATTACK command has a source, sequence within the record, age and optional source tick. Camera dead-range components come from that callback in SDK order. A command or last-attacker entry cannot identify the struck hurtbox. |

Use the matching Workbench for new recordings. Older decoders may reject the added v9 query IDs. Projectile reflection, absorption and direct-hit flags, full defensive volumes, stage meshes, complete hit attribution and unobserved objects remain unknown.

## Reading the data

- Callback timestamps and update identifiers come from the observed leases. Missing samples remain gaps.
- Physical and mapped inputs have different axes and availability. Mapped triggers are unavailable.
- Loss counters cover overlapping scopes. Retain their breakdown instead of summing them into a single frame count.
- Geometry covers bounded observed attacks and objects. The pinned attack-prefix read omits unverified capability flags.
- The decoder retains partial/truncated warnings and rejects malformed structure. Playback is a recorded position map. Use native move/collision evidence for claims about delivery, contact, or attribution.

The receiver is `tools/receive_telemetry.py`. Offline decoding and the Workbench library live in `tools/workbench_app/workbench_battle.py`.

Scene messages have generation zero. The reader emits neither Assist overlay nor mapper decision metadata. Query 716 is reserved for archive decoding only. Older KBTM recordings remain readable. Outside Playing the reader publishes scene samples even when unchanged (at most once per 16 ms worker poll interval). During Playing, validated battle ticks supply frames and scenes publish on change. Failed scene sends count as drops. Mask bits 0 and 1 indicate mode and controller availability. Bit 2 is reserved for legacy overlay recordings. Training and initialized use 255 for unknown. Phase and Training expire after 150 ms, on a mode snapshot mismatch or on reconnect. Fighter command callbacks can refresh the phase even without local mapper input. Idle means not Ready-Go, not proof of a menu. Without a phase the reader withholds the Training predicate: melee stayed at 32 even after returning to the hub.

Workbench derives **mode context**, not an exact stock page, from valid initialized words observed on 13.0.5. `0x01000000` was shared by Title, Main, Smash submenu, Vault and Online’s Quickplay/Battle Arenas choices; `0x02010000` appeared on Smash Rulesets; `0x04040000` appeared on both Training character select and active Training.

Quickplay opened at `0x07010100`. Solo character select reported `0x07010101` and Co-op reported `0x07010102`. The branch word persisted on returning to the chooser. All three identify Quickplay context only, not a current page, Elite eligibility, selection or readiness. Quickplay labels are suppressed during Playing or Results. Battle Arenas’ Create/Join chooser reported `0x07010200`. Online, its Smash submenu, highlighting Background Matchmaking and the Tourney introduction shared `0x01000000`. The legacy overlay fighter ID belongs to Assist, not the stock selection. Other words remain raw. No heap snapshots or unrelated memory are transmitted.

A missing fighter manager outside battle is normal. During capture, a continuous run of unknown phases counts as one interrupted observation, not a failure per callback. A confirmed change of stage or Training mode starts a separate recording generation even if the intervening menu was not observed. An end without winners does not prove a match result. Scene-aware streams clear the ended match’s fighters immediately. Legacy frame-only recordings keep the result on the last frame.

Game Logger shows session drops and read failures relative to the hello packet, alongside the cumulative totals. A counter alone does not identify the failed query. During a battle, the viewer uses the frame’s native Training observation when present. Selected-controller HID buttons are not mapped gameplay inputs.
