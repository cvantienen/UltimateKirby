//! Shared startup settings. TOML and legacy text use the same key dispatch and bounds.
use super::settings::AssistSettings;
use crate::manual_controls::TurboSettings;
use std::str::FromStr;

const DEFAULT_TECH_COOLDOWN_FRAMES: u16 = 40;
const DEFAULT_COLLISION_LOOKAHEAD_FRAMES: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
/// Copyable shared preferences for mash and the dedicated tech scheduler.
///
/// Frame counts use observed mapper updates and depend on the live input cadence.
/// `enabled` is the helper's master permission; each optional tool also has its
/// own switch. `takeover` permits releases of relevant physical inputs, not
/// native status changes. `tech_cooldown` is a request limit distinct from the
/// game's lockout and the scheduler's native contact/readiness checks.
pub struct LiveSettings {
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
    /// Diagnostic master switch; defaults off.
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
        fighter: Option<(i32, crate::config::fighter::Tuning)>,
    ) -> crate::policies::posture::TiltSettings {
        let startup =
            self.auto_turn_tilts_active.then_some(self.auto_turn_tilts).filter(|settings| settings.any());
        match (fighter, startup) {
            (Some((_, tuning)), Some(defaults)) => tuning.tilt_turn_with_defaults(defaults),
            (Some((kind, tuning)), None) => tuning.tilt_turn(kind),
            (None, startup) => startup.unwrap_or_default(),
        }
    }
}

impl Default for LiveConfig {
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
            auto_di: crate::shared::survival::auto_di::Settings { enabled: false, ..Default::default() },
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

fn invalid_line(line_number: usize, line: &str) -> String {
    format!("invalid config line {line_number}: {line}")
}

/// Only legacy text allows parsing booleans and numbers from strings.
enum Setting<'a> {
    Text { line_number: usize, line: &'a str, value: &'a str },
    Toml(&'a toml::Value),
}

impl<'a> Setting<'a> {
    fn invalid(&self) -> String {
        match self {
            Self::Text { line_number, line, .. } => invalid_line(*line_number, line),
            Self::Toml(_) => "incorrect TOML value type or value".into(),
        }
    }

    fn boolean(&self) -> Result<bool, String> {
        match self {
            Self::Text { value, .. } => value.parse().ok(),
            Self::Toml(value) => value.as_bool(),
        }
        .ok_or_else(|| self.invalid())
    }

    fn integer<T: FromStr + TryFrom<i64>>(&self) -> Result<T, String> {
        match self {
            Self::Text { value, .. } => value.parse().ok(),
            Self::Toml(value) => value.as_integer().and_then(|n| T::try_from(n).ok()),
        }
        .ok_or_else(|| self.invalid())
    }

    fn number(&self) -> Result<f32, String> {
        match self {
            Self::Text { value, .. } => value.parse().ok(),
            Self::Toml(value) => {
                value.as_float().map(|v| v as f32).or_else(|| value.as_integer().map(|v| v as f32))
            }
        }
        .ok_or_else(|| self.invalid())
    }

    fn di_mode(&self) -> Result<crate::shared::survival::auto_di::Mode, String> {
        use crate::shared::survival::auto_di::Mode;
        match self.text()? {
            "adaptive" => Ok(Mode::Adaptive),
            "survival" => Ok(Mode::Survival),
            "escape" => Ok(Mode::Escape),
            _ => Err(self.invalid()),
        }
    }

    fn tilts(&self) -> Result<crate::policies::posture::TiltSettings, String> {
        crate::policies::posture::TiltSettings::parse(self.text()?).map(Option::unwrap_or_default).map_err(
            |error| match self {
                Self::Text { line_number, .. } => format!("line {line_number}: {error}"),
                Self::Toml(_) => error,
            },
        )
    }

    fn layout(&self) -> Result<crate::shared::native_input::ControlLayout, String> {
        self.text()?
            .eq_ignore_ascii_case("default")
            .then_some(crate::shared::native_input::ControlLayout::Default)
            .ok_or_else(|| self.invalid())
    }

    fn text(&self) -> Result<&'a str, String> {
        match self {
            Self::Text { value, .. } => Ok(value),
            Self::Toml(value) => value.as_str().ok_or_else(|| self.invalid()),
        }
    }
}

// One list drives both input formats and the public list of accepted keys.
macro_rules! universal_settings {
    ($($key:literal => $($field:ident).+ : $read:ident,)+) => {
        pub const KEYS: &'static [&'static str] = &[$($key,)+ "ledge_grab_button"];

        fn apply(&mut self, key: &str, setting: Setting<'_>) -> Result<(), String> {
            match key {
                $($key => self.$($field).+ = setting.$read()?,)+
                // Historical compatibility token. The grab button is fixed.
                "ledge_grab_button" if setting.text()?.eq_ignore_ascii_case("R") => (),
                "diagnostic_live_execution" => return Err("diagnostic_live_execution was removed; use diagnostic_assistance_enabled".into()),
                "diagnostic_additional_systems" => return Err("diagnostic_additional_systems was removed; use diagnostic_menu_enabled, diagnostic_master_switch_enabled and diagnostic_recording_enabled".into()),
                _ => return Err(setting.invalid()),
            }
            Ok(())
        }
    };
}

impl LiveConfig {
    pub fn from_toml_table(table: &toml::Table) -> Result<Self, String> {
        let mut config = Self::default();
        for (key, value) in table {
            config.apply(key, Setting::Toml(value)).map_err(|e| format!("settings.{key}: {e}"))?;
        }
        config.validate()?;
        Ok(config)
    }

    /// Parse a legacy section body, retaining the original line for diagnostics.
    pub fn parse(contents: &str) -> Result<Self, String> {
        let mut config = Self::default();
        for (index, line) in contents.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let line_number = index + 1;
            let (key, value) = line.split_once('=').ok_or_else(|| invalid_line(line_number, line))?;
            config.apply(key.trim(), Setting::Text { line_number, line, value: value.trim() })?;
        }
        config.validate()?;
        Ok(config)
    }

    universal_settings! {
        // Controller and timing
        "enabled" => controls.enabled: boolean,
        "player_index" => player_index: integer,
        "takeover" => controls.takeover: boolean,
        "sequence_input_delay_frames" => sequence_input_delay_frames: integer,

        // Defense and recovery
        "auto_mash" => controls.auto_mash: boolean,
        "auto_tech" => controls.auto_tech: boolean,
        "tech_cooldown_frames" => controls.tech_cooldown: integer,
        "tech_lookahead_frames" => lookahead: number,
        "auto_di" => auto_di.enabled: boolean,
        "auto_di_survival_speed" => auto_di.survival_speed: number,
        "auto_sdi" => auto_sdi: boolean,
        "auto_spot_dodge" => auto_spot_dodge: boolean,
        "autopilot_shield" => autopilot_shield: boolean,

        // Ledge and movement
        "ledge_trap" => assist.enabled: boolean,
        "ledge_drop_defense" => assist.drop_defense: boolean,
        "ledge_stand_distance" => assist.stand_distance: number,
        "auto_walk" => assist.auto_walk: boolean,
        "auto_walk_ledge_percent" => assist.auto_walk_ledge_percent: number,
        "auto_walk_spacing_percent" => assist.auto_walk_spacing_percent: number,
        "turbo_walk_strength" => turbo.walk_strength: number,
        "auto_turn_tilts_active" => auto_turn_tilts_active: boolean,
        "auto_turn_tilts_c_stick_tilt_mapping" => auto_turn_tilts_c_stick_tilt_mapping: boolean,

        // Kirby follow-ups
        "down_tilt_trip_smash" => down_tilt_trip_smash: boolean,
        "kirby_fair1_smash" => kirby_fair1_smash: boolean,

        // Recording and diagnostics
        "battle_log_enabled" => battle_log_enabled: boolean,
        "battle_log_stream_enabled" => battle_log_stream_enabled: boolean,
        "decision_trace_enabled" => decision_trace_enabled: boolean,
        "battle_log_detail_stride" => battle_log_detail_stride: integer,
        "diagnostic_collision_stride" => diagnostic_collision_stride: integer,
        "battle_log_max_mib" => battle_log_max_mib: integer,
        "diagnostic_assistance_enabled" => diagnostic_assistance_enabled: boolean,
        "diagnostic_menu_enabled" => diagnostic_menu_enabled: boolean,
        "diagnostic_master_switch_enabled" => diagnostic_master_switch_enabled: boolean,
        "diagnostic_recording_enabled" => diagnostic_recording_enabled: boolean,
        "diagnostic_attack_tracking_enabled" => diagnostic_attack_tracking_enabled: boolean,

        // Enumerated settings
        "auto_turn_tilts" => auto_turn_tilts: tilts,
        "auto_di_mode" => auto_di.mode: di_mode,
        "control_layout" => control_layout: layout,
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
        if !(2.0..=15.).contains(&assist.stand_distance)
            || !(0.0..=100.).contains(&assist.auto_walk_ledge_percent)
            || !(0.0..=100.).contains(&assist.auto_walk_spacing_percent)
        {
            return Err("invalid ledge stop distance or Auto Walk percentage".into());
        }
        if !(TurboSettings::MIN_WALK_STRENGTH..=TurboSettings::MAX_WALK_STRENGTH)
            .contains(&self.turbo.walk_strength)
        {
            return Err("turbo_walk_strength must be 0.05..0.6".into());
        }
        if self.player_index > 7 || !(1.0..=5.0).contains(&self.lookahead) {
            return Err("player_index must be 0..7; tech_lookahead_frames must be 1..5".into());
        }
        if !(0.1..=30.0).contains(&self.auto_di.survival_speed) {
            return Err("auto_di_survival_speed must be finite and 0.1..30".into());
        }
        Ok(())
    }
}
