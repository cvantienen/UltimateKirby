# Install Kirby Assist

Use a compatible Atmosphere/Skyline setup with NRO Hook, a matching Kirby Assist NRO, and the ImGui host/shim for the menu. Check your [controller mapping](CONTROLS.md#controller-layouts).

1. Fully close Smash and back up your current plugin and configuration.
2. Use a matching package or [build one locally](BUILD.md). If the package contains `atmosphere/`, merge that directory into the SD root. For a flat build, place the NRO in the plugin directory below. Copy `ultimate/` only when installing the supplied configuration.
3. Keep one Kirby Assist NRO at `sd:/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro`.
4. Keep `sd:/ultimate/kirby_assist/configs.toml` and your `fighters/<profile>.toml` files when replacing just the plugin.
5. Start Smash and test one input at a time in an offline Training session.

## First check

Using Diagnostic? [Start Skyline Listen](DIAGNOSTICS.md) before launching Smash. Both builds use the same settings.

Press **Minus** on the configured local controller. Hold **L** to navigate, then press **R3** to open Actions. Open **Open Sequence Editor** for an existing recipe or **Go to reaction rules** for reactions. [Controls](CONTROLS.md)

Controller identity, game readiness, and supported native layout gate assistance. Invalid startup configuration can prevent hooks from installing. A missing fighter file leaves that profile's saved lists empty.

| Symptom | Check |
| --- | --- |
| Menu missing | Check the ImGui host, runtime switch and `player_index` |
| Assists inactive | Check `enabled`, the runtime switch and active fighter |
| The wrong move comes out | Smash controller mapping, plugin layout, fighter state, and the recipe's emitted buttons |
| Changes vanish after restart | Wait for the save result and check the selected fighter file or `[menu]` table |
| A reaction does not run | Enable its assist family, save its rule, then check eligibility and current ownership |
| A previous version still runs | Check for duplicate or renamed NROs and compare the installed artifact with the intended release |

Use the [current TOML layout](SETTINGS_REFERENCE.md#files-and-precedence) for older installs. The plugin loads independent files at startup. Restart Smash after external edits.

## Training Modpack

In Training, recognized shortcuts hand control back to the game. See [Training shortcuts](CONTROLS.md#training-modpack) for the release and resume controls. Host tests and compilation verify source and adapter contracts. Verify actual input and timing on your device in offline Training.
