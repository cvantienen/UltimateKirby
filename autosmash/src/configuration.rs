//! Small startup settings file, intentionally unrelated to gameplay configuration.
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Appearance is stored with transport settings; changing it never changes gameplay.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MenuConfiguration {
    pub width: f32,
    pub height: f32,
    pub position_x: f32,
    pub position_y: f32,
    pub opacity: f32,
    pub rounding: f32,
    /// 0 = teal, 1 = blue, 2 = violet, 3 = amber.
    pub accent_color: u32,
}
impl Default for MenuConfiguration {
    fn default() -> Self {
        Self {
            width: 680.0,
            height: 560.0,
            position_x: 28.0,
            position_y: 28.0,
            opacity: 0.88,
            rounding: 14.0,
            accent_color: 0,
        }
    }
}
impl MenuConfiguration {
    pub fn is_valid(self) -> bool {
        [
            (self.width, 420.0, 1200.0),
            (self.height, 360.0, 680.0),
            (self.position_x, 0.0, 800.0),
            (self.position_y, 0.0, 360.0),
            (self.opacity, 0.35, 1.0),
            (self.rounding, 0.0, 24.0),
        ]
        .into_iter()
        .all(|(value, min, max)| value.is_finite() && (min..=max).contains(&value))
            && self.accent_color <= 3
    }
}

/// Switch receives computer messages on this constant UDP port.
/// Beginner explanation: think of 4244 as the Switch's network mailbox number.
pub const SWITCH_RECEIVE_PORT_NUMBER: u16 = 4244;
/// Computer receives Switch messages on this constant UDP port.
/// Beginner explanation: think of 4245 as the dashboard's network mailbox number.
pub const COMPUTER_RECEIVE_PORT_NUMBER: u16 = 4245;
/// Loaded at startup; explicitly saving menu appearance writes the same TOML file.
pub const SWITCH_CONFIGURATION_FILE_PATH: &str = "sd:/ultimate/autosmash/config.toml";

/// Validated local settings; the computer and Switch may use different send rates.
/// Beginner explanation: this controls network speed and the example number, not gameplay.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TransportConfiguration {
    /// Target sends per second; actual throughput depends on the network and scheduler.
    pub outgoing_packets_per_second: u32,
    /// Demonstration data sent to the dashboard; has no in-game effect.
    #[serde(with = "example_integer")]
    pub example_application_value: u64,
    /// Zero-based player controller for the physical Minus hide/show gesture.
    pub overlay_controller_player_index: u32,
    pub menu: MenuConfiguration,
}

impl Default for TransportConfiguration {
    /// Safe startup defaults work even when the SD configuration is absent.
    /// Beginner explanation: missing settings will not prevent the network worker starting.
    fn default() -> Self {
        Self {
            outgoing_packets_per_second: 100,
            example_application_value: 42,
            overlay_controller_player_index: 0,
            menu: MenuConfiguration::default(),
        }
    }
}

impl TransportConfiguration {
    /// Parses the entire settings file atomically, rejecting typos and out-of-range rates.
    /// Beginner explanation: one bad setting falls back to defaults instead of half-applying a file.
    pub fn parse(configuration_text: &str) -> Result<Self, String> {
        let configuration: Self =
            toml::from_str(configuration_text).map_err(|error| error.to_string())?;
        if !(1..=1000).contains(&configuration.outgoing_packets_per_second)
            || configuration.overlay_controller_player_index > 7
            || !configuration.menu.is_valid()
        {
            return Err("Configuration contains an out-of-range transport or menu setting".into());
        }
        Ok(configuration)
    }

    /// Produces genuine TOML; round-trip validation occurs before any SD-card replacement.
    pub fn to_toml(self) -> Result<String, String> {
        let text = toml::to_string_pretty(&self).map_err(|error| error.to_string())?;
        Self::parse(&text)?;
        Ok(text)
    }

    /// Converts the validated rate into a monotonic scheduling interval.
    /// Beginner explanation: the worker rests between messages rather than spinning at full CPU.
    pub fn outgoing_packet_interval(self) -> Duration {
        Duration::from_nanos(1_000_000_000 / u64::from(self.outgoing_packets_per_second))
    }
}

/// TOML integers are signed 64-bit; larger demonstration values use decimal strings without loss.
mod example_integer {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
        match i64::try_from(*value) {
            Ok(value) => serializer.serialize_i64(value),
            Err(_) => serializer.serialize_str(&value.to_string()),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Integer(u64),
            Decimal(String),
        }
        match Value::deserialize(deserializer)? {
            Value::Integer(value) => Ok(value),
            Value::Decimal(value)
                if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                value.parse().map_err(serde::de::Error::custom)
            }
            _ => Err(serde::de::Error::custom(
                "Expected an unsigned integer or decimal string",
            )),
        }
    }
}
