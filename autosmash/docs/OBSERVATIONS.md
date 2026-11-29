# Read-only observation coverage

The transport stays alive while the plugin is running, including when no fighter callback is occurring. This is **not a complete game-memory export**. Public declarations verify API signatures, not safe lifetime contracts for every menu. Native reads remain inside engine callbacks; the network thread receives copied values only. No controller output, physics, hitbox, animation-rate, or fighter-status writes are performed.

## What is sent

- **ASMS v1, 64 bytes:** unchanged network diagnostics and example integer.
- **ASCT v1, 64 bytes:** continuous context heartbeat. A fresh callback can supply Ready-Go, results flag, entry count, and numeric stage identity. If no callback sample is fresh, availability is false and native values are omitted. This does not identify a menu.
- **ASOB v2, 104 bytes:** sampled primary fighters, at most 20 observations per second per entry. Includes player entry, object ID, character kind, status, situation, world position, facing, damage percentage, animation frame, exact motion Hash40, optional remaining stocks, and summed X/Y kinetic velocity. Samples expire after 250 ms. Countdown callbacks may be observed without requiring GO; result callbacks clear fighter samples. The desktop still accepts legacy ASOB v1.

Fighter entries are not controller ownership assignments. Motion frame is fractional progress within an animation, **not an elapsed game-frame counter**. Motion Hash40 is an exact animation identifier, **not a verified move name**. Velocity is native summed kinetic data, not pixels/second. Sample age combines Switch-side elapsed age and time waiting on the desktop; unknown network transit time is not included. Independent fighter samples are not a synchronized scene snapshot.

## Wire layout

All integers and IEEE-754 floats use big-endian byte order. ASOB v2 retains the v1 fields at offsets 0–71, then adds motion u64 at 72, stocks u32 at 80 (`0xFFFFFFFF` = unavailable), X/Y float velocities at 84/88, and zero reserved bytes at 92–103. The header version is 2. ASCT has marker/version/role/reserved at 0–7, session u64 at 8, sequence u64 at 16, sample age u64 at 24, availability u32 at 32, Ready-Go u32 at 36, results u32 at 40, entry count u32 at 44, stage i32 at 48, and reserved zero bytes at 52–63. Unavailable ASCT packets zero all fields at 24–51. Context and observation packets are separate from diagnostic rate/RTT accounting.

## Human-readable interpretation

The desktop maps fighter kinds by **native internal name**, never by assuming a display roster's array order matches native IDs. Common fighter statuses and situations use the public numeric constants. Aliases are preserved. Unknown IDs are shown as unknown with their raw ID; a fighter-specific status is not guessed from a common-status table. Motion hashes and stage IDs are labeled with their meaning and explicitly marked name/variant unverified. Missing stocks appear as unavailable, never zero.

## Not yet safely readable in this implementation

- Exact main-menu, loading, character-select, or stage-select screen identity and selections.
- A verified global elapsed game-frame counter.
- Complete item/projectile enumeration, ownership, or object lifecycle.
- Verified stage names/variants and animation-name inversion.
- Partner fighters that are not the manager's primary entry actor.

No callback is **not evidence** that the player is at the main menu. The dashboard says game context unavailable. The existence of a public reference image or constant does not establish a safe runtime query. ItemManager returns opaque item pointers; this starter does not guess their memory layout or brute-force object IDs.

## Public evidence

- [ultimate-research/skyline-smash cpp.rs](https://github.com/ultimate-research/skyline-smash/blob/d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435/src/cpp.rs): manager entry/accessor APIs, Ready-Go/results, stock count, motion kind/frame, stage ID, and summed kinetic speed. Source revision is pinned in the observer comment.
- [Public lua_const.rs](https://github.com/ultimate-research/skyline-smash/blob/d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435/src/lua_const.rs): factual fighter/common-status/situation identifiers and kinetic reserve selector.
- [rubendal/ssbu character names](https://github.com/rubendal/ssbu/blob/master/src/assets/characterNames.json) and [internal names](https://github.com/rubendal/ssbu/blob/master/src/assets/characterGameNames.json): paired names matched to native constants by internal name. This reference is not the native API provider.

The requested public repository's tree contains 486 image files, but no asset-license grant was established in this work. No external images or animation assets were copied into the starter. Image integration is separate from this telemetry extension.

Host protocol/UDP tests verify encoding, decoding, availability, expiry, labels, and diagnostic compatibility. They do not certify native calls on a Switch or all-scene safety. Console validation remains required before treating telemetry as hardware-verified.
