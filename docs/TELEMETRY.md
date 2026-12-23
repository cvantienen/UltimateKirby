# Battle recording reference

For live debugging, use [Skyline diagnostics](DIAGNOSTICS.md). For file recording, enable `battle_log_enabled` in `[settings]`. `battle_log_max_mib` sets the combined payload budget for two reusable buffers, 1–24 MiB with a default of 18. Files go to `sd:/ultimate/kirby_assist/battle_logs/`. Use [Workbench](WORKBENCH.md#battle-logs) to import or retrieve them.

Both builds collect available scalar and collision details on every accepted capture. A verified tick is recorded once. When the counter is unavailable, each valid callback can produce a record. Full detail can fill the buffer quickly.

With streaming off, the writer truncates at the byte limit and saves after a confirmed inactive phase and a 500 ms grace period. Missing callbacks alone cannot end a recording. A spare permits an immediate rematch; when both buffers are occupied, the next recording is explicitly skipped.

Both modes verify temporary files before renaming. Transient SD errors retain the job for retry. Three consecutive permanent failures on the same chunk (invalid input or path type, unsupported operation) mark the match incomplete and unblock later matches. A missing stream prefix is checked three times with the directory accessible; a shortened prefix is rejected immediately.

With decision tracing enabled, up to 32 mapper decisions are queued in poll order between captures. Overflow counts toward dropped queries; decisions never carry into the next match.

With `battle_log_stream_enabled = true`, the background writer can save sealed chunks to SD during play. Each chunk has its own time origin. Match the generation and update ranges across chunks.

## Wire format

The writer and decoder support only little-endian `KBRYREC` v9. Earlier recordings are intentionally unsupported. The 256-byte header embeds recording quality and full-width omission counters; no quality sidecar file is required. Each record has a 41-byte prefix with an optional observed global counter. Its presence is explicit and does not prove simulation-frame identity. Detail payloads use a `u16` kind and `u32` length.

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
- Geometry covers bounded observed attacks and objects. The pinned attack-prefix read omits unverified capability flags. Guard and counter geometry copies are bounded independently.
- The decoder retains partial/truncated warnings and rejects malformed structure. Playback is a recorded position map. Use native move/collision evidence for claims about delivery, contact, or attribution.

Implementation lives in `src/game_reader/{sampling,queries,recording,recorder}.rs`. Decoder and local archive logic live in `tools/workbench_app/workbench_battle.py`.
