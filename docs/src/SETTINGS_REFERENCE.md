# Settings reference

## Files and precedence

| File under `sd:/ultimate/kirby_assist/` | Sections |
| --- | --- |
| Optional `config.toml` | `[menu]` for appearance and `assistance_enabled` |
| Optional `templates.toml` | Only `[template.id]` recipe starters |
| `fighters/<profile>.toml` | `[profile.settings]` for overrides and `[profile.slot.id]` for recipes |

**Menu settings → L + L3** or **Menu settings → Save settings** saves shared preferences in `sd:/ultimate/kirby_assist/config.toml`. Other TOML values are retained; formatting and comments may change. The previous file is backed up as `config.toml.menu.bak`. A missing file uses defaults. A read or parse error leaves assistance off; correct the file before retrying. The reader starts on and [TCP telemetry](TELEMETRY.md) starts off. Save fighter overrides and recipes separately in the selected [fighter file](FIGHTERS.md#roster). Restart Smash after external changes.

## Fighter overrides

**Migration:** Remove `down_tilt_trip_smash` and `kirby_fair1_smash` from shared settings. They are rejected, not aliased. Put their values in `fighters/kirby.toml` under `[kirby.settings]` as `trip_followup` and `fair_followup`, respectively. Both default to true. The session’s Combo follow-ups switch gates both without overwriting either preference.

Use `[profile.settings]` in the matching fighter file. Edit visible values in **Fighter settings**, or use the **Assistance** switches for startup booleans. **Reset value** clears a saved override after you choose **Save fighter**. See [fighter reference downloads](FIGHTERS.md#downloads) for supplied values.

Idle crouch is opt-in for every fighter and starts off. Crouch proximity requires measured volumes. Auto Tilt has one menu switch; any fighter can set the three turn directions in TOML. Only Kirby can use `trip_followup` and `fair_followup`.

**Migrate before loading:** Delete `grab_range`, `auto_grab_close_range`, `grab_dodge_padding`, `grab_dodge_height`, `shield_body_*`, `tech_*`, `crouch_range`, `crouch_height`, `auto_spacing_engagement_*`, `counter_*` and `reflect_*` from fighter settings. The parser rejects these keys; do not replace them with zeros. Use the matched pair of plugins. Keep recipe-specific strategy limits and manual `down_special` actions. Geometry is not a preference. Missing evidence blocks only the dependent prediction.

### Ledge, movement, and spacing

| Key | Purpose | Fallback | Values |
| --- | --- | --- | --- |
| `auto_spacing_poke` | 0 automatic, 1 forward tilt, 2 down tilt, 3 up tilt | 0 | 0–3 |
| `auto_spacing_aerial` | 0 automatic, 1 toward opponent, 2 forward, 3 back, 4 up, 5 down | 0 | 0–5 |

### Grab, guard, and safety

| Key | Purpose | Fallback | Values |
| --- | --- | --- | --- |
| `grab_dodge_default` | Grab avoidance at startup | true | true / false |
| `out_of_shield_default` | Automatic grabs at startup | true | true / false |
| `grab_dodge_lookahead` | Grab dodge forecast frames | 6 | 1–8 frames |
| `shield_forecast` | Shield and spacing scan before adding [effective input delay](ASSISTS.md#spacing-and-attack-timing) | 5 | 0–10 frames; 0 checks current overlap only |
| `shield_hold` | Shield: release-tail frames | 0 | 0–20 frames |
| `auto_di_default` | Auto DI (experimental) | true | true / false |
| `auto_sdi_default` | Auto SDI (experimental) | true | true / false |

### Tilt and Kirby follow-ups

| Key | Purpose | Fallback | Values |
| --- | --- | --- | --- |
| `tilt_turn_down` | Auto Tilt direction (down). Configure in TOML | false (enabled in the supplied Kirby and Lucina files) | true / false |
| `tilt_turn_forward` | Auto Tilt direction (forward). Configure in TOML | false | true / false |
| `tilt_turn_up` | Auto Tilt direction (up). Configure in TOML | false (enabled in the supplied Lucina file) | true / false |
| `trip_followup` | Kirby: confirmed trip follow-up | true | true / false |
| `fair_followup` | Kirby: first-hit forward air follow-up | true | true / false |

## Appearance

The editor uses up to 120% of panel width and 110% of panel height, capped at the display size.

Adjust appearance in the menu. Numeric values in `[menu]` are clamped. Set `assistance_enabled = false` for menu and telemetry without gameplay assistance (default `true`).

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

Back up the old installation. Keep `fighters/<profile>.toml`. Copy only `[template.id]` tables from `configs.toml` to optional `templates.toml` under `sd:/ultimate/kirby_assist/`. The old plural `configs.toml` is ignored. Save appearance from the menu to create the singular `config.toml`. Validate the local fighter folder before transferring it:

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
```

### Removed compatibility

Remove `tech_debug`, `ledge_throw_outward`, `auto_defense_lead_frames` and obsolete built-ins such as `short_hop`. A short hop is available as a recipe action. Bind manual recipes to supported fighter slots.


| Older item | Current path |
| --- | --- |
| Legacy fighter tables in `config.toml`, `config.txt`, `menu.json`, combined `sequences.txt` | Move supported fighter tables manually and [replace retired recipe spellings](SEQUENCE_SYNTAX_CHEATSHEET.md#migrating-older-recipes) |
| `control_layout = "brother"` | Use `"default"` and match the [controller bindings](CONTROLS.md#controller-layouts) |
| `auto_walk_spacing_percent` | Remove this unsupported setting |
| `npad_id` | Use the compiled controller selection |
| `auto_turn_tilit_active`, `auto_turn_tilts_active`, `auto_turn_tilts` | Use the Auto Tilt switch and per-fighter direction settings |
| `shield_scan_x`, `auto_spacing_ground_retreat_stick` | Older fighter keys can load but have no effect. Use the current warning/retreat fields |
| Old compiled ledge movement keys, `auto_spacing_minimum_distance`, `auto_spacing_air_retreat_stick`, `auto_spacing_retreat_forecast` and `auto_spacing_bait_interval` | Remove these obsolete overrides. Use the attack selectors |
| Ledge toggle, universally enabled Auto Defense, Fastest Punish, Auto-Parry | Remove retired settings and use the relevant [current assist](ASSISTS.md) |
| `builtin = "auto_spacing"` or `"auto_spacing_toggle"` | Use `l_mode_swap` and hold L |
| Numeric priority or long-form reaction records, `auto_grab`, and vulnerable-ledge punish | Use the [supported events and ranges](ASSISTS.md#reaction-rules) |
| Old logging switches and capture strides | Remove these keys. Use **Connections** for session controls |

Check the complete file before syncing. The [host validator](SEQUENCE_SYNTAX_CHEATSHEET.md#validate-a-file) uses the runtime parser.
