# Live game telemetry

`libgame_reader.nro` reads battle state by default. TCP starts **off**. In the Kirby Assist menu, open **TCP** → **Actions** with **L + R3**. If the reader is off, use **Toggle Native Reader** first. Select **Toggle TCP telemetry** and confirm with **L + R3**. Both controls are session-only. Disable TCP when finished.

Use a trusted private LAN only. The Switch listens on TCP port **42420**. The read-only stream includes gameplay and controller data without authentication or encryption. Never forward the port. No battle logs are written to the SD card.

## View or capture

For the latest frame, use [Workbench → Game Logger](WORKBENCH.md#game-logger). Connect automatically archives validated packets in the Mac Workbench state folder under `battle-logs/`. Disconnect or peer closure finalizes the `.kbtm`; download before reconnecting. Inspect drops and failures: replay covers received observations, not every stock menu or lost frame. Recording stops at 4 GiB or one million samples. For CLI capture, disconnect Workbench first. Run one receiver at a time from the checkout root, replacing `SWITCH_IP` with the console’s private IPv4 address:

```sh
python3 tools/receive_telemetry.py SWITCH_IP --archive session.kbtm
```

Omit `--archive session.kbtm` for live statistics only. Stop with Ctrl-C. Use a new filename for each connection, monitor disk space and keep archives private. Open **Replay .kbtm** in Workbench to play the archive directly, or validate offline:

```sh
python3 tools/receive_telemetry.py --replay session.kbtm --validate
```

## Wire format

Each envelope is a 60-byte little-endian `struct` (`<4sBBHIQQQQQQ`) followed by exactly `payload_len` bytes. Fields: `KBTM`, version 1, kind, reserved zero (u16), payload length (u32, maximum 524288), then six u64s: session ID, sequence (hello 0, then +1 per sent envelope), match generation, microseconds since connection, cumulative drops and cumulative native read failures. Drops and failures are cumulative across connections. Skipped ticks counts gaps between validated counters within the same match across the connection or loaded replay, not necessarily missed simulation frames. TCP read boundaries have no meaning.

| Kind | Payload |
| --- | --- |
| 1 hello | Empty, generation 0 |
| 2 frame | One independent `KBRYREC` v9 Continued sample per validated counter. No raw fallback when unavailable. |
| 3 match end | One winner-mask byte or empty if unknown |
| 4 heartbeat | Empty, generation 0 |
| 5 scene | `<BBBBIII>` phase (unknown, idle, playing, results), Training, initialized, melee, raw mode, validity mask, selected controller buttons |
| 6 overlay | `<BBHi>` Kirby Assist visible, category (0–6, with 5 TCP, 6 Diagnostics, or 255 unknown), reserved zero, fighter kind (-1 unknown) |

### Display and timing

Live polling retains at most 12 recent samples. The canvas follows session timestamps with a short display delay; the inspector shows the latest observation. Slow viewers may skip samples without changing the saved stream. Replay loads a bounded window around the playhead. Pause or step to inspect exact samples. Smooth positions never extrapolates past the latest sample. Trails and smoothing break on missing ticks, capture gaps, scene/overlay events, match or identity changes, stops and jumps over 40 world units (a display heuristic, not teleport detection).

Fighter `frame` is the native **motion** frame, not time in status. A separate status frame is not transmitted. Positions use recorded world X/Y; poses, stage layouts and decorative backgrounds are schematic. Turn off Decorative backdrop and Procedural art for a position map. The overlay reports only visibility, fighter kind and category (Ledge, Buttons, Assists, Fighter, Style, TCP, Diagnostics or unknown). Stock menu pages, selection, settings and transitions between observations are unknown.

### Frame payload

The 256-byte header embeds recording quality and omission counters. The following table describes observation extensions, not envelope kinds.

| Kind | Payload |
| --- | --- |
| 1 | 72-byte scalar query with object, update/time, query ID, type/source, arguments, and value |
| 2 | Controller observation with optional physical/mapped state and mapped-capture timestamp |
| 3 | 16-byte scope and omission counts |
| 4 | 64-byte loss record with reason/domain, flags, count, and bounded timing/identity data |
| 5 / 6 | Bounded attack and shape geometry |

Scalar query IDs and argument types are defined once in `tools/workbench_app/recording_queries.tsv`, shared by the Rust writer and Python decoder. IDs 46–50 identify kinetic type, global slow rate, world-move seed, current contact mask, and status contact latch. A latch can retain hit/shield evidence between samples. It carries no target, order, or count. Global values are recorded with the active lease.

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

Scene and overlay messages have generation zero and are sent on change, including outside battle. Mask bits 0, 1 and 2 indicate mode, controller and overlay availability. Training and initialized use 255 for unknown. The raw mode is not a verified stock menu page. The view reconstructs observed data, not rendered game graphics. No heap snapshots or unrelated memory are transmitted.
