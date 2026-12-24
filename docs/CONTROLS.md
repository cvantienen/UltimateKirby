# Controls and editor

Use the first physical local controller (compiled index `0`).

| Input | Action |
| --- | --- |
| **Minus** | Open or close the menu |
| **Hold L** during gameplay | Activate the selected Ledge or Spacing helper |
| **R3** during gameplay | Swap L modes when the slot uses its fallback. A saved R3 assignment takes precedence |
| **L + D-pad** with the menu open | Up/Down selects a row. Left/Right changes its value or opens a field picker |
| **L + R3** | Press and release R3 while holding L to open Actions or confirm the selected action. Up/Down chooses; Left/Right closes Actions |
| **L + ZL/ZR** | Previous/next menu page |
| **X/Y, D-pad, L3/R3** without navigation | Use the saved fighter-specific button assignment |
| **Plus + Minus** | Hold for 0.35 seconds, then release for at least 0.15 seconds. You can disable assistance in battle and re-enable it outside battle |

The menu pages are **Ledge**, **Buttons**, **Assistance**, **Fighter settings**, **Appearance**, and **Telemetry**. Menu navigation reserves its inputs through release.

On **Telemetry**, open Actions with **L + R3**, select **Toggle Native Reader** or **Toggle TCP telemetry** and confirm with **L + R3**. The reader starts on. The TCP action appears only while the reader is enabled. Leave TCP off unless using [live telemetry](TELEMETRY.md) on a trusted private LAN.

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

Fighter-specific assignment slots are **X**, **Y**, **L3**, **R3**, and the four **D-pad** directions. Trigger buttons keep their native roles. The built-in picker offers **Default**, **Ledge trump**, **L mode swap**, and **Counter** where supported. Existing compatible `ledge_assist`, `turbo_teabag`, and `counter_toggle` assignments still load. For a short hop, use a recipe such as `actions = "short_hop:1"`. [Assignment syntax](SEQUENCE_SYNTAX_CHEATSHEET.md#button-assignments-and-templates)

## Training Modpack

In Training, **ZL + Up/Down** passes through while held. **Plus**, **B + Up/Down**, **ZR + Up/Down**, and **L + Down + R3** keep the handoff active after release. Close the Training tool and press **Minus** without Plus to resume. These shortcuts use Training mode and controller input, so custom modpack bindings may differ.

## Fighter settings and appearance

Use **Fighter settings** and **Assistance** for per-fighter numbers and switches. **Modified settings** shows saved and draft values. Select an entry to jump to it. **Restore selected setting** clears an override, and **Save fighter settings** writes the fighter file. Appearance changes apply only to this session. [Settings reference](SETTINGS_REFERENCE.md)


The **Assistance** page groups universal reactions, defense, held modes, survival and manual tools before **Fighter specific**. The selected row shows whether a value is inherited, overridden, unsaved or session-only. Kirby’s **Combo follow-ups** gates the two individual fighter switches. **Telemetry → Assist decisions** shows the current reservation, manual pauses and competing assists by name. Enabled means eligible, not necessarily running.
