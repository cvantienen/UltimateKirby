# Battle recording reference

Enable `battle_log_enabled` in `[settings]`. `battle_log_max_mib` sets the combined payload budget for two reusable buffers, 1–24 MiB with a default of 18. Files go to `sd:/ultimate/kirby_assist/battle_logs/`. Use [Workbench](WORKBENCH.md#battle-logs) to import or retrieve them.

The native writer truncates at the byte or record limit. It saves after a confirmed inactive phase and a 500 ms grace period. Missing callbacks alone cannot end a recording. A preallocated spare permits an immediate rematch while the preceding recording remains queued. If both buffers are occupied, the next recording is explicitly skipped. Saving uses a verified temporary binary file followed by an atomic rename; failed saves retain the buffer for retry outside combat.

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

Header bytes 15 and 121 carry loss reason and domain masks. Bytes 122/124/126 hold saturated omission totals. Flag bit 6 identifies incomplete loss detail; bit 5 identifies saturated omission totals. Scope bits cover scalar lease, controller callback, and bounded objects. The extension caps scalar entries at 1024, controllers at eight, and loss TLVs at 64. Controller flags distinguish detached packets and mapped timestamps.

## Reading the data

- Callback timestamps and update identifiers come from the observed leases. Missing samples remain gaps.
- Physical and mapped inputs have different axes and availability. Mapped triggers are unavailable.
- Loss counters cover overlapping scopes. Retain their breakdown instead of summing them into a single frame count.
- Geometry covers bounded observed attacks and objects. The pinned attack-prefix read omits unverified capability flags. Guard and counter geometry copies are bounded independently.
- The decoder retains partial/truncated warnings and rejects malformed structure. Playback is a recorded position map. Use native move/collision evidence for claims about delivery, contact, or attribution.

Implementation lives in `src/game_reader/{sampling,queries,recording,recorder}.rs`. Decoder and local archive logic live in `tools/workbench_app/workbench_battle.py`.
