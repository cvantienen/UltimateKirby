# Settings reference

## Files and precedence

| File under `sd:/ultimate/kirby_assist/` | Sections |
| --- | --- |
| Optional `templates.toml` | Only `[template.id]` recipe starters |
| `fighters/<profile>.toml` | `[profile.settings]` for overrides and `[profile.slot.id]` for recipes |

The Standard pair uses compiled gameplay defaults. Shared startup and menu preferences are no longer loaded or written. Appearance, the reader (on by default) and [TCP telemetry](TELEMETRY.md) (off by default) are session-only. Only explicitly saved fighter overrides and recipes persist in the selected [fighter file](FIGHTERS.md#roster). Restart Smash after external changes.

## Fighter overrides

**Migration:** Remove `down_tilt_trip_smash` and `kirby_fair1_smash` from shared settings. They are rejected, not aliased. Put their values in `fighters/kirby.toml` under `[kirby.settings]` as `trip_followup` and `fair_followup`, respectively. Both default to true. The session’s Combo follow-ups switch gates both without overwriting either preference.

Use `[profile.settings]` in the matching fighter file. Edit visible values in **Fighter settings**, or use the **Assistance** switches for startup booleans. **Restore selected setting** clears a saved override after you choose **Save fighter settings**. See [fighter reference downloads](FIGHTERS.md#downloads) for supplied values.

Counter numeric fields apply to Lucina. Reflection fields apply to Mr. Game & Watch. Idle crouch fields apply to Kirby. Auto Tilt is one menu switch. The individual tilt-direction keys are file settings.

### Ledge, movement, and spacing

| Key | Purpose | Fallback | Values |
| --- | --- | --- | --- |
| `crouch_range` | Kirby crouch: proximity X | 45 | 0–150 world units |
| `crouch_height` | Kirby crouch: proximity Y | 20 | 0–100 world units |
| `auto_spacing_engagement_range` | Estimated spacing reach along the attack axis | 20 | 0–150 world units |
| `auto_spacing_engagement_height` | Estimated spacing coverage across the attack axis | 12 | 0–100 world units |
| `auto_spacing_poke` | 0 automatic, 1 forward tilt, 2 down tilt, 3 up tilt | 0 | 0–3 |
| `auto_spacing_aerial` | 0 automatic, 1 toward opponent, 2 forward, 3 back, 4 up, 5 down | 0 | 0–5 |

### Grab, guard, and safety

| Key | Purpose | Fallback | Values |
| --- | --- | --- | --- |
| `grab_range` | Grab reach estimate | exact fighter standing grab reach; 0 when unknown (0 cannot be saved) | 1–60 world units |
| `grab_dodge_default` | Grab avoidance at startup | true | true / false |
| `out_of_shield_default` | Automatic grabs at startup | true | true / false |
| `grab_dodge_lookahead` | Grab dodge forecast frames | 6 | 1–8 frames |
| `shield_warning_x` | Shield: warning X | 24 | 0–100 world units |
| `shield_warning_y` | Shield: warning Y | 28 | 0–100 world units |
| `shield_body_half_width` | Shield: body half-width | 6 | 0–40 world units |
| `shield_body_height` | Shield: body height | 18 | 0–60 world units |
| `shield_body_half_depth` | Shield: body half-depth | 6 | 0–40 world units |
| `shield_forecast` | Shield: forecast frames | 5 | 0–10 frames |
| `shield_hold` | Shield: release-tail frames | 4 | 0–20 frames |
| `grab_dodge_padding` | Grab dodge: body padding | 2 | 0–30 world units |
| `grab_dodge_height` | Grab dodge: height tolerance | 8 | 0–60 world units |
| `tech_half_width` | Tech probes: half-width | 2.5 | 0–30 world units |
| `tech_floor_origin` | Tech probes: floor origin Y | 1 | 0–40 world units |
| `tech_wall_low` | Tech probes: low wall Y | 1 | 0–40 world units |
| `tech_wall_mid` | Tech probes: middle wall Y | 3.5 | 0–40 world units |
| `tech_wall_high` | Tech probes: high wall Y | 6 | 0–60 world units |
| `tech_ceiling_origin` | Tech probes: ceiling origin Y | 5 | 0–60 world units |
| `tech_floor_padding` | Tech probes: floor extra reach | 1.5 | 0–15 world units |
| `tech_ceiling_padding` | Tech probes: ceiling extra reach | 2 | 0–15 world units |
| `shield_scan_y` | Shield: depth below you for recovery threats | Shield envelope default | 1–300 world units |
| `auto_grab_close_range` | Shield grab: fallback reach | Derived from available standing reach | 0–150 world units |
| `auto_di_default` | Auto DI (experimental) | false | true / false |
| `auto_sdi_default` | Auto SDI (experimental) | false | true / false |

### Tilt, counter, and reflection

| Key | Purpose | Fallback | Values |
| --- | --- | --- | --- |
| `reflect_default` | Auto-reflect at startup | false | true / false |
| `reflect_startup` | Reflect: startup frames | 6 | 6–30 frames |
| `reflect_margin` | Reflect: early margin | 2 | 0–8 frames |
| `reflect_max_hold` | Reflect: maximum hold frames | 45 | 6–120 frames |
| `reflect_half_width` | Reflect: body half-width | 5 | 1–30 world units |
| `reflect_height` | Reflect: body height | 16 | 1–60 world units |
| `reflect_half_depth` | Reflect: body half-depth | 5 | 1–30 world units |
| `tilt_turn_down` | Auto Tilt direction (down). Configure in TOML | true for Kirby/Yoshi/Lucina; false otherwise | true / false |
| `tilt_turn_forward` | Auto Tilt direction (forward). Configure in TOML | false | true / false |
| `tilt_turn_up` | Auto Tilt direction (up). Configure in TOML | false | true / false |
| `counter_startup` | Counter: startup frames | 6 | 1–30 frames |
| `counter_margin` | Counter: early margin | 2 | 0–10 frames |
| `counter_half_width` | Counter: body half-width | 5 | 1–30 world units |
| `counter_height` | Counter: body height | 16 | 1–60 world units |
| `counter_half_depth` | Counter: body half-depth | 5 | 1–30 world units |
| `trip_followup` | Kirby: confirmed trip follow-up | true | true / false |
| `fair_followup` | Kirby: first-hit forward air follow-up | true | true / false |
| `counter_aim_after_activation` | Counter: aim after activation | false | true / false |

## Appearance

The editor uses up to 120% of panel width and 110% of panel height, capped at the display size.

Adjust appearance in the menu. Numeric values are clamped. These are runtime controls, not TOML keys.

| Key | Type / accepted bounds |
| --- | --- |
| `theme` | Integer 0–4 in order from Dracula through Monokai, Nord, Solarized Dark and High contrast |
| `scale` | Integer 50–200 |
| `text_size` | Integer 12–24 |
| `anchor` | Integer 0–4: top-left, top-right, bottom-left, bottom-right, center |
| `offset_x`, `offset_y` | Integer 0–40 |
| `opacity` | Integer 35–100 |
| `width` | Integer 240–1200 |
| `height` | Integer 360–680 |
| `position_x` | Integer 0–800 |
| `position_y` | Integer 0–360 |
| `rounding` | Integer 0–24 |

## Migration

Back up the old installation. Keep `fighters/<profile>.toml`. Copy only `[template.id]` tables from `configs.toml` to optional `templates.toml` under `sd:/ultimate/kirby_assist/`. Do not copy `[settings]` or `[menu]`: neither table is supported. An old `configs.toml` is ignored and can be removed after backup. No file is needed if you have no shared templates. Validate the local folder before transferring it:

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
```

### Removed compatibility

Remove `tech_debug`, `ledge_throw_outward`, `auto_defense_lead_frames` and obsolete built-ins such as `short_hop`. A short hop is available as a recipe action. Bind manual recipes to supported fighter slots.


| Older item | Current path |
| --- | --- |
| `config.toml`, `config.txt`, `menu.json`, combined `sequences.txt` | Move supported fighter tables manually and [replace retired recipe spellings](SEQUENCE_SYNTAX_CHEATSHEET.md#migrating-older-recipes) |
| `control_layout = "brother"` | Use `"default"` and match the [controller bindings](CONTROLS.md#controller-layouts) |
| `auto_walk_spacing_percent` | Remove this unsupported setting |
| `npad_id` | Use the compiled controller selection |
| `auto_turn_tilit_active`, `auto_turn_tilts_active`, `auto_turn_tilts` | Use the Auto Tilt switch and per-fighter direction settings |
| `shield_scan_x`, `auto_spacing_ground_retreat_stick` | Older fighter keys can load but have no effect. Use the current warning/retreat fields |
| Old compiled ledge movement keys, `auto_spacing_minimum_distance`, `auto_spacing_air_retreat_stick`, `auto_spacing_retreat_forecast` and `auto_spacing_bait_interval` | Remove these obsolete overrides. Use the current engagement estimates and attack selectors |
| Ledge toggle, universally enabled Auto Defense, Fastest Punish, Auto-Parry | Remove retired settings and use the relevant [current assist](ASSISTS.md) |
| `builtin = "auto_spacing"` or `"auto_spacing_toggle"` | Use `l_mode_swap` and hold L |
| Numeric priority or long-form reaction records, `auto_grab`, and vulnerable-ledge punish | Use the [supported events and ranges](ASSISTS.md#reaction-rules) |
| Old logging switches and capture strides | Remove these keys. Use **Telemetry** for session controls |

Check the complete file before syncing. The [host validator](SEQUENCE_SYNTAX_CHEATSHEET.md#validate-a-file) uses the runtime parser.
