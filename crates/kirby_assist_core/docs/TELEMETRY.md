# Read-only telemetry

This feature is available in the Standard build without Cargo feature selection. Raw streaming is disabled by default and requires explicit activation on the Switch Connection page each session. Reception is not Training-restricted; individual Training policy/profile observations can remain unavailable outside their valid scope. It does not change fighter status, hitboxes, motion rates, physics, or assistance decisions. There are no remote controller commands, memory-address queries, or setters.

## Setup

Use the Switch and computer on the same trusted private LAN, preferably wired Ethernet. No token generation, manual key entry, or text configuration file is required. Old SD pairing files are not read by live activation. Do not forward router ports.

Standard uses one unified Switch **UDP 4244** socket; the computer receives on
**UDP 4245**. Explicit runtime toggles start OFF. Basic observations, game context,
bounded live logs and extended diagnostic fields share this connection. Training
permissions gate remote editor transactions, not stream availability. There are
no separate Switch 4242/4243/4245 listeners or SD pairing files. See the root
[unified networking guide](../../../docs/UNIFIED_NETWORKING.md) for packet types,
peer lease and bounded transaction limits, and
[Workbench](../../../docs/WORKBENCH.md) for current connection/viewer setup.

**Traffic is not authenticated or encrypted.** Private addressing and source
filtering do not prove LAN isolation or prevent spoofing. Use only a trusted LAN;
disable runtime streams when finished. Localhost HTTP belongs to the desktop
viewer/browser, not Switch communication. Viewer readiness is not evidence that
a Switch stream is enabled or that fresh observations are arriving.

On a connection error, preserve the operation and native errno, check the current
Switch address and runtime activation, and permit the unified UDP endpoints in
the computer firewall. Missing records can reflect UDP loss or bounded-ring
drops; they do not prove the code path did not execute. Host tests cannot prove
Switch connectivity, ABI safety or hardware performance.

## Viewer

The main analytical panel shows the selected fighter’s action, damage, animation frame, hitlag and shieldstun, followed by every automatic feature family. It distinguishes enabled/disabled **preferences**, present **proposals**, the **selected arbitration owner**, and unknown/unavailable observations. A selected proposal is not a delivery receipt or proof that Smash executed an action. The four safety helpers (tech, mash, SDI and DI) are individually identified; grouped defense/posture/rule features retain their existing ownership grouping. Feature descriptions explain prerequisites without inventing a reason a particular tool did not act. Per-family detail records copy readable configured modes and selected recipe labels from the current menu, profile and resolved settings; held triggers remain separate from configured preferences. Missing matching Training selection/profile stays unknown instead of being reported as disabled. Built-in recipe names come from their actual saved builtin identity, not guesses based on display text. The dashboard displays only observed scope, competing-proposal and released-hold constraints, never infers a failed gate merely because a proposal is absent.

Policy observations have their own freshness clock. After 250 ms, analytical facts become unknown/stale, including while frozen. Unavailable configuration is not disabled, invalid policy scope suppresses cached action evidence, and native action names are supplied only for known fighter statuses. Exact raw identifiers remain available; weapon/item statuses are not interpreted as fighter states.

Select an object and group, search Smash labels or wire names, browse the schema, and select a numeric field for a bounded history graph. Raw integers and hashes are preserved exactly as strings. Floats retain the original f32 bits. Unknown/nonfinite/unavailable fields are not converted to zero. The viewer marks data stale and clears live decoded values after 250 ms, including while frozen; old selection records expire after one second. Historical raw archives remain separate from live facts. The shared broker reports RAW delivery separately from heartbeat timing: sender drops, provisional/confirmed ASDT gaps, duplicates, bounded reordering, freshness and throughput. RAW is best effort, never an absolute lossless stream.

## Current coverage and limitations

The catalog in `../src/telemetry.rs` defines names, types, and source labels. It covers common status/situation/motion, position/facing/scale, velocity and verified physics parameters, damage/stop, cancel/transition flags, capture, state-scoped work values, Game & Watch's verified Oil Panic gauge, attack activity, and verified geometry. Physical input is copied before mapper changes; mapped input is copied after the existing mapper/assist pipeline. The latter may include existing assistance and is not labeled physical input.

- Up to 16 validated roster identities, including validated Ice Climber partners.
- Up to 32 weapon/item IDs discovered through observed ATTACK callbacks. This is **not** a complete object-manager enumeration; nonattacking or previously unobserved objects are not guaranteed to appear. The tracker retains the latest 32 identities within the current stream session; a new activation clears remembered identities.
- Attack slots 0–7 only, matching the existing native scan. Local coordinates and geometry parameters are native; world endpoints/radius are derived using the existing joint transform and scaling convention.
- Opaque attack capability bytes, arbitrary work IDs, unverified getters, unknown offsets, and unrestricted engine memory are excluded. Unsupported shield-infliction and passive-wall-jump entries remain explicitly unavailable.
- Ground rays, dead-area probes, and arbitrary motion/parameter queries need query inputs; they are not universal live variables and are not remotely queryable.
- Sampling is wall-clock throttled to at most approximately 60 Hz from valid human-fighter callbacks, **not** an authoritative global simulation-frame counter. Values from multiple objects are sampled sequentially, not atomically across the engine. `sample_us` is the publication time since stream activation; `sequence` is the publication sequence, not an engine frame number.
- Packets/groups can be lost independently. No atomic whole-frame snapshot or object-allocation generation is promised. Native IDs are revalidated each pass; unobserved same-ID allocation reuse cannot be identified universally.

## Telemetry protocol v1 / v2

All scalar encoding is explicit little endian. Each packet is `92 + 8 * popcount(validity)` bytes, at most 604 bytes (below the 1,200-byte transport buffer). Missing fields consume no value bytes.

| Offset | Type | Meaning |
| --- | --- | --- |
| 0 | 4 bytes | `KATM` magic |
| 4 | u16 | Version 1 authenticated / version 2 token-free |
| 6 | u16 | Group: 0 object state, 1–8 attack slots 0–7, 9 input, 10 assist policy, 11–28 feature details |
| 8 | u64 | Stream session |
| 16 | u64 | Publication sequence |
| 24 | u64 | Publication microseconds since activation |
| 32 | u32 | Battle-object ID |
| 36 | u32 | Native object category |
| 40 | i32 | Fighter/object kind |
| 44 | u64 | Cumulative sender drop count |
| 52 | u64 | Field validity bitset |
| 60 | packed u64 values | Present fields in ascending bit order |
| final 32 bytes | Tag | v1 HMAC-SHA256 over preceding bytes; v2 all zero (not authenticated) |

Groups 10–28 are additive: groups 0–9, authentication versions and packet size/layout are unchanged. Older viewers reject the unknown group rather than interpreting it as an attack; update viewer and mod together for policy coverage. Policy fields 0–10 contain validity, selected-owner bit, proposed-owner mask, commitment, requested buttons, safety proposals, readiness, optional hit observation, status, motion and stop. Fields 16–33 hold optional configured booleans for tech, mash, SDI, DI, dodge follow-up, ledge trap, roll read, trip, fair, trump, defense, turbo, posture, out-of-shield, grab dodge, reflect, counter and spacing. Policy sampling copies existing arbitration data without additional native queries, at most once per 16 ms per stream session. It can miss short pulses; it is neither atomic with group 9 nor evidence of final delivery. Collection uses the same bounded mailbox; invalid Training policy/profile scope is represented as unavailable rather than fabricated policy facts.

Groups 11–28 provide one detail record per feature in the same order. Fields 0–2 are optional configured preference, observed hold trigger and constraint mask; fields 3–4 are proposal and selection, field 5 is the existing feature target object, and field 6 is the existing feature commitment state. Missing target/commitment remains unknown; commitment is not proof of native startup or a hit. Words 8–19 and 20–31 encode copied mode and recipe labels (96 UTF-8 bytes each, little-endian words, zero-padded). Truncation preserves character boundaries. Missing/incomplete/malformed labels remain unknown. Detail collection admits at most one 18-record batch per 100 ms, before copying labels, with no native queries or heap allocations. Details are independently fresh for 250 ms and can be lost separately. Currently emitted constraint bits are 1 invalid policy scope, 8 another selected owner, and 16 required hold released. Bits 2 (stopped) and 4 (readiness unavailable) are defined but not currently emitted; do not infer them or guessed causal explanations. Zero means no reported constraint, not proven eligibility. Group 9’s final mapped buttons and stick appear separately in the analytical summary; they confirm mapper output only, never which tool caused it or whether Smash executed the move.

Signed values are sign-extended into u64; floats use their f32 bits in the low 32 bits; bools are 0/1. The token-free viewer accepts only v2 packets with the expected zero tag, valid groups/lengths and selected source endpoint. The portable codec retains keyed v1 support, verifies its MAC, and rejects mixing keyed and token-free modes. Legacy portable viewers reject stale/reordered packet sequences. The shared Workbench broker instead accepts dedicated ASDT reorder within a bounded window, without replacing newer object/group values. Receiver sessions are tied to the validated shared heartbeat; a changed Switch session closes the connection and requires explicit reconnect. HMAC does not provide universal replay prevention across receiver restarts.

The game thread performs no networking or file I/O and publishes copied scalars through a bounded 512-sample mailbox using try-lock. Incoming samples are dropped on overflow; contended samples are dropped instead of blocking the game. Queue discard, encoding failure and unsuccessful UDP send attempts increment the sender drop counter (including the remaining copied batch after a fatal send error). Stream deactivation/session replacement discards queued samples rather than replaying stale evidence. A worker handles subscriptions, encoding, and nonblocking UDP. It never owns native pointers.

ASDT envelope v2 keeps the sparse payload layout unchanged and identifies a dedicated sequence counting ASDT encode/send attempts only. ASMS heartbeats, ASCT context, ASOB observations and ASLG text never create RAW gaps. Updated Workbench accepts legacy ASDT envelope v1 but labels its gap count unknown because its sequence was shared; older receivers rejecting envelope v2 must be updated. The first accepted packet is a baseline (loss before attachment is unknown). Missing positions remain provisional for one second or until outside a 256-position window, then are confirmed unseen positions under that bound; extremely late arrivals cannot repair them. Duplicates never refresh samples. Sender drops and receiver gaps are separate, can overlap, and must not be summed into a network-loss total. Trailing loss without a subsequent packet is unknown. Sender drops are cumulative and only observable when a later ASDT arrives. At 250 ms without fresh RAW, status is stale even if heartbeats continue; unavailable fields replace prior values rather than implying freshness.

## Verification

Focused host tests cover compact packet decoding/MAC validation, config validation, native stub sampling and scoped reads, geometry, missing values, Training gates, queue overflow, input preservation, and menu feature gates. These cannot certify actual game ABI, accuracy, or frame-time overhead.

Before relying on measurements, separately authorize and perform a diagnostic Switch deployment and test: activation/deactivation, Training exit/reset, assists off, CPU and partner fighters, projectile despawn, loss/disconnection, pauses/frame advance, accurate values, and acceptable native sampling cost. No hardware deployment is performed by setup or host checks.
