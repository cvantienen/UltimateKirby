# Battle playback assets

These are original procedural illustrations, not extracted game sprites or authoritative move animations. Recorded telemetry is never changed by visual customization.

## Edit one character

Find the character by name in `fighters.json`. Each key is the path served to the browser. To override one entry locally, create a file at that path (for example `fighters/kirby.json`) containing its full definition. Remove the override to restore the default. The manifest maps native fighter kinds to these paths and lists aliases.

- `body`, `accent`, and `colors`: six-digit hex colors for individual body parts.
- `height`, `width`: approximate illustration proportions, not collision dimensions.
- `traits`, `rig`: silhouette and accessories used by the shared drawing code.
- `animation.cadence`: procedural gait timing; recorded motion frames remain the primary clock.
- `model.head`, `shoulders`, `legs`, `hands`, `shoes`: individual body-part proportions (0.5–2); unsupported values fall back safely.
- `model.stance`, `lean`: resting arm angle and body lean in radians. These affect illustration only, not recorded movement.

The cast uses individually tuned silhouettes, costume details, eye palettes, and shared directional shading. Bowser Jr. has a dedicated clown-car rig. Alternate/enemy Miis intentionally retain their corresponding base silhouette. Recognizable equipment follows the forearm/hand transform; approximate proportions are not authentic game meshes.

Reload the browser after editing. Only observed characters are loaded; missing or malformed definitions use a generic fallback. Existing portrait PNGs and stage thumbnails remain in `../smash-ultimate-assets/` and are not moved or downloaded automatically.

## Rendering modules

| Module | Ownership |
| --- | --- |
| `../battle_assets.js` | Definition validation, native aliases, cached appearances |
| `../battle_fighters.js` | Shared original body rigs, accessories, and character-specific drawing |
| `../battle_animation.js` | Poses, motion-frame interpolation, visual-only transitions |
| `../battle_stages.js` | Native stage IDs, camera, illustrative platforms and full-canvas decorative backgrounds |
| `../battle_objects.js` | Separate item and attack-observed object markers, orientation, interpolation |
| `../battle_effects.js` | Shield, stop, attack-activity, damage and knockback cues |
| `../battle_canvas.js` | Compatibility facade for rendering consumers |

To change a character-specific drawing rather than its definition, locate its name in `battle_fighters.js`. Shared rig code is intentionally reused instead of duplicated into 94 copies. There are no separate authentic animation or effect clips in the current renderer.

Objects are not assigned invented projectile sprites from fighter ownership. Unknown kinds remain labeled markers. Stage artwork uses centered cover scaling to fill the canvas without distortion; excess edges are cropped. It is decorative, not aligned to the recorded world or collision mesh. Small source images may look soft when enlarged. Capture gaps and relevant losses block interpolation, movement trails, and damage sparks; excluded-scope records alone do not imply a time gap. Visual pose blending never changes status, damage, stocks, raw observation data, or exports.
