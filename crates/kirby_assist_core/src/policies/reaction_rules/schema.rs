//! Stable reaction identities, saved tokens, and validated rule fields.

// Stable cache order. Each row links one observation event to its saved
// trigger, menu label, and activation mask slot.
macro_rules! reactions {
    ($($event:ident => $trigger:ident, $key:literal, $label:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum AutomaticEvent { $($event),* }
        named_enum! {
            #[derive(Default)]
            pub enum Trigger { #[default] Off => "off", $($trigger => $key),* }
        }
        impl AutomaticEvent {
            pub const ALL: [Self; Trigger::ALL.len() - 1] = [$(Self::$event),*];
            pub const fn index(self) -> usize { self as usize }
            pub const fn from_trigger(trigger: Trigger) -> Option<Self> {
                match trigger {
                    Trigger::Off => None,
                    $(Trigger::$trigger => Some(Self::$event)),*
                }
            }
            pub const fn trigger(self) -> Trigger { Trigger::AUTO_EVENTS[self.index()] }
        }
        impl Trigger {
            pub const AUTO_EVENTS: [Self; Self::ALL.len() - 1] = [$(Self::$trigger),*];
            pub fn auto_name(self) -> &'static str {
                match self { Self::Off => "Off", $(Self::$trigger => $label),* }
            }
        }
    };
}

reactions! {
    Roll => AutoRoll, "auto_roll", "Roll";
    Spot => AutoSpot, "auto_spot_dodge", "Enemy spot dodge";
    Air => AutoAir, "auto_air_dodge", "Enemy air dodge";
    ShieldGrab => AutoShieldGrab, "auto_shield_grab", "Automatic grab (shielded)";
    GrabDodged => AutoGrabDodged, "auto_grab_dodged", "After dodging enemy grab";
    ShieldBackup => AutoShieldBackup, "auto_shield_backup", "Shield grab backup";
}

impl AutomaticEvent {
    /// Observation requirements for independently enabled automatic families.
    pub const fn enabled_mask(reactions: bool, shield: bool, grab_dodge: bool) -> u8 {
        let reactions = if reactions {
            (1 << Self::Roll.index()) | (1 << Self::Spot.index()) | (1 << Self::Air.index())
        } else {
            0
        };
        let shield = if shield {
            (1 << Self::ShieldGrab.index()) | (1 << Self::ShieldBackup.index())
        } else {
            0
        };
        let dodge = if grab_dodge {
            1 << Self::GrabDodged.index()
        } else {
            0
        };
        reactions | shield | dodge
    }
}

impl Trigger {
    pub fn simple(self) -> Option<usize> {
        AutomaticEvent::from_trigger(self).map(AutomaticEvent::index)
    }
}

/// Maximum horizontal and vertical distance admitted for an automatic event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub trigger: Trigger,
    pub max: f32,
    pub height: f32,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            trigger: Trigger::Off,
            max: 25.,
            height: 12.,
        }
    }
}
impl Rule {
    pub fn active(self) -> bool {
        self.trigger != Trigger::Off
    }
    pub fn field(self, n: u8) -> String {
        match n {
            0 => format!("Auto reaction: {}", self.trigger.auto_name()),
            1 => format!("    Max X distance: {:.0}", self.max),
            _ => format!("    Max height difference: {:.0}", self.height),
        }
    }
    pub fn adjust(&mut self, n: u8, up: bool) {
        let d = if up { 1. } else { -1. };
        match n {
            0 => {
                let i = Trigger::ALL
                    .iter()
                    .position(|t| *t == self.trigger)
                    .unwrap_or(0);
                self.trigger = Trigger::ALL
                    [(i + if up { 1 } else { Trigger::ALL.len() - 1 }) % Trigger::ALL.len()];
            }
            1 => self.max = (self.max + d).clamp(0., 100.),
            2 => self.height = (self.height + d).clamp(0., 100.),
            _ => (),
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.max.is_finite()
            || !self.height.is_finite()
            || !(0. ..=100.).contains(&self.max)
            || !(0. ..=100.).contains(&self.height)
        {
            Err("reaction needs max distance and height in 0..100".into())
        } else {
            Ok(())
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        let mut parts = s.trim().split(':');
        let (Some(event), Some(max), Some(height), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err("reaction = EVENT:MAX:HEIGHT".into());
        };
        let rule = Self {
            trigger: Trigger::from_token(event).ok_or("unknown reaction event")?,
            max: max.parse().map_err(|_| "invalid max distance")?,
            height: height.parse().map_err(|_| "invalid max height")?,
        };
        rule.validate()?;
        Ok(rule)
    }
    pub fn token(self) -> String {
        format!("{}:{}:{}", self.trigger.token(), self.max, self.height)
    }
}
