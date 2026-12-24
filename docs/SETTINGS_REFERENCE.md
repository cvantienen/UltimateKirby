# Settings reference

## Files and precedence

| File under `sd:/ultimate/kirby_assist/` | Sections |
| --- | --- |
| `configs.toml` | `[settings]` for shared startup, `[menu]` for appearance, and `[template.id]` for editor starters |
| `fighters/<profile>.toml` | `[profile.settings]` for overrides and `[profile.slot.id]` for recipes |

The shipped configuration has one `configs.toml` and one file per registered fighter under `deployment/ultimate/kirby_assist/fighters/`. The Switch reads shared gameplay settings and menu appearance together at startup. Missing shared values use Rust defaults. A fighter file only needs `[profile.settings]` for overrides; omit it to inherit defaults. Never copy `[settings]` or `[menu]` into a fighter file.

Look up [exact profile IDs](FIGHTERS.md#roster). Local menu choices can change the current session. Save appearance updates `[menu]` in `configs.toml`; fighter settings and recipe saves update only the selected fighter’s TOML. Restart Smash after external changes.

## Shared startup settings

Types are TOML booleans, quoted strings, or numbers. Defaults below are Rust fallbacks. Installed values can differ.

| Key | Fallback | Values or effect |
| --- | --- | --- |
| `enabled` | true | Allows controller assistance. Menu and recording have separate gates |
| `player_index` | 0 | Local physical controller index, 0–7 |
| `control_layout` | `default` | Only `"default"` is accepted. [Controller bindings](CONTROLS.md#controller-layouts) |
| `decision_trace_enabled` | false | Keeps recent decisions and timing in memory. Diagnostic also reports decisions over Skyline |
| `battle_log_enabled` | true | Binary recording |
| `battle_log_stream_enabled` | true for empty/new configurations; false if omitted in existing nonempty documents | Allow the writer to save sealed recording chunks during play |
| `battle_log_max_mib` | 18 | Recorder budget, 1–24 MiB |
| `takeover` | false | Allows the relevant raw mash or tech helper to release owned physical inputs |
| `sequence_input_delay_frames` | 0 | Known controller delay for acquisition and prediction, 0–120 frames |
| `auto_mash`, `auto_tech`, `auto_di`, `auto_sdi` | false | Independent startup switches |
| `tech_lookahead_frames` | 5 | Prediction horizon, 1–5 frames |
| `tech_cooldown_frames` | 40 | Unsigned frame count, 0–65535 |
| `auto_di_mode` | `survival` | `survival`, `adaptive`, or `escape` |
| `auto_di_survival_speed` | 3 | Threshold, 0.1–30 |
| `auto_spot_dodge` | true | Grab avoidance startup preference |
| `auto_turn_tilts_c_stick_tilt_mapping` | true | Set false for a non-tilt C-stick. Spacing then uses A with a partial left-stick deflection on the ground |
| `ledge_drop_defense` | true | Enable ledge drop defense |
| `ledge_trap` | false | Base ledge setting. The in-match Ledge helper uses held L |
| `turbo_walk_strength` | 0.45 | Turbo creep stick strength, 0.05–0.6 |

Both builds use these settings. [Diagnostic](BUILD.md#diagnostic-build) adds Skyline logging.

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

Use `[menu]` in `configs.toml`. Numeric values are clamped. **Save appearance** updates this section while preserving shared settings and templates.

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

Startup and menu saves use only split TOML. To convert an older installation, copy its legacy files to a separate local directory. From the repository root, choose a **new** output directory and run:

```sh
cargo run --offline --manifest-path crates/kirby_assist_core/Cargo.toml --bin validate_sequences -- --migrate ./old-settings ./converted-settings
```

The importer reads `sequences.txt` (including `[universal.settings]`), `config.txt` (flat settings), `config.toml` (flat settings or shared sections), and `menu.json` (appearance object) when present. It validates all files before writing, rejects conflicting preferences, and verifies the new TOML files. Legacy settings without an explicit streaming preference keep idle-only recording. Unsupported keys or recipes require manual correction on a copy. Formatting and comments are not migrated.

Keep the originals. Do not install partial output after an error. Compare the verified output with any existing `configs.toml` and `fighters/` files and merge your desired settings before transferring. The importer does not read or replace existing split configurations.

### Removed compatibility

Remove `tech_debug`, `ledge_throw_outward`, `auto_defense_lead_frames` and obsolete built-ins such as `short_hop`. A short hop is available as a recipe action. Bind manual recipes to supported fighter slots.


| Older item | Current path |
| --- | --- |
| `config.toml`, `config.txt`, `menu.json`, combined `sequences.txt` | Use the offline importer above and [replace retired recipe spellings](SEQUENCE_SYNTAX_CHEATSHEET.md#migrating-older-recipes) |
| `control_layout = "brother"` | Use `"default"` and match the [controller bindings](CONTROLS.md#controller-layouts) |
| `auto_walk_spacing_percent` | Remove this unsupported setting |
| `npad_id` | Use `player_index` |
| `auto_turn_tilit_active`, `auto_turn_tilts_active`, `auto_turn_tilts` | Use the Auto Tilt switch and per-fighter direction settings |
| `shield_scan_x`, `auto_spacing_ground_retreat_stick` | Older fighter keys can load but have no effect. Use the current warning/retreat fields |
| Old compiled ledge movement keys, `auto_spacing_minimum_distance`, `auto_spacing_air_retreat_stick`, `auto_spacing_retreat_forecast` and `auto_spacing_bait_interval` | Remove these obsolete overrides. Use the current engagement estimates and attack selectors |
| Ledge toggle, universally enabled Auto Defense, Fastest Punish, Auto-Parry | Remove retired settings and use the relevant [current assist](ASSISTS.md) |
| `builtin = "auto_spacing"` or `"auto_spacing_toggle"` | Use `l_mode_swap` and hold L |
| Numeric priority or long-form reaction records, `auto_grab`, and vulnerable-ledge punish | Use the [supported events and ranges](ASSISTS.md#reaction-rules) |
| `diagnostic_live_execution`, `diagnostic_additional_systems` | Remove these keys. Use shared settings |
| Old `diagnostic_*_enabled` switches | Ignored. Use `enabled` and `battle_log_enabled` in both builds |
| `battle_log_detail_stride`, `diagnostic_collision_stride` | Ignored. Each accepted capture includes available details |

Check the complete file before syncing. The [host validator](SEQUENCE_SYNTAX_CHEATSHEET.md#validate-a-file) uses the runtime parser.
