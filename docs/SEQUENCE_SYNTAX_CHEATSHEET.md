# Sequence syntax

Recipes describe ordered controller inputs and checks. Use [Controls and editor](CONTROLS.md#edit-and-save-a-recipe) to author them in-game or edit the fighter TOML directly.

```toml
[kirby.neutral.practice_nair]
name = "Practice Nair"
start_delay = 0
actions = "short_hop:1, wait:5, nair:4"
```

Place fighter sections in `fighters/<profile>.toml` using the exact [profile ID](FIGHTERS.md#roster). Manual ledge rows are `neutral`, `jump`, `roll`, `attack`, and `drop`. Button rows are `x`, `y`, `l3`, `r3`, `dpad_up`, `dpad_down`, `dpad_left`, and `dpad_right`. Keep `actions` on one quoted line with comma-separated tokens. Use nonempty action tokens and keep `#` outside values.

A press followed by the same held button is one continuous press unless a release separates them. For two distinct presses, use `press:a:1, wait:1, press:a:1`. Holds spend native progress and they do not encode move startup or recovery.

## Sequence properties

| Key | Accepted values / default | Meaning |
| --- | --- | --- |
| `name` / `label` | Optional TOML string, 1–64 UTF-8 bytes | Menu label; avoid control characters and `#` |
| `start_delay` | **Required** for action recipes/templates; integer 0–3600 | Explicit initial delay; 0 begins immediately |
| `actions` | Required TOML string of comma-separated actions | At most **32 expanded actions**; some aliases expand into several steps |
| `default` | `true` / `false`; false | Startup choice; at most one true per fighter/slot |
| `timeout` | Integer 1–3600; 3600 | Total native-progress sequence timeout |
| `spatial_timeout` | Integer 1–3600; 60 | Timeout for supported spatial/range steps |
| `ground_only` | `true` / `false`; false | Stop when airborne; automatic direct Up-B has its existing tracking exception |
| `while_held` | `true` / `false`; false | Supported held-button playback; Auto-react responses are one committed execution |
| `reaction` | `EVENT:MAX_X:MAX_Y` for a supported event. Omit for a manual recipe | Observation trigger and distance limits |
| `builtin` | See button assignments below | Select a native input helper on a button row; no actions, active reaction, loop, ground-only flag or nonzero delay |
| `mode`, `activation` | Compatibility metadata | Use current button built-ins or authored actions |

## Parameters

| Parameter | Meaning / valid values |
| --- | --- |
| `F` | Input-hold duration, normally integer 1–255. It is not move startup, recovery or guaranteed animation duration |
| `WAIT` | Integer 0–255; 0 checks immediately, positive values explicitly wait for a condition |
| `X`, `Y` / `LX`, `LY` | Left-stick axes −1 through 1; Y positive = up |
| `RX`, `RY` | Right-stick axes −1 through 1 |
| `S` | Stick strength, not a native speed change. Decimal `0.5` or percentage `50%`; each action's bounds are listed below |
| `UNITS`, `GAP`, `OFFSET` | Game-world distances, not frames or pixels |
| `DIR` | `opponent`, `away_from_opponent`, `facing`, `backward`, `ledge`, `inward`, `outward`, `saved_ledge`, `away_from_ledge` |
| `REF` | `screen`, `facing`, `opponent`; changes horizontal reference only |
| `BUTTONS` | `a`, `b`, `x`, `y`, `l`, `r`, `zl`, `zr`; combine with `+`, e.g. `a+x` |

## Literal inputs

| Syntax | Example | Behavior |
| --- | --- | --- |
| `press:BUTTONS[:F]` | `actions = "press:a+x:4"` | Buttons with neutral stick; default F=1 |
| `hold:BUTTONS[:F]` | `actions = "hold:zr:4"` | Same timed input semantics as press; use explicit duration |
| `a[:F]`, `b[:F]`, `x[:F]`, `y[:F]`, `l[:F]`, `r[:F]`, `zl[:F]`, `zr[:F]` | `actions = "zr:4"` | Individual canonical button; default F=1 |
| `input:BUTTONS:X:Y:F` | `actions = "input:r:0:0:4"` | Absolute screen-relative left stick |
| `facing_input:BUTTONS:X:Y:F` | `actions = "facing_input:a:1:0:4"` | X relative to facing at step entry |
| `opponent_input:BUTTONS:X:Y:F` | `actions = "opponent_input:a:1:0:4"` | X relative to current target side at entry; needs a fresh target |
| `controller_input:BUTTONS:LX:LY:RX:RY:F[:LEFT_REF[:RIGHT_REF]]` | `actions = "controller_input:a+b:0.5:0:-1:0:4:opponent:facing"` | Both sticks plus buttons; omitted references are `screen` |
| `stick:X:Y:F` | `actions = "stick:-0.5:0:4"` | Left stick only, absolute screen direction |
| `cstick:X:Y:F` | `actions = "cstick:0:1:4"` | Right-stick input |
| `tap:BUTTONS:X:Y:HOLD:GAP:TOTAL` | `actions = "tap:a:0:0:1:2:12"` | Repeated pulses; HOLD/GAP 1–255, TOTAL 1–3600 |
| `wait[:F]` / `release[:F]` | `actions = "wait:4"` | Neutral/released sequence input; default 1; 0 is accepted as an immediate step |
| `hold_until_manual:BUTTONS:X:Y` | `actions = "hold_until_manual:a:0:0"` | Nonempty held buttons until manual takeover; no F parameter |
| `facing_hold_until_manual:BUTTONS:X:Y` | `actions = "facing_hold_until_manual:a:1:0"` | Same, with facing-relative X |
| `shield_until_manual` | `actions = "shield_until_manual"` | Grounded shield until manual takeover |
| `shield_until_block:F` | `actions = "shield_until_block:90"` | Hold shield for the hit/block handoff, bounded by F |

Left and right stick horizontal references are independent. A zero-frame literal shield hold in compatibility input uses its existing until-manual behavior. Use the named `shield_until_manual` action for a new recipe.

## Attacks, jumps, and dodges

| Canonical action and aliases | Example | Input / restriction |
| --- | --- | --- |
| `jab`, `attack` | `actions = "jab:4"` | Neutral A |
| `forward_tilt`, `f_tilt`, `ftilt` | `actions = "forward_tilt:4"` | A with 0.6 forward stick before S scaling |
| `up_tilt`, `u_tilt`, `utilt` | `actions = "up_tilt:4"` | A with 0.6 up stick |
| `down_tilt`, `d_tilt`, `dtilt` | `actions = "down_tilt:4"` | A with 0.6 down stick |
| `forward_smash`, `f_smash`, `fsmash` | `actions = "forward_smash:4"` | A with full forward stick |
| `up_smash`, `u_smash`, `usmash` | `actions = "up_smash:4"` | A with full up stick |
| `down_smash`, `d_smash`, `dsmash` | `actions = "down_smash:4"` | A with full down stick |
| `nair`, `neutral_air`, `neutral_aerial` | `actions = "nair:4"` | Neutral A; requires appropriate airborne state for Nair |
| `fair`, `forward_air`, `forward_aerial` | `actions = "fair:4"` | Forward A |
| `bair`, `back_air`, `back_aerial` | `actions = "bair:4"` | Backward A |
| `uair`, `up_air`, `up_aerial` | `actions = "uair:4"` | Up A |
| `dair`, `down_air`, `down_aerial` | `actions = "dair:4"` | Down A |
| `neutral_special`, `neutral_b`, `special` | `actions = "neutral_special:4"` | Neutral B |
| `side_special`, `side_b` | `actions = "side_b:4"` | Forward B |
| `up_special`, `up_b`, `final_cutter` | `actions = "up_b:4"` | Up B; native character/state determines the special |
| `down_special`, `down_b`, `stone` | `actions = "down_b:4"` | Down B |
| `short_hop`, `shorthop`, `jump` | `actions = "short_hop:1"` | X pulse; actual jump height depends on native input duration/state |
| `full_hop`, `fullhop` | `actions = "full_hop:4"` | Explicit F is required; the name alone is invalid |
| `shield` | `actions = "shield:4"` | ZR |
| `dash` | `actions = "dash:1"` | Full forward stick, no attack |
| `crouch`, `fast_fall` | `actions = "fast_fall:4"` | Down stick; fast-fall requires native aerial eligibility |
| `roll_forward` | `actions = "roll_forward:4"` | Shield + forward stick |
| `roll_backward` | `actions = "roll_backward:4"` | Shield + backward stick |
| `spot_dodge` | `actions = "spot_dodge:4"` | Shield + down stick |
| `air_dodge` | `actions = "air_dodge:4"` | Neutral shield input; requires appropriate airborne state |
| `dash_attack:DASH_F[:ATTACK_F]`, `dashattack` | `actions = "dash_attack:1:4"` | Two expanded steps: dash then forward A; default durations 1 / 1 |
| `short_hop_nair`, `short_hop_fair`, `short_hop_bair`, `short_hop_uair`, `short_hop_dair` | `actions = "short_hop_bair:4"` | Simultaneous X + directional A, not a separate delayed aerial |
| `short_hop_neutral_air`, `short_hop_forward_air`, `short_hop_back_air`, `short_hop_up_air`, `short_hop_down_air` | `actions = "short_hop_neutral_air:4"` | Long-name paired aliases; `shorthop_` prefix is also accepted |
| `turnaround_ACTION` / `turn_around_ACTION` | `actions = "turnaround_short_hop_nair:4"` | Prepends `face:backward` to a supported shortcut; consumes another expanded step |

## Facing, movement, and range

| Syntax | Example | Limits / behavior |
| --- | --- | --- |
| `face:DIR` | `actions = "face:away_from_opponent"` | Instant if already facing correctly; otherwise inputs a turn until facing matches or spatial timeout |
| `face_DIR` | `actions = "face_opponent"` | Underscore alias for `face:DIR` |
| `walk:DIR:UNITS:S[:GAP]` | `actions = "walk:opponent:8:50%:1"` | UNITS 0–100; S 0.1–0.95; optional GAP 0–60 only with `opponent` |
| `run:DIR:UNITS` | `actions = "run:opponent:8"` | UNITS 0–100; distance completion, not a frame count |
| `drift:DIR:S:F`, `drift_for` | `actions = "drift:opponent:1:69"` | S 0–1; timed horizontal stick, not a distance target |
| `walk_to_opponent:S:F:GAP` | `actions = "walk_to_opponent:50%:30:10"` | S 0.1–0.95; GAP 0–60; stops on reaching the gap or duration |
| `drift_to_opponent:S:F:GAP` | `actions = "drift_to_opponent:0.5:12:3"` | Air approach; S 0.1–1; GAP 0–60 |
| `chase_if_far:GAP:S:F` | `actions = "chase_if_far:10:1:14"` | GAP 0–100, S 0–1; skip if already near, otherwise timed chase |
| `run_to_ledge:OFFSET:S[:TOLERANCE[:BRAKE[:MAX_F]]]` | `actions = "run_to_ledge:15:1:1:6:180"` | OFFSET 0–200 inward; S 0.3–1; tolerance 0–20 (default 1); brake 0–100 (default 6); MAX_F 1–3600 (default 180) |
| `range:ignore` | `actions = "range:ignore, press:r:4"` | No distance restriction |
| `range:N` | `actions = "range:12, press:r:4"` | N 0–60 horizontal units; can wait up to spatial timeout |
| `range:fighter_range` | `actions = "range:fighter_range, press:r:4"` | Can wait for this fighter's configured standing grab reach |
| `range:fighter_range_instant` | `actions = "range:fighter_range_instant, press:r:4"` | Fresh target required; cancel immediately if outside standing reach |
| `grab` / `grab:ignore` | `actions = "grab"` | One-frame R input, no range check |
| `grab:N` | `actions = "grab:12"` | Waiting horizontal range check (0–60), then one-frame R |
| `grab:fighter_range` | `actions = "grab:fighter_range"` | Waiting fighter-range check, then one-frame R |
| `grab:fighter_range_instant` | `actions = "grab:fighter_range_instant"` | Immediate fighter-range check, then one-frame R |

## Conditions and waits

| Syntax | Example | Meaning |
| --- | --- | --- |
| `check:CONDITION[:WAIT]` | `actions = "check:enemy_in_front:0, press:r:4"` | Boolean condition; WAIT omitted = 0 |
| `check:enemy_within:DISTANCE[:WAIT]` | `actions = "check:enemy_within:20:0, press:r:4"` | Horizontal separation at most DISTANCE, 0–100 |
| `check:enemy_outside:DISTANCE[:WAIT]` | `actions = "check:enemy_outside:20:0, shield:4"` | Horizontal separation at least DISTANCE; 0–100 (inclusive) |
| `enemy_y_within` / `enemy_y_outside` | `actions = "check:enemy_y_within:12:0, shield:4"` | Absolute vertical gap at most / at least the threshold |
| `enemy_next_x_within` / `enemy_next_x_outside` | `actions = "check:enemy_next_x_outside:10:0, shield:4"` | Absolute horizontal gap after one frame of relative motion, including crossovers |
| `require:CONDITION[:WAIT]` | `actions = "require:self_grounded:0, shield:4"` | Alias for check; distance conditions keep the distance argument |

Boolean conditions are `self_grounded`, `self_airborne`, `enemy_grounded`, `enemy_airborne`, `enemy_shielding`, `enemy_not_shielding`, `enemy_in_front`, and `enemy_behind`. A failed immediate check cancels the remaining tape. A positive wait spends up to the specified native frames.

## Facing branches

| Token | Meaning |
| --- | --- |
| `if_facing_opponent` | Execute the block when facing the observed opponent |
| `if_back_to_opponent` | Execute the block when facing away from the opponent |
| `if_facing_ledge` | Execute when facing the saved ledge at sequence start; needs a ledge anchor |
| `if_back_to_ledge` | Execute when facing away from the saved ledge at sequence start |
| `else_facing` | Optional opposite branch; at most one per block |
| `end_facing` | Required closing token |

Use one optional else per block. Blocks cannot nest. Branches choose inputs without turning the fighter. Use `face:DIR` for an explicit turn.

```toml
actions = "if_facing_opponent, press:r:4, else_facing, up_b:4, end_facing"
```

## Reaction recipes

Add `reaction = "EVENT:MAX_X:MAX_Y"` to associate one tape with a supported automatic event. See [reaction rules](ASSISTS.md#reaction-rules) for the six events and their admission. Omit `reaction` for manual choices.

```toml
[bowser.roll.practice_reaction]
name = "Practice roll response"
start_delay = 0
reaction = "auto_roll:40:12"
actions = "up_b:4, drift:opponent:1:69"
```

The editor exposes the selected event's maximum X distance, height, and response tape. Legacy priority, side, minimum-range, and long-form reaction fields are rejected.

## Button assignments and templates

```toml
[yoshi.x.practice_hop]
name = "Short hop"
start_delay = 0
actions = "short_hop:1"
default = true
```

A button recipe can set `while_held = true` to repeat its tape. For a built-in, use `builtin = "normal"`, `"ledge_trump"`, `"l_mode_swap"`, or `"counter_hold"`. Default uses stable ID `__normal_button`. Omit actions and active reaction/loop settings from a built-in entry. Older compatible `ledge_assist`, `turbo_teabag`, and `counter_toggle` entries still load. [Controls](CONTROLS.md#controller-layouts)

Put generic recipe starters in `configs.toml`. Use **Step tools → Copy recipe / use template…** to apply one to a fighter. Templates can hold timings, actions and `ground_only`. Keep default, mode, built-in, active reaction, and held-loop out of a template.

```toml
[template.quick_shield]
name = "Four-frame shield"
start_delay = 0
actions = "shield:4"
```

## Parser aliases

Directions toward the opponent include `enemy`, `toward`, `towards`, `toward_opponent`, `towards_opponent`, `toward_enemy` and `towards_enemy`. Use `away_from_enemy` for the opposite direction. The alias `back` uses your fighter’s facing. The pair `toward_saved_ledge` and `away_from_saved_ledge` uses the stored ledge position.

Use `none` or `0` for a neutral button mask. A grab range of `no_range_check` or `unverified` skips verification. Both `range_verified` and `verified` select the fighter range. Prefix supported aerial shortcuts with `short_hop_`. The turn prefixes are `turnaround_` and `turn_around_`.

The reaction tokens are `off`, `auto_roll`, `auto_spot_dodge`, `auto_air_dodge`, `auto_shield_grab`, `auto_grab_dodged`, `auto_shield_backup`. Omit `reaction` for a manual entry, or use `reaction = "off:30:12"`. Every explicit reaction value requires an event and horizontal and vertical limits, including `off`. See [reaction rules](ASSISTS.md#reaction-rules).

## Shared keys

Use these in `[settings]` in `configs.toml`. The installed values may override the fallback column.

| Key | Fallback | Values or effect |
| --- | --- | --- |
| `enabled` | true | Startup hook enablement |
| `player_index` | 0 | Local physical controller index, 0–7 |
| `control_layout` | `default` | `default` or `brother` |
| `decision_trace_enabled` | false | In-memory timing and mapped-input feedback |
| `battle_log_enabled` | true | Binary recording |
| `battle_log_stream_enabled` | false | Request recording streaming |
| `battle_log_detail_stride` | 60 | Positive integer interval between detail samples |
| `diagnostic_collision_stride` | 60 | Positive integer interval between diagnostic collision samples |
| `battle_log_max_mib` | 18 | Recorder budget, 1–24 MiB |
| `takeover` | false | Allows the relevant raw mash or tech helper to release owned physical inputs |
| `sequence_input_delay_frames` | 0 | Known controller delay for acquisition and prediction, 0–120 frames |
| `auto_mash`, `auto_tech`, `auto_di`, `auto_sdi` | false | Independent startup switches |
| `tech_lookahead_frames` | 3 | Prediction horizon, 1–5 frames |
| `tech_cooldown_frames` | 40 | Unsigned frame count, 0–65535 |
| `auto_di_mode` | `survival` | `survival`, `adaptive`, or `escape` |
| `auto_di_survival_speed` | 3 | Threshold, 0.1–30 |
| `auto_spot_dodge` | true | Grab avoidance startup preference |
| `auto_turn_tilts_active` | false | Enables the shared tilt-direction override |
| `auto_turn_tilts` | off | Directions such as `"down,forward,up"` or `"none"` |
| `auto_turn_tilts_c_stick_tilt_mapping` | true | Set false for a non-tilt C-stick. Spacing then uses A with a partial left-stick deflection on the ground |
| `down_tilt_trip_smash`, `kirby_fair1_smash` | true | Enable the supported Kirby follow-ups |
| `autopilot_shield`, `ledge_drop_defense`, `auto_walk` | true | Ledge shield/drop behavior and held-mode manual movement cap |
| `ledge_trap` | false | Base ledge setting. The in-match Ledge helper uses held L |
| `auto_walk_ledge_percent`, `auto_walk_spacing_percent` | 35, 49 | Ledge manual stick cap, 0–100%. The shared spacing percentage is accepted for compatibility and does not set automatic walk speed. |
| `ledge_stand_distance` | 8 | Stance reference, 2–15 units |
| `ledge_grab_button` | `R` | Legacy compatibility key: only `"R"` is accepted; it has no effect and Save appearance removes it |
| `turbo_walk_strength` | 0.45 | Turbo creep stick strength, 0.05–0.6 |

The [Diagnostic build](BUILD.md#diagnostic-build) has five boolean gates. They default to false.

| Key | Enables |
| --- | --- |
| `diagnostic_assistance_enabled` | Assistance |
| `diagnostic_menu_enabled` | Menu |
| `diagnostic_master_switch_enabled` | Master switch |
| `diagnostic_recording_enabled` | Recording |
| `diagnostic_attack_tracking_enabled` | Attack tracking |

## Fighter setting bounds

Use the matching profile’s settings section. Check [settings](SETTINGS_REFERENCE.md#fighter-overrides) for defaults and selector numbers.

| Fighter key | Accepted range | Purpose |
| --- | --- | --- |
| `grab_range` | 1–60 | Grab reach estimate |
| `stand_distance` | 1–150 | Auto Walk — ledge stop distance (units) |
| `grab_dodge_default` | `true` / `false` | Grab avoidance at startup |
| `out_of_shield_default` | `true` / `false` | Out of Shield at startup |
| `grab_dodge_lookahead` | 1–8 | Grab dodge forecast frames |
| `shield_warning_x` | 0–100 | Shield — horizontal warning gap (units) |
| `shield_warning_y` | 0–100 | Shield — vertical warning gap (units) |
| `shield_body_half_width` | 0–40 | Shield — body half-width |
| `shield_body_height` | 0–60 | Shield — body height |
| `shield_body_half_depth` | 0–40 | Shield — body half-depth |
| `shield_forecast` | 0–10 | Shield — forecast frames |
| `shield_hold` | 0–20 | Shield — release-tail frames |
| `grab_dodge_padding` | 0–30 | Grab dodge — body padding |
| `grab_dodge_height` | 0–60 | Grab dodge — height tolerance |
| `tech_half_width` | 0–30 | Tech probes — half-width |
| `tech_floor_origin` | 0–40 | Tech probes — floor origin Y |
| `tech_wall_low` | 0–40 | Tech probes — low wall Y |
| `tech_wall_mid` | 0–40 | Tech probes — middle wall Y |
| `tech_wall_high` | 0–60 | Tech probes — high wall Y |
| `tech_ceiling_origin` | 0–60 | Tech probes — ceiling origin Y |
| `tech_floor_padding` | 0–15 | Tech probes — floor extra reach |
| `tech_ceiling_padding` | 0–15 | Tech probes — ceiling extra reach |
| `crouch_range` | 0–150 | Kirby crouch — horizontal opponent gap (units) |
| `crouch_height` | 0–100 | Kirby crouch — vertical opponent gap (units) |
| `shield_scan_y` | 1–300 | Shield — recovery depth below you (units) |
| `auto_grab_close_range` | 0–150 | Shield grab — fallback range |
| `reflect_default` | `true` / `false` | Auto-reflect at startup |
| `reflect_startup` | 6–30 | Reflect — startup frames |
| `reflect_margin` | 0–8 | Reflect — early margin |
| `reflect_max_hold` | 6–120 | Reflect — maximum hold frames |
| `reflect_half_width` | 1–30 | Reflect — body half-width |
| `reflect_height` | 1–60 | Reflect — body height |
| `reflect_half_depth` | 1–30 | Reflect — body half-depth |
| `tilt_turn_down` | `true` / `false` | Tilt face — down |
| `tilt_turn_forward` | `true` / `false` | Tilt face — forward |
| `tilt_turn_up` | `true` / `false` | Tilt face — up |
| `counter_startup` | 1–30 | Counter — startup frames |
| `counter_margin` | 0–10 | Counter — early margin |
| `counter_half_width` | 1–30 | Counter — body half-width |
| `counter_height` | 1–60 | Counter — body height |
| `counter_half_depth` | 1–30 | Counter — body half-depth |
| `auto_di_default` | `true` / `false` | Auto DI (experimental) |
| `auto_sdi_default` | `true` / `false` | Auto SDI (experimental) |
| `auto_spacing_engagement_range` | 0–150 | Spacing — estimated attack reach (units) |
| `counter_aim_after_activation` | `true` / `false` | Counter — aim after activation |
| `auto_spacing_engagement_height` | 0–100 | Spacing — estimated cross-axis coverage (units) |
| `auto_walk_default` | `true` / `false` | Auto Walk at startup |
| `auto_walk_ledge_percent` | 0–100 | Auto Walk — ledge stick cap % |
| `auto_spacing_poke` | 0–3 | Spacing — ground attack |
| `auto_spacing_aerial` | 0–5 | Spacing — air attack |

## Validate a file

```sh
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist/fighters/bowser.toml
python3 tools/sequences/sequence_validation.py deployment/ultimate/kirby_assist
```

The first checks one fighter. The second checks the central file and fighter catalog with the same parser. Use [Settings](SETTINGS_REFERENCE.md) for shared, fighter, and appearance keys.
