# Controls and editor

P1 starts active each launch. Press and release **Minus** alone on another connected controller to open the menu and move assistance to it. Or use **TCP → Actions → Switch controller...** and confirm a connected P1–P8 with **L + R3**. If a controller connects or disconnects, refocus the toolbar before confirming. Only one pad is active. Switching cancels pending inputs; it does not reassign fighters. A virtual pad needs its own human fighter for gameplay assists.

| Input | Action |
| --- | --- |
| **Minus** | Open or close the menu |
| **Hold L** during gameplay | Activate the selected Ledge or Spacing helper |
| **R3** during gameplay | Swap L modes when the slot uses its fallback. A saved R3 assignment takes precedence |
| **L + D-pad** with the menu open | Up/Down selects a row. Left/Right changes its value or opens a field picker |
| **L + R3** | Focus the Actions toolbar or run the highlighted command. Keep holding L: Left/Right selects, Down returns to the page |
| **L + ZL/ZR** | Previous/next menu page |
| **L + L3** on **Appearance** | Save appearance and the global Assistance switch to `config.toml`. Use **L + R3** on the Restore defaults or Undo appearance row for that action. Appearance has no separate command list |
| **L + L3** on **Fighter settings**, **Assistance** or **TCP** | Toggle all gameplay assists, modes and playback across fighters. The menu, reader and TCP stay available |
| **X/Y, D-pad, L3/R3** without navigation | Use the saved fighter-specific button assignment |
| **Plus + Minus** | Hold for 0.35 seconds, then release for at least 0.15 seconds. You can disable assistance in battle and re-enable it outside battle |

The menu pages are **Ledge**, **Buttons**, **Assistance**, **Fighter settings**, **Appearance**, **TCP**, and **Diagnostics**. The top toolbar shows commands for the current row. Hold **L** and click **R3** to focus it. Keep holding **L**: Left/Right scrolls through commands or picker choices, R3 confirms, and Down returns without confirming. The counter shows your position. Fighter section headers and Appearance reset/undo rows show their direct action instead.

In an **arena lobby**, use **Minus** on the selected controller. No local fighter is required. When Ready-Go is reported without a local battle, menu input also reaches the game. Opening the menu does not enable gameplay assists.

**Stream without assists:** On **Fighter settings**, **Assistance** or **TCP**, hold **L** and click **L3** until **All assists: OFF** appears. Enable **Toggle TCP telemetry** separately. Close with Minus for ordinary controller input without fighter helpers, automatic actions or recipe playback. To keep this mode after restarting, choose **TCP → Actions → Save settings**. The same shortcut switches assistance back on. This is separate from the Plus + Minus master switch, which also disables the menu.

On **TCP**, choose **Toggle Live Editor** for a session-only [pairing code](WORKBENCH.md#live-editor). For telemetry, focus the toolbar with **L + R3**, select **Toggle Assist sampling** or **Toggle TCP telemetry** and confirm with **L + R3**. Assist sampling starts on. Disabling it does not stop TCP or passive observers. Leave TCP off unless using [live telemetry](TELEMETRY.md) on a trusted private LAN.

## Edit and save a recipe

1. Select a ledge row or button assignment. Choose **Actions → Create sequence** to start on step 1, or **Open Sequence Editor** to edit a saved sequence.
2. Hold L. Up/Down moves between fields. Left/Right adjusts a value or opens the action or button picker. In the action picker, Left/Right changes groups and Up/Down selects a move. Choose **Actions → Use selected action** to confirm. Empty steps open on Favorites, then Recent actions, then Attacks, skipping unavailable groups.
3. Choose **Add step** to append after the last action or delay. **Back to sequence** cancels without changing the draft. The timeline counts inputs against the 32-input limit, including separate waits but not the start delay. Use **Browse steps** to skip fields. Insert, duplicate, move, delete, copy, paste, **Undo last edit** and **Redo** are directly in Actions when available. **Use sequence or template** keeps the destination name, activation and reaction settings.
4. In active Training gameplay, choose **Test sequence** or **Stop test** to run a live preview. Review the step timeline while editing in other scenes.
5. Choose **Save sequence** and wait for confirmation. **Set startup default** separately controls the recipe selected on startup.

Choose **Go to reaction rules** from Actions; shield and grab dodge rows have their own rule shortcuts. Select an existing rule to edit it, or use the **Add** row and Left/Right to choose a missing event. The rule editor offers **Rename rule** and **Delete rule**. Save with **Save sequence**. **Back** returns through the rule list to the page you opened it from.

Editing, saving, and deleting are available wherever the local menu is available. Outside Training, gameplay uses saved recipes while you edit drafts. An acknowledgment saves the submitted version and leaves newer edits unsaved. See [recipe syntax](SEQUENCE_SYNTAX_CHEATSHEET.md) and [reaction conditions](ASSISTS.md#reaction-rules).

## Controller layouts

Match the compiled default layout in Smash. Set A to Attack, B to Special, R and Y to Grab, ZR to Shield, and X and ZL to Jump. Reserve L for assists and menu navigation.

Keep Tap Jump off when practicing directional recipes. Kirby's forward-facing attack-cancel Bair and physical C-stick tilt correction use **C-stick Tilt Attack**. The plugin translates assisted inputs and lets Smash apply your saved mapping.

Fighter-specific assignment slots are **X**, **Y**, **L3**, **R3**, and the four **D-pad** directions. Trigger buttons keep their native roles. The built-in picker offers **Default**, **Ledge trump**, and **L mode swap**. Existing `ledge_assist` and `turbo_teabag` assignments still load.

A saved `counter_hold` binding works only on **Lucina’s Y** while physically held. `counter_toggle` is inactive. To request Down+B yourself, assign `actions = "down_special:4"`. For a short hop, use a recipe such as `actions = "short_hop:1"`. [Assignment syntax](SEQUENCE_SYNTAX_CHEATSHEET.md#button-assignments-and-templates)

## Training Modpack

In Training, **ZL + Up/Down** passes through while held. **Plus**, **B + Up/Down**, **ZR + Up/Down**, and **L + Down + R3** keep the handoff active after release. Close the Training tool and press **Minus** without Plus to resume. These shortcuts use Training mode and controller input, so custom modpack bindings may differ.

## Fighter settings and appearance

Use **Fighter settings** and **Assistance** for per-fighter numbers and switches. **Modified settings** shows saved and draft values. Select an entry to jump to it. **Restore selected setting** clears an override, and **Save fighter settings** writes the fighter file. On **Appearance**, hold **L** and click **L3** to save global preferences. Wait for **Saved config.toml** before closing Smash. [Settings reference](SETTINGS_REFERENCE.md)


**Diagnostics** is one read-only assistance report. Hold **L** and use Up/Down to scroll. TCP and reader controls remain on **TCP**.

The single-column **Assistance** page groups universal reactions, defense, held modes, survival and manual tools before **Fighter specific**. The selected row shows whether a value is inherited, overridden, unsaved or session-only. Kirby’s **Combo follow-ups** gates the two individual fighter switches. **Diagnostics** shows the active assist, mode and custom button status. When tracing is enabled it also shows recent requests, skips and competing assists by name. Enabled means eligible, not necessarily running.
