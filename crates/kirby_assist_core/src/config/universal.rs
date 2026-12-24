//! Compiled startup defaults. Legacy settings parsing is only for desktop fixtures.
use super::settings::AssistSettings;
use crate::manual_controls::TurboSettings;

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
#[derive(serde::Serialize, serde::Deserialize)]
pub struct LiveSettings {
    pub enabled: bool,
    /// Enables analog stick cycling only in supported native clatter states.
    /// False by Rust fallback; independent of the runtime master switch.
    pub auto_mash: bool,
    /// Enables eligible collision-prediction tech scheduling, not forced techs.
    pub auto_tech: bool,
    /// Permit temporary releases of the active tool's owned physical buttons.
    pub takeover: bool,
    /// Limits repeated ZR requests; does not change the game's own lockout.
    pub tech_cooldown: u16,
}

impl Default for LiveSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_mash: false,
            auto_tech: true,
            takeover: true,
            tech_cooldown: DEFAULT_TECH_COOLDOWN_FRAMES,
        }
    }
}

/// Compiled controller and prediction settings. Per-fighter tuning and
/// session menu choices are applied separately; no global file is read.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct LiveConfig {
    /// Fixed-capacity decision diagnostics and callback timing.
    pub decision_trace_enabled: bool,
    /// Explicit sequence queue compensation; zero offline, opt in for online play.
    pub sequence_input_delay_frames: u8,
    /// Explicit confirmation that the physical C-stick is mapped to Tilt Attack.
    pub auto_turn_tilts_c_stick_tilt_mapping: bool,
    pub auto_sdi: bool,
    pub auto_di: crate::assistance::survival::auto_di::Settings,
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


impl Default for LiveConfig {
    fn default() -> Self {
        Self {
            decision_trace_enabled: true,
            sequence_input_delay_frames: 0,
            auto_turn_tilts_c_stick_tilt_mapping: true,
            auto_sdi: true,
            auto_di: Default::default(),
            auto_spot_dodge: true,
            controls: LiveSettings::default(),
            control_layout: crate::shared::native_input::ControlLayout::Default,
            turbo: TurboSettings { walk_strength: 0.35 },
            assist: AssistSettings { enabled: true, ..Default::default() },
            player_index: 0,
            lookahead: DEFAULT_COLLISION_LOOKAHEAD_FRAMES,
        }
    }
}

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
struct Setting<'a>(&'a toml::Value);

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
impl<'a> Setting<'a> {
    fn invalid(&self) -> String {
        "incorrect TOML value type or value".into()
    }

    fn boolean(&self) -> Result<bool, String> {
        self.0.as_bool().ok_or_else(|| self.invalid())
    }

    fn integer<T: TryFrom<i64>>(&self) -> Result<T, String> {
        self.0.as_integer().and_then(|n| T::try_from(n).ok()).ok_or_else(|| self.invalid())
    }

    fn number(&self) -> Result<f32, String> {
        self.0.as_float().map(|v| v as f32)
            .or_else(|| self.0.as_integer().map(|v| v as f32))
            .ok_or_else(|| self.invalid())
    }

    fn di_mode(&self) -> Result<crate::assistance::survival::auto_di::Mode, String> {
        use crate::assistance::survival::auto_di::Mode;
        match self.text()? {
            "adaptive" => Ok(Mode::Adaptive),
            "survival" => Ok(Mode::Survival),
            "escape" => Ok(Mode::Escape),
            _ => Err(self.invalid()),
        }
    }

    fn layout(&self) -> Result<crate::shared::native_input::ControlLayout, String> {
        self.text()?
            .eq_ignore_ascii_case("default")
            .then_some(crate::shared::native_input::ControlLayout::Default)
            .ok_or_else(|| self.invalid())
    }

    fn text(&self) -> Result<&'a str, String> {
        self.0.as_str().ok_or_else(|| self.invalid())
    }
}

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
macro_rules! universal_settings {
    ($($key:literal => $($field:ident).+ : $read:ident,)+) => {
        pub const KEYS: &'static [&'static str] = &[$($key,)+];

        pub(crate) fn apply(&mut self, key: &str, value: &toml::Value) -> Result<(), String> {
            let setting = Setting(value);
            match key {
                $($key => self.$($field).+ = setting.$read()?,)+
                _ => return Err(setting.invalid()),
            }
            Ok(())
        }
    };
}

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
impl LiveConfig {
    pub fn from_toml_table(table: &toml::Table) -> Result<Self, String> {
        let mut config = Self::default();
        for (key, value) in table {
            config.apply(key, value).map_err(|e| format!("settings.{key}: {e}"))?;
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

        // Ledge and movement
        "ledge_trap" => assist.enabled: boolean,
        "ledge_drop_defense" => assist.drop_defense: boolean,
        "turbo_walk_strength" => turbo.walk_strength: number,
        "auto_turn_tilts_c_stick_tilt_mapping" => auto_turn_tilts_c_stick_tilt_mapping: boolean,

        // Diagnostics
        "decision_trace_enabled" => decision_trace_enabled: boolean,

        // Enumerated settings
        "auto_di_mode" => auto_di.mode: di_mode,
        "control_layout" => control_layout: layout,
    }

    fn validate(&self) -> Result<(), String> {
        if self.sequence_input_delay_frames > 120 {
            return Err("sequence_input_delay_frames must be 0..120".into());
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
