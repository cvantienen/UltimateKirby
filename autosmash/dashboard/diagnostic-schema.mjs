// Field names and exact value types mirror core telemetry; missing validity bits stay unavailable.
export const DIAGNOSTIC_SCHEMA = {
  "field_count": 64,
  "policy_group": 10,
  "feature_group_start": 11,
  "extended_object_group": 29,
  "features": [
    {
      "label": "Auto-tech",
      "description": "Native safety input proposal; not a delivery receipt.",
      "configured_index": 16,
      "owner": 1,
      "safety": 1
    },
    {
      "label": "Auto-mash",
      "description": "Native safety input proposal; not a delivery receipt.",
      "configured_index": 17,
      "owner": 1,
      "safety": 2
    },
    {
      "label": "SDI — smash directional influence",
      "description": "Native safety input proposal; not a delivery receipt.",
      "configured_index": 18,
      "owner": 1,
      "safety": 4
    },
    {
      "label": "DI — directional influence",
      "description": "Native safety input proposal; not a delivery receipt.",
      "configured_index": 19,
      "owner": 1,
      "safety": 8
    },
    {
      "label": "Configured dodge follow-up / recovery punish",
      "description": "Runs configured spot-dodge/grab-dodge follow-ups and retained recovery punishes; yields to incoming grab defense.",
      "configured_index": 20,
      "owner": 2,
      "safety": null
    },
    {
      "label": "Ledge trapping",
      "description": "Uses the saved response for neutral/jump/roll/attack/drop; waits for protection, reach and native readiness.",
      "configured_index": 21,
      "owner": 4,
      "safety": null
    },
    {
      "label": "Roll / shield-pressure rules",
      "description": "Watches approaching/crossing rolls; primes the chosen smash/grab only inside its timing and reach window.",
      "configured_index": 22,
      "owner": 8,
      "safety": null
    },
    {
      "label": "Trip follow-up",
      "description": "Requires an observed trip/hit before buffering its grounded follow-up.",
      "configured_index": 23,
      "owner": 16,
      "safety": null
    },
    {
      "label": "Fair-hit follow-up",
      "description": "A fresh Kirby fair-one hit arms the landing smash; shield/stale flags do not arm it.",
      "configured_index": 24,
      "owner": 32,
      "safety": null
    },
    {
      "label": "Ledge trump",
      "description": "Uses the held trump trigger, a known floor edge and native movement readiness.",
      "configured_index": 25,
      "owner": 64,
      "safety": null
    },
    {
      "label": "Defensive spot dodge / shield / duck",
      "description": "Defensive shield/duck proposals yield to reads and ledge sequences; low hitboxes cannot safely be ducked.",
      "configured_index": 26,
      "owner": 128,
      "safety": null
    },
    {
      "label": "Turbo movement",
      "description": "Repeats the configured movement while its trigger and native movement scope permit it.",
      "configured_index": 27,
      "owner": 256,
      "safety": null
    },
    {
      "label": "Idle crouch / turnaround tilt",
      "description": "Crouches while grounded and idle near an enemy, or aims configured physical tilts; movement/buttons suspend idle crouch.",
      "configured_index": 28,
      "owner": 512,
      "safety": null
    },
    {
      "label": "Out of shield",
      "description": "Confirms shield contact, retains defense through stun/multihits and selects the fighter-specific in-range response; yields to ledge responses.",
      "configured_index": 29,
      "owner": 1024,
      "safety": null
    },
    {
      "label": "Incoming grab dodge",
      "description": "Requests a native-ready spot dodge for an incoming ordinary grab; may preempt general punishes, but yields to protected ledge responses and safety.",
      "configured_index": 30,
      "owner": 2048,
      "safety": null
    },
    {
      "label": "Projectile reflect / absorb",
      "description": "Uses the configured native reflector for an incoming eligible projectile; yields to ledge, safety and committed input. A full bucket is never discharged automatically.",
      "configured_index": 31,
      "owner": 4096,
      "safety": null
    },
    {
      "label": "Melee counter",
      "description": "While the configured hold button is pressed (Y by default for supported Lucina), requests a down-special counter only for a detected incoming hitbox/projectile or forecast contact; yields to ledge, safety and committed input.",
      "configured_index": 32,
      "owner": 8192,
      "safety": null
    },
    {
      "label": "Held auto-spacing / attack",
      "description": "While held on L3 by default, walks without dashing and requests position-selected configured attacks. Preserves jump and yields to native safety.",
      "configured_index": 33,
      "owner": 16384,
      "safety": null
    }
  ],
  "object": [
    {
      "index": 0,
      "name": "status",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "status"
    },
    {
      "index": 1,
      "name": "previous_status",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "previous status"
    },
    {
      "index": 2,
      "name": "situation",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "situation"
    },
    {
      "index": 3,
      "name": "motion",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "motion"
    },
    {
      "index": 4,
      "name": "motion_frame",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "motion frame"
    },
    {
      "index": 5,
      "name": "motion_rate",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "motion rate"
    },
    {
      "index": 6,
      "name": "motion_end_frame",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "motion end frame"
    },
    {
      "index": 7,
      "name": "position_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "position x"
    },
    {
      "index": 8,
      "name": "position_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "position y"
    },
    {
      "index": 9,
      "name": "position_z",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "position z"
    },
    {
      "index": 10,
      "name": "facing",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "facing"
    },
    {
      "index": 11,
      "name": "scale",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "scale"
    },
    {
      "index": 12,
      "name": "velocity_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "velocity x"
    },
    {
      "index": 13,
      "name": "velocity_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "velocity y"
    },
    {
      "index": 14,
      "name": "team",
      "kind": "Unsigned",
      "source": "native read-only observation",
      "label": "team"
    },
    {
      "index": 15,
      "name": "team_owner",
      "kind": "Unsigned",
      "source": "native read-only observation",
      "label": "team owner"
    },
    {
      "index": 16,
      "name": "stopped",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "stopped"
    },
    {
      "index": 17,
      "name": "damage_stopped",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "damage stopped"
    },
    {
      "index": 18,
      "name": "hitstop_remaining",
      "kind": "Unsigned",
      "source": "native read-only observation",
      "label": "hitstop remaining"
    },
    {
      "index": 19,
      "name": "damage_percent",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "damage percent"
    },
    {
      "index": 20,
      "name": "hit_status",
      "kind": "Unsigned",
      "source": "native read-only observation",
      "label": "hit status"
    },
    {
      "index": 21,
      "name": "cancel_enabled",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "cancel enabled"
    },
    {
      "index": 22,
      "name": "cancel_frame",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "cancel frame"
    },
    {
      "index": 23,
      "name": "normal_hit_frame",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "normal hit frame"
    },
    {
      "index": 24,
      "name": "passable_ground",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "passable ground"
    },
    {
      "index": 25,
      "name": "capture_link",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "capture link"
    },
    {
      "index": 26,
      "name": "capture_stop_link",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "capture stop link"
    },
    {
      "index": 27,
      "name": "clatter_time",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "clatter time"
    },
    {
      "index": 28,
      "name": "hit_infliction",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "hit infliction"
    },
    {
      "index": 29,
      "name": "shield_infliction",
      "kind": "Boolean",
      "source": "unavailable: native getter not verified",
      "label": "shield infliction"
    },
    {
      "index": 30,
      "name": "attack_active_mask",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "attack active mask"
    },
    {
      "index": 31,
      "name": "air_accel_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "air accel y"
    },
    {
      "index": 32,
      "name": "air_speed_y_stable",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "air speed y stable"
    },
    {
      "index": 33,
      "name": "ground_brake",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "ground brake"
    },
    {
      "index": 34,
      "name": "damage_launch_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "damage launch x"
    },
    {
      "index": 35,
      "name": "damage_launch_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "damage launch y"
    },
    {
      "index": 37,
      "name": "shield_stun_frames",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "shield stun frames"
    },
    {
      "index": 38,
      "name": "cliff_hit_normal_frame",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "cliff hit normal frame"
    },
    {
      "index": 39,
      "name": "reaction_frames",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "reaction frames"
    },
    {
      "index": 40,
      "name": "passive_disabled",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "passive disabled"
    },
    {
      "index": 41,
      "name": "can_passive",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can passive"
    },
    {
      "index": 42,
      "name": "can_passive_fb",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can passive fb"
    },
    {
      "index": 43,
      "name": "can_passive_wall",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can passive wall"
    },
    {
      "index": 44,
      "name": "can_passive_wall_jump",
      "kind": "Boolean",
      "source": "unavailable: native getter not verified",
      "label": "can passive wall jump"
    },
    {
      "index": 45,
      "name": "can_passive_ceiling",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can passive ceiling"
    },
    {
      "index": 46,
      "name": "can_catch",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can catch"
    },
    {
      "index": 47,
      "name": "can_jump_squat",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can jump squat"
    },
    {
      "index": 48,
      "name": "can_guard",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can guard"
    },
    {
      "index": 49,
      "name": "can_escape_air",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can escape air"
    },
    {
      "index": 50,
      "name": "game_guard",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "game guard"
    },
    {
      "index": 51,
      "name": "game_guard_hold",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "game guard hold"
    },
    {
      "index": 52,
      "name": "damage_fly_top_gravity",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "damage fly top gravity"
    },
    {
      "index": 53,
      "name": "damage_fly_top_terminal_speed",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "damage fly top terminal speed"
    },
    {
      "index": 54,
      "name": "walk_stick_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "walk stick x"
    },
    {
      "index": 55,
      "name": "dash_stick_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "dash stick x"
    },
    {
      "index": 56,
      "name": "gamewatch_oil_gauge",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "gamewatch oil gauge"
    },
    {
      "index": 57,
      "name": "last_attacker_entry",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "last attacker entry"
    },
    {
      "index": 58,
      "name": "capture_object",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "capture object"
    },
    {
      "index": 59,
      "name": "can_jump_squat_native",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can jump squat native"
    },
    {
      "index": 60,
      "name": "can_attack",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can attack"
    },
    {
      "index": 61,
      "name": "can_special_lw",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "can special lw"
    },
    {
      "index": 62,
      "name": "fighter_roster_capacity",
      "kind": "Unsigned",
      "source": "telemetry coverage limit",
      "label": "fighter roster capacity"
    },
    {
      "index": 63,
      "name": "projectile_capacity",
      "kind": "Unsigned",
      "source": "telemetry coverage limit",
      "label": "projectile capacity"
    },
    {
      "index": 65,
      "name": "reserved",
      "kind": "Hex",
      "source": "reserved",
      "label": "reserved"
    }
  ],
  "attack": [
    {
      "index": 0,
      "name": "active",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "active"
    },
    {
      "index": 1,
      "name": "node",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "node"
    },
    {
      "index": 2,
      "name": "local_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "local x"
    },
    {
      "index": 3,
      "name": "local_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "local y"
    },
    {
      "index": 4,
      "name": "local_z",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "local z"
    },
    {
      "index": 5,
      "name": "local_x2",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "local x2"
    },
    {
      "index": 6,
      "name": "local_y2",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "local y2"
    },
    {
      "index": 7,
      "name": "local_z2",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "local z2"
    },
    {
      "index": 8,
      "name": "radius",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "radius"
    },
    {
      "index": 9,
      "name": "power",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "power"
    },
    {
      "index": 10,
      "name": "angle",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "angle"
    },
    {
      "index": 11,
      "name": "kbg",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "kbg"
    },
    {
      "index": 12,
      "name": "fkb",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "fkb"
    },
    {
      "index": 13,
      "name": "bkb",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "bkb"
    },
    {
      "index": 14,
      "name": "hitlag",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "hitlag"
    },
    {
      "index": 15,
      "name": "sdi",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "sdi"
    },
    {
      "index": 17,
      "name": "slip",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "slip"
    },
    {
      "index": 23,
      "name": "check_type",
      "kind": "Unsigned",
      "source": "native read-only observation",
      "label": "check type"
    },
    {
      "index": 24,
      "name": "situation_mask",
      "kind": "Unsigned",
      "source": "native read-only observation",
      "label": "situation mask"
    },
    {
      "index": 25,
      "name": "world_start_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "world start x"
    },
    {
      "index": 26,
      "name": "world_start_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "world start y"
    },
    {
      "index": 27,
      "name": "world_start_z",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "world start z"
    },
    {
      "index": 28,
      "name": "world_end_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "world end x"
    },
    {
      "index": 29,
      "name": "world_end_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "world end y"
    },
    {
      "index": 30,
      "name": "world_end_z",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "world end z"
    },
    {
      "index": 31,
      "name": "world_radius",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "world radius"
    }
  ],
  "input": [
    {
      "index": 0,
      "name": "physical_held",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "physical held"
    },
    {
      "index": 1,
      "name": "physical_previous",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "physical previous"
    },
    {
      "index": 2,
      "name": "physical_pressed",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "physical pressed"
    },
    {
      "index": 3,
      "name": "physical_released",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "physical released"
    },
    {
      "index": 4,
      "name": "left_stick_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "left stick x"
    },
    {
      "index": 5,
      "name": "left_stick_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "left stick y"
    },
    {
      "index": 6,
      "name": "right_stick_x",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "right stick x"
    },
    {
      "index": 7,
      "name": "right_stick_y",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "right stick y"
    },
    {
      "index": 8,
      "name": "left_trigger",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "left trigger"
    },
    {
      "index": 9,
      "name": "right_trigger",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "right trigger"
    },
    {
      "index": 10,
      "name": "physical_autorepeat",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "physical autorepeat"
    },
    {
      "index": 11,
      "name": "mapped_buttons",
      "kind": "Hex",
      "source": "native read-only observation",
      "label": "mapped buttons"
    },
    {
      "index": 12,
      "name": "mapped_left_x",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "mapped left x"
    },
    {
      "index": 13,
      "name": "mapped_left_y",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "mapped left y"
    },
    {
      "index": 14,
      "name": "mapped_right_x",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "mapped right x"
    },
    {
      "index": 15,
      "name": "mapped_right_y",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "mapped right y"
    }
  ],
  "policy": [
    {
      "index": 0,
      "name": "observation_valid",
      "kind": "Boolean",
      "source": "fresh mapper policy scope; not a delivery receipt",
      "label": "observation valid"
    },
    {
      "index": 1,
      "name": "selected_owner",
      "kind": "Hex",
      "source": "arbitration owner bit; zero means no selected owner",
      "label": "selected owner"
    },
    {
      "index": 2,
      "name": "proposed_owners",
      "kind": "Hex",
      "source": "arbitration proposal mask; not delivered input",
      "label": "proposed owners"
    },
    {
      "index": 3,
      "name": "committed",
      "kind": "Boolean",
      "source": "selected policy owns a committed input sequence",
      "label": "committed"
    },
    {
      "index": 4,
      "name": "requested_buttons",
      "kind": "Hex",
      "source": "policy request before final mapper delivery",
      "label": "requested buttons"
    },
    {
      "index": 5,
      "name": "safety_proposals",
      "kind": "Hex",
      "source": "tech, mash, SDI, DI proposals; not delivery receipts",
      "label": "safety proposals"
    },
    {
      "index": 6,
      "name": "can_act",
      "kind": "Boolean",
      "source": "policy movement readiness; not every move is legal",
      "label": "can act"
    },
    {
      "index": 7,
      "name": "hit_confirmed",
      "kind": "Boolean",
      "source": "optional policy hit observation; absent means unknown",
      "label": "hit confirmed"
    },
    {
      "index": 8,
      "name": "status",
      "kind": "Signed",
      "source": "native status observed by mapper policy",
      "label": "status"
    },
    {
      "index": 9,
      "name": "motion",
      "kind": "Hex",
      "source": "native motion observed by mapper policy",
      "label": "motion"
    },
    {
      "index": 10,
      "name": "stopped",
      "kind": "Boolean",
      "source": "native animation stop observed by mapper policy",
      "label": "stopped"
    },
    {
      "index": 11,
      "name": "native_frame",
      "kind": "Unsigned",
      "source": "copied policy animation frame; not a simulation tick",
      "label": "native frame"
    },
    {
      "index": 12,
      "name": "proposed_stick_x",
      "kind": "Signed",
      "source": "selected left-stick direction before mapping; absent means physical/unknown",
      "label": "proposed stick x"
    },
    {
      "index": 13,
      "name": "proposed_stick_y",
      "kind": "Signed",
      "source": "selected left-stick direction before mapping; absent means physical/unknown",
      "label": "proposed stick y"
    },
    {
      "index": 16,
      "name": "auto_tech",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "auto tech"
    },
    {
      "index": 17,
      "name": "auto_mash",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "auto mash"
    },
    {
      "index": 18,
      "name": "auto_sdi",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "auto sdi"
    },
    {
      "index": 19,
      "name": "auto_di",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "auto di"
    },
    {
      "index": 20,
      "name": "dodge_follow_up",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "dodge follow up"
    },
    {
      "index": 21,
      "name": "ledge_trap",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "ledge trap"
    },
    {
      "index": 22,
      "name": "roll_read",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "roll read"
    },
    {
      "index": 23,
      "name": "trip_follow_up",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "trip follow up"
    },
    {
      "index": 24,
      "name": "fair_follow_up",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "fair follow up"
    },
    {
      "index": 25,
      "name": "ledge_trump",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "ledge trump"
    },
    {
      "index": 26,
      "name": "defense",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "defense"
    },
    {
      "index": 27,
      "name": "turbo",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "turbo"
    },
    {
      "index": 28,
      "name": "posture",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "posture"
    },
    {
      "index": 29,
      "name": "out_of_shield",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "out of shield"
    },
    {
      "index": 30,
      "name": "grab_dodge",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "grab dodge"
    },
    {
      "index": 31,
      "name": "reflect",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "reflect"
    },
    {
      "index": 32,
      "name": "counter",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "counter"
    },
    {
      "index": 33,
      "name": "spacing",
      "kind": "Boolean",
      "source": "configured preference; not active or delivered",
      "label": "spacing"
    }
  ],
  "feature": [
    {
      "index": 0,
      "name": "configured",
      "kind": "Boolean",
      "source": "effective preference; not active or delivered",
      "label": "configured"
    },
    {
      "index": 1,
      "name": "hold_trigger",
      "kind": "Boolean",
      "source": "observed hold trigger; absent if not applicable or unknown",
      "label": "hold trigger"
    },
    {
      "index": 2,
      "name": "observed_constraints",
      "kind": "Hex",
      "source": "observed bits: 1=invalid scope, 8=another owner, 16=hold released; not exhaustive causes",
      "label": "observed constraints"
    },
    {
      "index": 3,
      "name": "proposed",
      "kind": "Boolean",
      "source": "feature-specific proposal in valid policy scope; not delivered input",
      "label": "proposed"
    },
    {
      "index": 4,
      "name": "selected",
      "kind": "Boolean",
      "source": "feature-specific proposal selected by arbitration; not a game receipt",
      "label": "selected"
    },
    {
      "index": 8,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 9,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 10,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 11,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 12,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 13,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 14,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 15,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 16,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 17,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 18,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 19,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 20,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 21,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 22,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 23,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 24,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 25,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 26,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 27,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 28,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 29,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 30,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    },
    {
      "index": 31,
      "name": "label_utf8_word",
      "kind": "Hex",
      "source": "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
      "label": "label utf8 word"
    }
  ],
  "extended_object": [
    {
      "index": 0,
      "name": "previous_motion_frame",
      "kind": "Float",
      "source": "native read-only observation",
      "label": "previous motion frame"
    },
    {
      "index": 1,
      "name": "motion_ended",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "motion ended"
    },
    {
      "index": 2,
      "name": "motion_looped",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "motion looped"
    },
    {
      "index": 3,
      "name": "next_status",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "next status"
    },
    {
      "index": 4,
      "name": "status_changing",
      "kind": "Boolean",
      "source": "native read-only observation",
      "label": "status changing"
    },
    {
      "index": 5,
      "name": "previous_situation",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "previous situation"
    },
    {
      "index": 6,
      "name": "kinetic_type",
      "kind": "Signed",
      "source": "native read-only observation",
      "label": "kinetic type"
    }
  ]
};
