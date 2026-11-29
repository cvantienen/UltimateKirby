# Starter menu and TOML settings

The menu uses the existing pinned `imgui-api` client and separate `imgui-smash` drawing host. It never changes shared ImGui IO/navigation state, steals focus, or writes ImGui's own settings file. All colors and style variables are pushed/popped around this window. No additional renderer is installed.

## Controls

- **Minus:** show/hide at any time the host draws frames; networking continues.
- **R3:** advance through Connection, Observations, Widget examples, Appearance settings, About.
- **D-pad up/down:** select a settings or demo row.
- **D-pad left/right:** adjust a value, toggle a demo, or activate Save/Reset.

Press edges are used, not held-button repetition. Input is read from the configured controller (entry 0 also checks handheld controls). These buttons **still perform their normal Smash actions**. Avoid using the menu when those actions would be disruptive. Single Joy-Con/GameCube layouts may not have all required buttons. No input interception was added.

## Appearance and saving

`config/config.toml` is the only starter configuration. It uploads to `sd:/ultimate/autosmash/config.toml`. Top-level transport settings load at startup; `[menu]` contains width, height, X/Y position, opacity, rounding, and accent palette (0 teal, 1 blue, 2 violet, 3 amber). Positions are clamped at render time to keep the configured window inside a 1280x720 canvas.

Appearance changes apply immediately in memory. Select **Save to SD card** and press left/right to persist. Reset only resets appearance in memory; save explicitly to persist the reset. The save worker serializes and validates the complete startup configuration plus edited appearance, preserving transport settings. It creates a same-directory `.toml.pending` file, flushes it, then renames it over the live TOML. Rendering never performs SD I/O. A failed save is reported and does not intentionally truncate the original. A pre-existing pending file is not overwritten; inspect/remove it manually if a previous crash left it behind. Rename/flush behavior still requires console acceptance testing.

Uploading the template config later replaces saved device appearance with the local file after verified backup. Copy desired settings back into the local TOML before future deployments. No legacy-file reader, compatibility fallback, or migration feature exists.

TOML integer syntax supports signed 64-bit values; the example field also accepts a quoted decimal string to preserve the entire unsigned 64-bit packet range. Unknown keys, duplicate TOML keys, non-finite/out-of-range appearance, and invalid transport values reject the configuration atomically.

## Widget examples

The playground demonstrates a checkbox, slider, progress bar, grouped details and button layout. The three navigable rows affect only demonstration state, never gameplay or persistent settings. Additional ImGui widgets need their own controller interaction design; this is deliberately not ImGui's global keyboard/gamepad demo window.

## Console checks

Verify Minus/R3/D-pad behavior in menus and battles; host theme/input remains unaffected; Save status succeeds; settings survive a full Smash restart; resetting without saving does not persist; hidden menus leave UDP streaming. A successful build/upload does not prove these runtime checks.
