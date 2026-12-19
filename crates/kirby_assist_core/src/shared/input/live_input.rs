//! Live stick-mash state and startup settings shared by Switch and host tests.
//! HID masks here are hardware button names, separate from native mapper bits.
//! This module only produces requests; the live adapter applies them.
//! Collision-timed shield requests belong to `shared::survival::tech_input`.
use crate::config::settings::AssistSettings;
use crate::manual_controls::TurboSettings;
use std::str::FromStr;

// These bit positions name Nintendo HID buttons, not Smash's mapper bitfield.
// Example: A is bit 0 here but bit 5 in native_input.rs. Keep the conversion
// explicit rather than copying a u64 mask directly into native Controller memory.
/// `HID_A` is a configuration value used by the Smash runtime.
pub const HID_A: u64 = 1;
/// `HID_B` is a configuration value used by the Smash runtime.
pub const HID_B: u64 = 1 << 1;
/// `HID_X` is a configuration value used by the Smash runtime.
pub const HID_X: u64 = 1 << 2;
/// `HID_Y` is a configuration value used by the Smash runtime.
pub const HID_Y: u64 = 1 << 3;
/// `HID_L` is a configuration value used by the Smash runtime.
pub const HID_L: u64 = 1 << 6;
/// `HID_R` is a configuration value used by the Smash runtime.
pub const HID_R: u64 = 1 << 7;
/// `HID_ZL` is a configuration value used by the Smash runtime.
pub const HID_ZL: u64 = 1 << 8;
/// `HID_ZR` is a configuration value used by the Smash runtime.
pub const HID_ZR: u64 = 1 << 9;
/// `HID_PLUS` is a configuration value used by the Smash runtime.
pub const HID_PLUS: u64 = 1 << 10;
/// `HID_MINUS` is a configuration value used by the Smash runtime.
pub const HID_MINUS: u64 = 1 << 11;
// Limit which bits the request utilities may affect; Plus/Minus are excluded.
/// `ASSIST_BUTTONS` is a configuration value used by the Smash runtime.
pub const ASSIST_BUTTONS: u64 = HID_A | HID_B | HID_X | HID_Y | HID_L | HID_R | HID_ZL | HID_ZR;

// One full-strength cardinal direction per distinct mashable input update.
// A 90-degree turn gives a fresh direction without diagonal overlap or a
// button-mash request. These are normalized left-stick values, not C-stick.
/// `MASH_DIRECTIONS` is a configuration value used by the Smash runtime.
const MASH_DIRECTIONS: [[f32; 2]; 4] = [
    [1.0, 0.0],  // Right
    [0.0, 1.0],  // Up
    [-1.0, 0.0], // Left
    [0.0, -1.0], // Down
];

/// One mash session per selected controller. Duplicate callbacks reuse the
/// cached direction; only distinct eligible native updates advance the cycle.
#[derive(Default)]
pub struct RawAutoControls {
    identity: Option<u32>,
    last_tick: Option<i64>,
    next_direction: usize,
    mash_stick: Option<[f32; 2]>,
}

impl RawAutoControls {
    /// Cached left-stick proposal. None returns ownership to fresh physical input.
    pub fn mash_stick(&self) -> Option<[f32; 2]> {
        self.mash_stick
    }

    /// Forget the current fighter and mash cadence.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Hitstop releases input without advancing or restarting the cycle.
    /// Resuming the same tick must not replay the released direction.
    pub fn pause_inputs(&mut self) {
        self.mash_stick = None;
    }

    /// Advance once per eligible native update. Cancellation outranks cached
    /// output and restarts the cycle on the next distinct active update.
    pub fn update(
        &mut self,
        settings: LiveSettings,
        input_tick: i64,
        object_id: u32,
        clatter_active: bool,
    ) {
        if self.identity != Some(object_id) || self.last_tick.is_some_and(|tick| input_tick < tick) {
            self.reset();
            self.identity = Some(object_id);
        }
        let duplicate = self.last_tick == Some(input_tick);
        self.last_tick = Some(input_tick);
        if !settings.enabled || !settings.auto_mash || !clatter_active {
            self.mash_stick = None;
            self.next_direction = 0;
            return;
        }
        if duplicate {
            return;
        }
        self.mash_stick = Some(MASH_DIRECTIONS[self.next_direction]);
        self.next_direction = (self.next_direction + 1) % MASH_DIRECTIONS.len();
    }
}

/// Returns the unique aligned instruction-pattern match, or no supported hook.
/// This deliberately rejects ambiguous matches instead of choosing an address.
// Scan in 4-byte steps because AArch64 instructions are 4-byte aligned. Returning
// None on two matches is deliberate: choosing an arbitrary match could hook a
// different function and corrupt game memory. Never add a guessed fallback.
///
pub fn unique_instruction_offset(text: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > text.len() {
        return None;
    }
    let mut found = None;
    for offset in (0..=text.len() - needle.len()).step_by(4) {
        if &text[offset..offset + needle.len()] == needle {
            if found.is_some() {
                return None;
            }
            found = Some(offset);
        }
    }
    found
}

pub mod mapper_hook {
    //! Startup-only recognition of the FIM mapper, including Skyline entry patches.
    //! No fixed game address, pointer dereference, or instruction modification here.

    /// `MAPPING_NEEDLE` is a configuration value used by the Smash runtime.
    pub const MAPPING_NEEDLE: &[u8] = &[
        0xff, 0x03, 0x02, 0xd1, 0xf7, 0x23, 0x00, 0xf9, 0xf6, 0x57, 0x05, 0xa9, 0xf4, 0x4f, 0x06,
        0xa9, 0xfd, 0x7b, 0x07, 0xa9, 0xfd, 0xc3, 0x01, 0x91, 0x3f, 0x04, 0x00, 0x31, 0xe0, 0x77,
        0x00, 0x54,
    ];

    /// `AARCH64_INSTRUCTION_BYTES` is a configuration value used by the Smash runtime.
    const AARCH64_INSTRUCTION_BYTES: usize = 4;
    /// `AARCH64_INSTRUCTION_WORD_BITS` is a configuration value used by the Smash runtime.
    const AARCH64_INSTRUCTION_WORD_BITS: u32 = 32;
    /// `PATCHED_ENTRY_PREFIX_BYTES` is a configuration value used by the Smash runtime.
    const PATCHED_ENTRY_PREFIX_BYTES: usize = 5 * AARCH64_INSTRUCTION_BYTES;
    /// `ENTRY_INSTRUCTION_0_OFFSET_BYTES` is a configuration value used by the Smash runtime.
    const ENTRY_INSTRUCTION_0_OFFSET_BYTES: usize = 0;
    /// `ENTRY_INSTRUCTION_1_OFFSET_BYTES` is a configuration value used by the Smash runtime.
    const ENTRY_INSTRUCTION_1_OFFSET_BYTES: usize = AARCH64_INSTRUCTION_BYTES;
    /// `ENTRY_INSTRUCTION_2_OFFSET_BYTES` is a configuration value used by the Smash runtime.
    const ENTRY_INSTRUCTION_2_OFFSET_BYTES: usize = 2 * AARCH64_INSTRUCTION_BYTES;
    /// `ENTRY_INSTRUCTION_3_OFFSET_BYTES` is a configuration value used by the Smash runtime.
    const ENTRY_INSTRUCTION_3_OFFSET_BYTES: usize = 3 * AARCH64_INSTRUCTION_BYTES;
    /// `ENTRY_INSTRUCTION_4_OFFSET_BYTES` is a configuration value used by the Smash runtime.
    const ENTRY_INSTRUCTION_4_OFFSET_BYTES: usize = 4 * AARCH64_INSTRUCTION_BYTES;
    /// `BRANCH_OPCODE_MASK` is a configuration value used by the Smash runtime.
    const BRANCH_OPCODE_MASK: u32 = 0xfc00_0000;
    /// `BRANCH_OPCODE` is a configuration value used by the Smash runtime.
    const BRANCH_OPCODE: u32 = 0x1400_0000;
    /// `LOAD_X17_LITERAL_OPCODE` is a configuration value used by the Smash runtime.
    const LOAD_X17_LITERAL_OPCODE: u32 = 0x5800_0051;
    /// `BRANCH_X17_OPCODE` is a configuration value used by the Smash runtime.
    const BRANCH_X17_OPCODE: u32 = 0xd61f_0220;
    /// `NO_OPERATION_OPCODE` is a configuration value used by the Smash runtime.
    const NO_OPERATION_OPCODE: u32 = 0xd503_201f;
    /// Reads one little-endian AArch64 instruction at the supplied byte offset.
    fn instruction(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(
            bytes[offset..offset + AARCH64_INSTRUCTION_BYTES]
                .try_into()
                .unwrap(),
        )
    }

    /// Accept only the original entry or Skyline's B / LDR+BR entry replacements.
    /// The original bytes after the replaced region must still match. Reject two
    /// candidates even if one is unpatched: silently choosing one is unsafe.
    pub fn mapper_offset(text: &[u8]) -> Option<usize> {
        if text.len() < MAPPING_NEEDLE.len() {
            return None;
        }
        let mut found = None;
        for offset in (0..=text.len() - MAPPING_NEEDLE.len()).step_by(AARCH64_INSTRUCTION_BYTES) {
            let entry = &text[offset..offset + MAPPING_NEEDLE.len()];
            // Skyline overwrites at most five instructions. Filter by the intact
            // suffix first, then validate the exact layout and remaining prologue.
            if entry[PATCHED_ENTRY_PREFIX_BYTES..] != MAPPING_NEEDLE[PATCHED_ENTRY_PREFIX_BYTES..] {
                continue;
            }
            let original = entry == MAPPING_NEEDLE;
            let branch = instruction(entry, ENTRY_INSTRUCTION_0_OFFSET_BYTES) & BRANCH_OPCODE_MASK
                == BRANCH_OPCODE
                && entry[ENTRY_INSTRUCTION_1_OFFSET_BYTES..]
                    == MAPPING_NEEDLE[ENTRY_INSTRUCTION_1_OFFSET_BYTES..];
            let absolute = instruction(entry, ENTRY_INSTRUCTION_0_OFFSET_BYTES)
                == LOAD_X17_LITERAL_OPCODE
                && instruction(entry, ENTRY_INSTRUCTION_1_OFFSET_BYTES) == BRANCH_X17_OPCODE
                && instruction(entry, ENTRY_INSTRUCTION_2_OFFSET_BYTES) as u64
                    | ((instruction(entry, ENTRY_INSTRUCTION_3_OFFSET_BYTES) as u64)
                        << AARCH64_INSTRUCTION_WORD_BITS)
                    != 0
                && entry[ENTRY_INSTRUCTION_4_OFFSET_BYTES..]
                    == MAPPING_NEEDLE[ENTRY_INSTRUCTION_4_OFFSET_BYTES..];
            let aligned_absolute = instruction(entry, ENTRY_INSTRUCTION_0_OFFSET_BYTES)
                == NO_OPERATION_OPCODE
                && instruction(entry, ENTRY_INSTRUCTION_1_OFFSET_BYTES) == LOAD_X17_LITERAL_OPCODE
                && instruction(entry, ENTRY_INSTRUCTION_2_OFFSET_BYTES) == BRANCH_X17_OPCODE
                && instruction(entry, ENTRY_INSTRUCTION_3_OFFSET_BYTES) as u64
                    | ((instruction(entry, ENTRY_INSTRUCTION_4_OFFSET_BYTES) as u64)
                        << AARCH64_INSTRUCTION_WORD_BITS)
                    != 0;
            if original || branch || absolute || aligned_absolute {
                if found.is_some() {
                    return None;
                }
                found = Some(offset);
            }
        }
        found
    }

    #[cfg(test)]
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/unit/live_input_mapper_hook.rs"
    ));
}

// ---------------------------------------------------------------------------
// Startup configuration: types, defaults, text parsing and validation.
//
// Parsing has no file I/O: startup passes the catalog's universal settings.
// Start with defaults, apply keys in file order, then validate.
// A bad value returns Err; no partially parsed config reaches the live hooks.
//
// Fighter ledge actions, options and timing are loaded only from sequences.txt.
// This section supplies shared settings and numeric adjustments, not sequences.
// ---------------------------------------------------------------------------

/// Sets the default value for tech cooldown frames.
/// Holds the DEFAULT TECH COOLDOWN FRAMES value.
const DEFAULT_TECH_COOLDOWN_FRAMES: u16 = 40;
/// Sets the default value for collision lookahead frames.
/// Holds the DEFAULT COLLISION LOOKAHEAD FRAMES value.
const DEFAULT_COLLISION_LOOKAHEAD_FRAMES: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
// These are Copy values, so each callback can take a stable settings snapshot.
// Fields named "frames" in the text config count observed mapper updates; their
// relationship to the simulation clock still depends on the live input cadence.
/// Copyable shared preferences for mash and the dedicated tech scheduler.
///
/// A callback can copy this small value to keep one stable settings snapshot.
/// `enabled` is the helper's master permission; each optional tool also has its
/// own switch. `takeover` permits releases of relevant physical inputs, not
/// native status changes. `tech_cooldown` is a request limit distinct from the
/// game's lockout and the scheduler's native contact/readiness checks.
pub struct LiveSettings {
    /// Stores whether `LiveSettings` is enabled.
    pub enabled: bool,
    /// Enables analog stick cycling only in supported native clatter states.
    /// False by Rust fallback; independent of the runtime master switch.
    pub auto_mash: bool,
    /// Enables eligible collision-prediction tech scheduling, not forced techs.
    /// False by Rust fallback; the supplied master file enables it explicitly.
    pub auto_tech: bool,
    /// Permit temporary releases of the active tool's owned physical buttons.
    pub takeover: bool,
    /// Limits repeated ZR requests; does not change the game's own lockout.
    pub tech_cooldown: u16,
}

// Defaults are used when the SD config is absent. The supplied deployment file
// intentionally enables takeover.
impl Default for LiveSettings {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            enabled: true,
            auto_mash: false,
            auto_tech: false,
            takeover: false,
            tech_cooldown: DEFAULT_TECH_COOLDOWN_FRAMES,
        }
    }
}

pub const DEFAULT_RECORDING_DETAIL_STRIDE: u32 = 60;

/// Shared startup settings parsed before native hooks are installed.
///
/// Each field is a preference or input/prediction limit, not a native move or
/// physics modification. The native loader reads `[settings]` from `configs.toml`
/// and uses Rust defaults for omitted keys. Fighter tuning and per-match menu
/// switches form separate configuration layers.
///
/// See `docs/SETTINGS_REFERENCE.md` for keys, units, bounds and examples. Unknown
/// keys and invalid values reject parsing rather than installing partial state.
#[derive(Clone, Copy, Debug)]
pub struct LiveConfig {
    /// Diagnostic-only assistance switch; defaults off.
    pub diagnostic_assistance_enabled: bool,
    /// Diagnostic-only menu switch; defaults off.
    pub diagnostic_menu_enabled: bool,
    /// Diagnostic-only master switch switch; defaults off.
    pub diagnostic_master_switch_enabled: bool,
    /// Diagnostic-only recording switch; defaults off.
    pub diagnostic_recording_enabled: bool,
    /// Diagnostic-only attack tracking switch; defaults off.
    pub diagnostic_attack_tracking_enabled: bool,
    /// Startup switch for bounded battle capture.
    pub battle_log_enabled: bool,
    /// Opt-in background saving of sealed chunks while battle continues.
    pub battle_log_stream_enabled: bool,
    /// Opt-in fixed-capacity decision diagnostics and callback timing.
    pub decision_trace_enabled: bool,
    /// Preallocated capture-size limit in MiB (1..=24), including the header.
    /// Shared by two buffers; streaming rotates sealed chunks, otherwise stops
    /// and marks truncation when full. Never overwrites retained observations.
    pub battle_log_max_mib: u32,
    /// Collect supplemental battle details every N recorded observations.
    pub battle_log_detail_stride: u32,
    /// Diagnostic collision snapshots every N observations, independent of scalar details.
    pub diagnostic_collision_stride: u32,
    /// L-held approximate defense against nearby active fighter attacks.
    pub autopilot_shield: bool,
    /// Explicit sequence queue compensation; zero offline, opt in for online play.
    pub sequence_input_delay_frames: u8,
    pub down_tilt_trip_smash: bool,
    /// Enable immediate physical tilt facing correction without a recipe.
    pub auto_turn_tilts_active: bool,
    /// Physical tilt directions eligible for facing correction.
    pub auto_turn_tilts: crate::policies::posture::TiltSettings,
    /// Explicit confirmation that the physical C-stick is mapped to Tilt Attack.
    pub auto_turn_tilts_c_stick_tilt_mapping: bool,
    pub kirby_fair1_smash: bool,
    pub auto_sdi: bool,
    pub auto_di: crate::shared::survival::auto_di::Settings,
    pub auto_spot_dodge: bool,
    pub controls: LiveSettings,
    pub control_layout: crate::shared::native_input::ControlLayout,
    /// Facing-direction creep strength for the selected Turbo t-bag binding.
    pub turbo: TurboSettings,
    pub assist: AssistSettings,
    /// Local physical controller number: 0 = Player 1. Its game mapper slot
    /// is discovered dynamically; battle participant position is irrelevant.
    pub player_index: u32,
    /// Linear velocity horizon for collision rays; not a complete physics model.
    pub lookahead: f32,
}

impl LiveConfig {
    /// Resolves the legacy startup directions and per-fighter overrides in one place.
    pub fn auto_tilt_settings(
        &self,
        fighter: Option<(i32, crate::fighters::fighter_tuning::Tuning)>,
    ) -> crate::policies::posture::TiltSettings {
        let startup = self.auto_turn_tilts_active.then_some(self.auto_turn_tilts)
            .filter(|settings| settings.any());
        match (fighter, startup) {
            (Some((_, tuning)), Some(defaults)) => tuning.tilt_turn_with_defaults(defaults),
            (Some((kind, tuning)), None) => tuning.tilt_turn(kind),
            (None, startup) => startup.unwrap_or_default(),
        }
    }
}

impl Default for LiveConfig {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            diagnostic_assistance_enabled: false,
            diagnostic_menu_enabled: false,
            diagnostic_master_switch_enabled: false,
            diagnostic_recording_enabled: false,
            diagnostic_attack_tracking_enabled: false,
            battle_log_enabled: true,
            battle_log_stream_enabled: false,
            decision_trace_enabled: false,
            battle_log_max_mib: 18,
            battle_log_detail_stride: DEFAULT_RECORDING_DETAIL_STRIDE,
            diagnostic_collision_stride: DEFAULT_RECORDING_DETAIL_STRIDE,
            autopilot_shield: true,
            sequence_input_delay_frames: 0,
            down_tilt_trip_smash: true,
            auto_turn_tilts_active: false,
            auto_turn_tilts: crate::policies::posture::TiltSettings::default(),
            auto_turn_tilts_c_stick_tilt_mapping: true,
            kirby_fair1_smash: true,
            auto_sdi: false,
            auto_di: crate::shared::survival::auto_di::Settings {
                enabled: false,
                ..Default::default()
            },
            auto_spot_dodge: true,
            controls: LiveSettings::default(),
            control_layout: crate::shared::native_input::ControlLayout::Default,
            turbo: TurboSettings::default(),
            assist: AssistSettings::default(),
            player_index: 0,
            lookahead: DEFAULT_COLLISION_LOOKAHEAD_FRAMES,
        }
    }
}

/// Gets the invalid line result.
fn invalid_line(line_number: usize, line: &str) -> String {
    format!("invalid config line {line_number}: {line}")
}

/// One `key = value` line. Every malformed value reports the same line-numbered
/// message, so each key only names its destination field.
struct Setting<'a> {
    line_number: usize,
    line: &'a str,
    value: &'a str,
}

impl Setting<'_> {
    fn invalid(&self) -> String {
        invalid_line(self.line_number, self.line)
    }

    /// The destination type decides whether this is a bool, integer or float.
    fn parse<T: FromStr>(&self) -> Result<T, String> {
        self.value.parse().map_err(|_| self.invalid())
    }

    /// Saves one mapped live-input configuration value.
    fn set<T: FromStr>(&self, field: &mut T) -> Result<(), String> {
        *field = self.parse()?;
        Ok(())
    }

    fn choice<T: Copy>(&self, options: &[(&str, T)], ignore_case: bool) -> Result<T, String> {
        options
            .iter()
            .find(|(name, _)| {
                if ignore_case {
                    name.eq_ignore_ascii_case(self.value)
                } else {
                    *name == self.value
                }
            })
            .map(|&(_, choice)| choice)
            .ok_or_else(|| self.invalid())
    }
}

// Validate after parsing so all paths share the same bounds. Floating point
// parsing accepts NaN/infinity, hence is_finite in addition to range checks.
// To expose a wider range, verify the consuming policy first.
/// Checks whether finite in.
fn finite_in(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && (min..=max).contains(&value)
}

impl LiveConfig {
    /// Apply typed TOML settings without interpreting strings as numbers or booleans.
    pub fn from_toml_table(table: &toml::Table) -> Result<Self, String> {
        let mut config = Self::default();
        for (key, value) in table {
            let valid = match key.as_str() {
                "control_layout" | "auto_di_mode" | "ledge_grab_button" | "auto_turn_tilts" => value.is_str(),
                "battle_log_max_mib" | "battle_log_detail_stride" | "diagnostic_collision_stride" | "sequence_input_delay_frames" | "tech_cooldown_frames" | "player_index" => value.is_integer(),
                "auto_di_survival_speed" | "auto_walk_ledge_percent" | "auto_walk_spacing_percent" | "ledge_stand_distance" | "turbo_walk_strength" | "tech_lookahead_frames" => value.is_integer() || value.as_float().is_some_and(f64::is_finite),
                _ => value.is_bool(),
            };
            if !valid {
                return Err(format!("settings.{key}: incorrect TOML value type"));
            }
            let text = value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string());
            let setting = Setting { line_number: 1, line: key, value: &text };
            config.apply(key, &setting).map_err(|e| format!("settings.{key}: {e}"))?;
        }
        config.validate()?;
        Ok(config)
    }

    /// Parses shared `key = value` lines into one validated settings snapshot.
    ///
    /// This parser expects a section body, not `[fighter.settings]` or recipe
    /// headers. It starts with Rust fallback defaults, removes `#` comments,
    /// skips blank lines and replaces fields named by the supplied keys. Shared
    /// keys are case-sensitive; individual choice values define their own case
    /// rules. Native catalog parsing separately rejects duplicate universal keys.
    ///
    /// ### Errors
    /// Returns a line-numbered error for unknown keys or malformed values, or a
    /// bounds error after parsing. Retired keys are rejected with a migration error.
    /// `Result` lets the startup loader refuse the whole configuration on failure.
    ///
    /// ### Extending
    /// A new setting needs a field/default, an `apply` key, appropriate
    /// validation, consumer wiring and focused parser/policy tests. A parsed
    /// field alone does not create a menu control or a gameplay action.
    pub fn parse(contents: &str) -> Result<Self, String> {
        // Start from Rust defaults, then replace only keys present in the file.
        // `?` propagates Err immediately: no partially parsed config is installed.
        let mut config = Self::default();
        for (index, line) in contents.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let line_number = index + 1;
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| invalid_line(line_number, line))?;
            let setting = Setting {
                line_number,
                line,
                value: value.trim(),
            };
            config.apply(key.trim(), &setting)?;
        }
        config.validate()?;
        Ok(config)
    }

    // To expose a new setting, add its field/default, a match arm here, range
    // validation below, a deployment config comment, and parser/policy tests.
    /// Applies the supplied configuration or action.
    fn apply(&mut self, key: &str, setting: &Setting) -> Result<(), String> {
        match key {
            "diagnostic_assistance_enabled" => setting.set(&mut self.diagnostic_assistance_enabled)?,
            "diagnostic_menu_enabled" => setting.set(&mut self.diagnostic_menu_enabled)?,
            "diagnostic_master_switch_enabled" => setting.set(&mut self.diagnostic_master_switch_enabled)?,
            "diagnostic_recording_enabled" => setting.set(&mut self.diagnostic_recording_enabled)?,
            "diagnostic_attack_tracking_enabled" => setting.set(&mut self.diagnostic_attack_tracking_enabled)?,
            "diagnostic_live_execution" => return Err("diagnostic_live_execution was removed; use diagnostic_assistance_enabled".into()),
            "diagnostic_additional_systems" => return Err("diagnostic_additional_systems was removed; use diagnostic_menu_enabled, diagnostic_master_switch_enabled and diagnostic_recording_enabled".into()),
            "battle_log_enabled" => setting.set(&mut self.battle_log_enabled)?,
            "battle_log_stream_enabled" => setting.set(&mut self.battle_log_stream_enabled)?,
            "decision_trace_enabled" => setting.set(&mut self.decision_trace_enabled)?,
            "battle_log_detail_stride" => setting.set(&mut self.battle_log_detail_stride)?,
            "diagnostic_collision_stride" => setting.set(&mut self.diagnostic_collision_stride)?,
            "battle_log_max_mib" => setting.set(&mut self.battle_log_max_mib)?,
            "autopilot_shield" => setting.set(&mut self.autopilot_shield)?,
            "sequence_input_delay_frames" => setting.set(&mut self.sequence_input_delay_frames)?,
            "down_tilt_trip_smash" => setting.set(&mut self.down_tilt_trip_smash)?,
            "auto_turn_tilts_active" => setting.set(&mut self.auto_turn_tilts_active)?,
            "auto_turn_tilts_c_stick_tilt_mapping" => {
                setting.set(&mut self.auto_turn_tilts_c_stick_tilt_mapping)?
            }
            "auto_turn_tilts" => {
                self.auto_turn_tilts = crate::policies::posture::TiltSettings::parse(setting.value)
                    .map_err(|e| format!("line {}: {e}", setting.line_number))?
                    .unwrap_or_default();
            }
            "kirby_fair1_smash" => setting.set(&mut self.kirby_fair1_smash)?,
            "auto_sdi" => setting.set(&mut self.auto_sdi)?,
            "auto_spot_dodge" => setting.set(&mut self.auto_spot_dodge)?,
            "auto_di" => setting.set(&mut self.auto_di.enabled)?,
            "auto_di_mode" => {
                self.auto_di.mode = setting.choice(
                    &[
                        ("adaptive", crate::shared::survival::auto_di::Mode::Adaptive),
                        ("survival", crate::shared::survival::auto_di::Mode::Survival),
                        ("escape", crate::shared::survival::auto_di::Mode::Escape),
                    ],
                    false,
                )?
            }
            "auto_di_survival_speed" => setting.set(&mut self.auto_di.survival_speed)?,
            "enabled" => setting.set(&mut self.controls.enabled)?,
            "control_layout" => {
                self.control_layout = setting.choice(
                    &[("default", crate::shared::native_input::ControlLayout::Default)],
                    true,
                )?
            }
            "auto_mash" => setting.set(&mut self.controls.auto_mash)?,
            "auto_tech" => setting.set(&mut self.controls.auto_tech)?,
            "tech_cooldown_frames" => setting.set(&mut self.controls.tech_cooldown)?,
            "takeover" => setting.set(&mut self.controls.takeover)?,
            "ledge_trap" => setting.set(&mut self.assist.enabled)?,
            "ledge_drop_defense" => setting.set(&mut self.assist.drop_defense)?,
            "auto_walk" => setting.set(&mut self.assist.auto_walk)?,
            "auto_walk_ledge_percent" => setting.set(&mut self.assist.auto_walk_ledge_percent)?,
            "auto_walk_spacing_percent" => setting.set(&mut self.assist.auto_walk_spacing_percent)?,
            "ledge_stand_distance" => setting.set(&mut self.assist.stand_distance)?,
            // Accept existing settings files without a second gameplay mapping.
            "ledge_grab_button" => setting.choice(&[("R", ())], true)?,
            "turbo_walk_strength" => setting.set(&mut self.turbo.walk_strength)?,
            "player_index" => setting.set(&mut self.player_index)?,
            "tech_lookahead_frames" => setting.set(&mut self.lookahead)?,
            _ => return Err(setting.invalid()),
        }
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        if self.battle_log_detail_stride == 0 {
            return Err("battle_log_detail_stride must be positive".into());
        }
        if self.diagnostic_collision_stride == 0 {
            return Err("diagnostic_collision_stride must be positive".into());
        }
        if !(1..=24).contains(&self.battle_log_max_mib) {
            return Err("battle_log_max_mib must be 1..24".into());
        }
        if self.sequence_input_delay_frames > 120 {
            return Err("sequence_input_delay_frames must be 0..120".into());
        }
        let assist = &self.assist;
        if !finite_in(assist.stand_distance, 2., 15.)
            || !finite_in(assist.auto_walk_ledge_percent, 0., 100.)
            || !finite_in(assist.auto_walk_spacing_percent, 0., 100.) {
            return Err("invalid ledge stop distance or Auto Walk percentage".into());
        }
        if !finite_in(
            self.turbo.walk_strength,
            TurboSettings::MIN_WALK_STRENGTH,
            TurboSettings::MAX_WALK_STRENGTH,
        ) {
            return Err("turbo_walk_strength must be 0.05..0.6".into());
        }
        if self.player_index > 7 || !finite_in(self.lookahead, 1.0, 5.0) {
            return Err("player_index must be 0..7; tech_lookahead_frames must be 1..5".into());
        }
        if !finite_in(self.auto_di.survival_speed, 0.1, 30.0) {
            return Err("auto_di_survival_speed must be finite and 0.1..30".into());
        }
        Ok(())
    }
}

// Compiled only by cargo test on the host; these assertions are not live
// Switch logging or gameplay callbacks. Add regressions here for new behavior.
#[cfg(test)]
#[path = "../../../tests/unit/live_input.rs"]
mod tests;
