# Install Kirby Assist

Use a compatible Atmosphere/Skyline setup with NRO Hook, both Standard NROs, and the ImGui host/shim for the menu. Check your [controller mapping](CONTROLS.md#controller-layouts).

1. Fully close Smash and back up your current plugins and configuration.
2. Use one Standard package or [build it locally](BUILD.md) in `deployment/Standard/`. Keep `VALIDATION.json` on the computer. Keep NRO Hook and one matching `libimgui_smash.nro` host installed separately.
3. In [Workbench](WORKBENCH.md#configuration-transfers), select the intended MCP server or [FTP destination](BUILD.md#optional-ftp-fallback) and confirm Smash is closed. Leave replacements unchecked to keep `sd:/ultimate/kirby_assist/fighters/*.toml` and optional `templates.toml`. Check only the files you intend to replace. [Migrate shared templates](SETTINGS_REFERENCE.md#migration) before retiring `configs.toml`.
4. Choose **Upload built** for an existing package or **Build + Upload** to include saved source edits in a new package. Workbench stages and verifies `libgame_reader.nro` and `libkirby_assist.nro` together under `sd:/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/`. Keep one copy of each and leave unrelated plugins untouched.
5. Start Smash and test one input at a time in an offline Training session.

## First check

Press **Minus** on the configured local controller. Hold **L** to navigate, then use **R3** to select a control on the page. Choose **Edit sequence** for an existing recipe or **Reaction rules** for reactions. [Controls](CONTROLS.md)

Game Reader checks the 13.0.5 layout before installing its hooks. It can [record on its own](TELEMETRY.md). With the ImGui host installed, Assist can still open the menu and Live Editor without a compatible Reader. Gameplay assistance stays off and **Connections** shows **Assist sampling** as unavailable.

Controller identity, game readiness, and supported native layout gate assistance. Invalid startup configuration can prevent hooks from installing. A missing fighter file leaves that profile's saved lists empty.

| Symptom | Check |
| --- | --- |
| Menu missing | Check the ImGui host, runtime switch and first local controller |
| Assists inactive | Check the reader on **Connections**, the runtime switch and the active fighter |
| The wrong move comes out | Smash controller mapping, plugin layout, fighter state, and the recipe's emitted buttons |
| Changes vanish after restart | Check the fighter save result. For appearance and assistance mode, use **Menu settings → L + L3** and wait for **Saved config.toml**. TCP starts off unless enabled in the reader’s [telemetry.conf](TELEMETRY.md). |
| A reaction does not run | Enable its assist family, save its rule, then check eligibility and current ownership |
| A previous version still runs | Check for duplicate or renamed NROs and compare the installed artifact with the intended release |

Use the [current TOML layout](SETTINGS_REFERENCE.md#files-and-precedence) for older installs. The plugin loads independent files at startup. Restart Smash after external edits.

## Training Modpack

In Training, recognized shortcuts hand control back to the game. See [Training shortcuts](CONTROLS.md#training-modpack) for the release and resume controls. Host tests and compilation verify source and adapter contracts. Verify actual input and timing on your device in offline Training.
