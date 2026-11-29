# Live observation dashboard

Start from the standalone template folder:

```sh
npm --prefix dashboard start
```

Or from any directory, supply the absolute path to `autosmash/dashboard`. Open the loopback address printed in the terminal. Restart the Node process after source/catalog changes; refreshing the browser alone does not reload server code.

## What the dashboard shows

The single live workspace combines connection health, a stage/context summary, player cards, a selected-player inspector, world-coordinate plot, recent measurement charts, reference media, and the existing explicit build/upload controls.

- Select a player card to inspect its exact observations. Filter/sort the visible list without changing the stream.
- Pause **the view** to inspect a snapshot; UDP keeps running. Paused data is labeled as a snapshot, not current gameplay.
- Histories are bounded. A new Switch session clears previous observations so unrelated matches/processes are not combined.
- Fresh samples disappear when older than 250 ms. If the desktop loses HTTP connectivity, the UI stops presenting old observations as live.
- The spatial plot shows native **world coordinates**, not a reconstruction of stage platforms, hitboxes, camera framing, or collision boundaries.
- Damage is percent; velocity is world units per engine update; animation frame is progress within the current motion, not the global game frame.
- Every raw field remains inspectable with a label, unit, and plain-English explanation. Exact 64-bit identifiers remain strings, avoiding JavaScript rounding.

## Accurate mapping, not guesses

Character native IDs use the pinned SDK's enums. Rubendal roster indices are **not** native fighter IDs and must never be used as array-index mappings. The dashboard additionally contains 2,076 factual fighter-specific status constants across 82 character kinds, keyed by **character kind and status ID**. Common states get readable explanations such as “Standing / idle”; unmapped extensions retain the raw value and an explicit interpretation boundary.

Motion identities are Hash40 integers. A small verified vocabulary is hashed with the SDK algorithm and used only for exact matches. The dashboard does not reverse arbitrary hashes or substitute an ACMD `game_*` script hash for a motion-kind name. Unknown hashes remain visibly unmapped. A matching animation name does not mean a downloaded GIF is synchronized to the live game's timing.

Stage numeric identities are retained, but a trustworthy native-ID-to-stage-name/variant mapping was not established from the reference repository. The repository's stage list has filenames/display names, not a native numeric bridge; its list index must not be guessed as a stage ID. Missing context does not identify a specific menu or character-select screen.

## Local downloaded artwork and animation references

Your downloaded `ultimateframedata.com/` directory is a local reference library. Character artwork can be selected by verified native character identity. Hitbox GIFs illustrate named reference moves; they are **reference previews, not live video, a hitbox overlay, or animation-frame synchronization**. Missing media uses labeled fallbacks. Unsupported objects do not receive unrelated images merely to fill the UI.

The local inventory contains **245 raster files**: 186 WebP, 53 GIF, 5 PNG, and 1 JPG. Of these, 185 are fighter-art references, 52 are move-reference previews, and 8 are site images. Four SVG files are deliberately excluded. No verified stage or item image collection was found here.

Only catalog-allowlisted local images are served by the loopback server. No source pages, scripts, PHP, SVG active content, arbitrary paths, or external image URLs are exposed through the media endpoint. The starter does not download assets during gameplay. Keep downloaded artwork out of source distributions unless you establish the applicable rights/permissions; local availability does not create redistribution permission.

## Supported and unavailable observations

Supported today: primary fighter identity, action/situation, world position, facing, damage, motion identity/frame, stocks when available, kinetic velocity, sample ordering/age, stage numeric ID, entry count, ready-go/results flags, and transport diagnostics.

Not added speculatively: complete item/projectile enumeration, object lifetimes, fighter-specific article inventories, stage collision maps, exact menu identity, global frame count, or synchronized move/hitbox animations. Public declarations alone did not establish safe item-manager acquisition, returned-pointer lifetime, or global projectile enumeration. No object-ID range scans, guessed pointer offsets, or new gameplay writes were introduced.

## Verified references

- Native constants/statuses: [ultimate-research/skyline-smash pinned source](https://github.com/ultimate-research/skyline-smash/blob/d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435/src/lua_const.rs).
- Hash40 algorithm: [SDK implementation](https://github.com/ultimate-research/skyline-smash/blob/d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435/src/lib.rs#L25-L29).
- Downloaded data reference: [rubendal/ssbu pinned revision](https://github.com/rubendal/ssbu/tree/2e8f0d245481cb0c936524b6ffe1cdea867c4f68). No artwork reuse license was established; the clone stays outside this starter.
- Motion labels verified from `Motions.body[].MotionKind`, patch 13.0.1. The reference supplies explicit names, not arbitrary hash reversal.

Hardware still requires the console acceptance checks in [SETUP](SETUP.md). Desktop tests and mock-stream browser checks do not certify native observer ABI compatibility or console crash freedom. No Switch build/upload is performed merely by opening the dashboard.
