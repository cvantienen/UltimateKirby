# Controls and editor

Use the physical local controller selected by `player_index`. Its default is `0`.

| Input | Action |
| --- | --- |
| **Minus** | Open or close the menu |
| **Hold L** during gameplay | Activate the selected Ledge or Spacing helper |
| **R3** during gameplay | Swap L modes when the slot uses its fallback. A saved R3 assignment takes precedence |
| **L + D-pad** with the menu open | Up/Down selects a row. Left/Right changes its value or opens a field picker |
| **L + R3** | Press and release R3 while holding L to open Actions or confirm the selected action. Up/Down chooses; Left/Right closes Actions |
| **L + ZL/ZR** | Previous/next menu page |
| **X/Y, D-pad, L3/R3** without navigation | Use the saved fighter-specific button assignment |
| **Plus + Minus** outside battle | Hold for about 0.35 seconds to toggle the runtime, then release for at least 0.15 seconds |

The menu pages are **Ledge**, **Buttons**, **Assistance**, **Fighter settings**, **Appearance**, and **Battle logs**. Menu navigation reserves its inputs through release.

## Edit and save a recipe

1. Select a ledge row or button assignment and choose **Actions → Edit sequence**. To create, duplicate, rename, or delete a manual recipe, use **Manage recipe**.
2. With L held, move between fields with Up/Down and use Left/Right to edit. On an action or button field, Left/Right opens its picker.
3. **Step tools** inserts, duplicates, moves and deletes steps. It also offers **Copy step**, **Paste step before/after**, **Copy recipe / use template…**, and **Undo last edit**. Copying a recipe keeps the destination name, activation, and reaction settings.
4. In active Training gameplay, choose **Test / stop sequence** to run a live preview. Review the step timeline while editing in other scenes.
5. Choose **Save sequence** and wait for confirmation. **Save as startup default** separately controls the recipe selected on startup.

Use the same Actions menu for **Open rule list**. Select an existing rule to edit it, or use the **Add** row and Left/Right to choose a missing event. The rule editor offers **Rename rule** and **Delete rule**. Save with **Save sequence**. **Back** returns through the rule list to the page you opened it from.

Editing, saving, and deleting are available wherever the local menu is available. Outside Training, gameplay uses saved recipes while you edit drafts. An acknowledgment saves the submitted version and leaves newer edits unsaved. See [recipe syntax](SEQUENCE_SYNTAX_CHEATSHEET.md) and [reaction conditions](ASSISTS.md#reaction-rules).

## Controller layouts

| Layout | Match these bindings in Smash |
| --- | --- |
| `default` | A Attack, B Special, R Grab, ZR Shield, X and ZL Jump |
| `brother` | A Attack, X Grab, ZL Shield, L Special, R and ZR Jump |

Keep Tap Jump off when practicing directional recipes. Kirby's forward-facing attack-cancel Bair and physical C-stick tilt correction use **C-stick Tilt Attack**. Set `auto_turn_tilts_c_stick_tilt_mapping = true` only when your C-stick uses that layout. The plugin translates assisted inputs and lets Smash apply your saved mapping. Physical L remains the menu modifier in both layouts.

Fighter-specific assignment slots are **X**, **Y**, **L3**, **R3**, and the four **D-pad** directions. Trigger buttons keep their native roles. The built-in picker offers **Default**, **Ledge trump**, **L mode swap**, and **Counter** where supported. Existing compatible `ledge_assist`, `turbo_teabag`, and `counter_toggle` assignments still load. For a short hop, use a recipe such as `actions = "short_hop:1"`. [Assignment syntax](SEQUENCE_SYNTAX_CHEATSHEET.md#button-assignments-and-templates)

## Training Modpack

With a detected Training Modpack in Training, the usual **ZL + Up** load and **ZL + Down** save input pass through without the L navigation modifier. Plus and recognized Training menu or recording chords cancel pending assist ownership. Close the Training tool and use Minus to reopen Kirby Assist. Custom chords may require manual setup.

## Fighter settings and appearance

Use **Fighter settings** and **Assistance** for per-fighter numbers and switches. **Restore selected setting** clears an override, and **Save fighter settings** writes the fighter file. **Save appearance** updates only `[menu]` in the central TOML. [Settings reference](SETTINGS_REFERENCE.md)
