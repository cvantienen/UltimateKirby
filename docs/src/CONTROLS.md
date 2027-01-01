# Controls and editor

P1 starts active. Press and release **Minus** alone on another connected controller to switch to it and open the menu. You can also use **Menu settings → Switch pad**. Switching cancels pending inputs and leaves fighter assignments intact. A virtual pad needs its own human fighter for gameplay assists.

| Input | Action |
| --- | --- |
| **Minus** | Open or close the menu |
| **Hold L** with the menu closed | Activate the selected Ledge or Spacing helper |
| **R3** during gameplay | Swap L modes when the slot uses its fallback. A saved R3 assignment takes precedence |
| **L + D-pad** with the menu open | Up/Down selects a row. Left/Right changes its value or opens a field picker |
| **L + R3** | Use the single control shown or focus the buttons on the page. Keep L held. Left/Right selects, R3 confirms and Down returns to the fields |
| **L + ZL/ZR** | Previous or next page. In **Choose fighter**, jump eight places |
| **L + ZL + ZR** | Open the page list. Select with Left/Right, then confirm with R3 while holding L |
| **L + L3** in **Choose fighter** | Pin or unpin the highlighted fighter. Favorites appear above recent fighters |
| **L + L3** on **Menu settings** | Save favorites, appearance and the global Assistance switch to `config.toml`. Use **L + R3** on the Restore defaults or Undo appearance row for that action. |
| **L + L3** on **Fighter settings**, **Assistance** or **Connections** | Toggle all gameplay assists, modes and playback across fighters. The menu, reader and TCP stay available |
| **X/Y, D-pad, L3/R3** without navigation | Use the saved fighter-specific button assignment |
| **Plus + Minus** | Hold for 0.35 seconds, then release for at least 0.15 seconds. You can disable assistance in battle and re-enable it outside battle |

While the menu is open, L controls navigation. After closing with L held, release it and press it again to activate the selected helper. ZL and ZR used for navigation stay reserved through release, including during saves. If you press a shoulder for the first time as you close the menu with Minus, the game receives that press. Plus still opens Training.

The sequence editor groups actions under **Navigate**, **Edit steps**, **Clipboard**, **History** and **Sequence** or **Rule**. A page or fighter change pauses a rename. Reopen Rename on the same entry to continue. Apply the name before saving. Back cancels the name. Resets open with Cancel selected.

The seven pages are **Ledge**, **Buttons**, **Assistance**, **Fighter settings**, **Menu settings**, **Connections** and **Diagnostics**. Each page shows the controls available for the selected row. Fighter setting groups expand and collapse directly with **L + R3**. Longer lists follow the highlighted button and show its position. Connecting or disconnecting a controller clears the selection to prevent an accidental switch.

In an **arena lobby**, use **Minus** on the selected controller. No local fighter is required. During play outside Training, if the reader cannot confirm a local fighter, menu input also reaches the game. This includes time between stocks and spectating after playing. Opening the menu does not enable gameplay assists.

**Stream without assists** On **Fighter settings**, **Assistance** or **Connections**, hold **L** and click **L3** until **Assists OFF** appears. Enable **Toggle TCP telemetry** separately. Close with Minus for ordinary controller input without fighter helpers, automatic actions or recipe playback. To keep this mode after restarting, choose **Menu settings → Save settings**. The same shortcut switches assistance back on. This is separate from the Plus + Minus master switch, which also disables the menu.

On **Connections**, choose **Toggle Live Editor** for a session-only [pairing code](WORKBENCH.md#live-editor). For telemetry, press **L + R3**, select **Toggle Assist sampling** or **Toggle TCP telemetry** and confirm with **L + R3**. Assist sampling starts on. Disabling it does not stop TCP or passive observers. Leave TCP off unless using [live telemetry](TELEMETRY.md) on a trusted private LAN.

## Edit and save a recipe

1. Select a ledge row or button assignment. Choose **New sequence** to start on step 1, or **Edit sequence** to edit a saved sequence.
2. Hold L. Up/Down moves between fields. Left/Right adjusts a value or opens the action or button picker. In the action picker, Left/Right changes groups and Up/Down selects a move. Choose **Use selected action** to confirm. Empty steps open on Favorites, then Recent actions, then Attacks, skipping unavailable groups.
3. Choose **Add step** to append after the last action or delay. **Back** cancels without changing the draft. The timeline counts inputs against the 32-input limit, including separate waits but not the start delay. Use **Browse steps** to skip fields. Insert, duplicate, move, delete, copy, paste, **Undo** and **Redo** appear when available. **Load steps** keeps the destination name, activation and reaction settings.
4. In active Training gameplay, choose **Test** or **Stop test** to run a live preview. Review the step timeline while editing in other scenes.
5. Choose **Save sequence** and wait for confirmation. **Set default** separately controls the recipe selected on startup.

Choose **Reaction rules**, **Shield rules** or **Dodge rules** on the matching row. Select an existing rule to edit it, or select **Add** for the missing event and choose **Open rule**. The rule editor offers **Rename rule** and **Delete rule**. Save with **Save sequence**. **Back** returns through the rule list to the page you opened it from.

Editing, saving, and deleting are available wherever the local menu is available. Outside Training, gameplay uses saved recipes while you edit drafts. An acknowledgment saves the submitted version and leaves newer edits unsaved. See [recipe syntax](SEQUENCE_SYNTAX_CHEATSHEET.md) and [reaction conditions](ASSISTS.md#reaction-rules).

## Controller layouts

Match the compiled default layout in Smash. Set A to Attack, B to Special, R and Y to Grab, ZR to Shield, and X and ZL to Jump. Reserve L for assists and menu navigation.

Keep Tap Jump off when practicing directional recipes. Kirby's forward-facing attack-cancel Bair and physical C-stick tilt correction use **C-stick Tilt Attack**. The plugin translates assisted inputs and lets Smash apply your saved mapping.

Fighter-specific assignment slots are **X**, **Y**, **L3**, **R3**, and the four **D-pad** directions. Trigger buttons keep their native roles. The built-in picker offers **Default**, **Ledge trump**, and **L mode swap**. Existing `ledge_assist` and `turbo_teabag` assignments still load.

On [supported fighters](FIGHTERS.md), select **Auto-counter (hold)** for Y. Hold physical Y to activate it. Only Lucina ships with `counter_hold` selected. Old `counter_toggle` entries load as normal button input. To request Down+B yourself, assign `actions = "down_special:4"`. For a short hop, use a recipe such as `actions = "short_hop:1"`. [Assignment syntax](SEQUENCE_SYNTAX_CHEATSHEET.md#button-assignments-and-templates)

## Training Modpack

In Training, holding L while the assist menu is open gives navigation priority over overlapping Training shortcuts. Plus and an active Training handoff keep priority. Outside menu navigation, **ZL + Up/Down** passes through while held. **Plus**, **B + Up/Down**, **ZR + Up/Down**, and **L + Down + R3** keep the handoff active after release. Close the Training tool and press **Minus** without Plus to resume. These shortcuts use Training mode and controller input, so custom modpack bindings may differ.

## Fighter settings and appearance

Use **Fighter settings** and **Assistance** for per-fighter numbers and switches. **Changes** shows saved and draft values. Select an entry to jump to it. **Reset value** clears an override, and **Save fighter** writes the fighter file. On **Menu settings**, hold **L** and click **L3** to save global preferences. Wait for **Saved config.toml** before closing Smash. [Settings reference](SETTINGS_REFERENCE.md)

The single-column **Assistance** page groups universal reactions, defense, held modes, survival and manual tools before **Fighter specific**. The selected row shows whether a value is inherited, overridden, unsaved or session-only. Kirby’s **Combo follow-ups** gates the two individual fighter switches. **Diagnostics** shows the active assist, mode and custom button status. When tracing is enabled it also shows recent requests, skips and competing assists by name. Enabled means eligible, not necessarily running.
