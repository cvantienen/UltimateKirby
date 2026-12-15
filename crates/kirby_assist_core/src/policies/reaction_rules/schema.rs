//! Stable reaction identities, saved tokens, and validated rule fields.

/// Automatic reaction slots, kept in one place so menu, cache, and runtime
/// code cannot disagree about what a slot means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomaticEvent {
    /// Opponent ground roll.
    Roll,
    /// Opponent spot dodge.
    Spot,
    /// Opponent air dodge.
    Air,
    /// Shield grab response.
    ShieldGrab,
    /// Grab-dodge follow-up.
    GrabDodged,
    /// Shield backup response.
    ShieldBackup,
}
impl AutomaticEvent {
    /// All events in their stable serialized/cache order.
    pub const ALL: [Self; 6] = [
        Self::Roll,
        Self::Spot,
        Self::Air,
        Self::ShieldGrab,
        Self::GrabDodged,
        Self::ShieldBackup,
    ];
    /// Returns the stable slot index.
    pub const fn index(self) -> usize {
        match self {
            Self::Roll => 0,
            Self::Spot => 1,
            Self::Air => 2,
            Self::ShieldGrab => 3,
            Self::GrabDodged => 4,
            Self::ShieldBackup => 5,
        }
    }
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
    /// Converts a serialized trigger into its automatic event identity.
    pub const fn from_trigger(trigger: Trigger) -> Option<Self> {
        match trigger {
            Trigger::AutoRoll => Some(Self::Roll),
            Trigger::AutoSpot => Some(Self::Spot),
            Trigger::AutoAir => Some(Self::Air),
            Trigger::AutoShieldGrab => Some(Self::ShieldGrab),
            Trigger::AutoGrabDodged => Some(Self::GrabDodged),
            Trigger::AutoShieldBackup => Some(Self::ShieldBackup),
            _ => None,
        }
    }
    /// Converts an automatic event back to its configured trigger.
    pub const fn trigger(self) -> Trigger {
        match self {
            Self::Roll => Trigger::AutoRoll,
            Self::Spot => Trigger::AutoSpot,
            Self::Air => Trigger::AutoAir,
            Self::ShieldGrab => Trigger::AutoShieldGrab,
            Self::GrabDodged => Trigger::AutoGrabDodged,
            Self::ShieldBackup => Trigger::AutoShieldBackup,
        }
    }
}

/// Saved automatic reaction event identities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trigger {
    #[default]
    Off,
    AutoRoll,
    AutoSpot,
    AutoAir,
    AutoShieldGrab,
    AutoGrabDodged,
    AutoShieldBackup,
}
impl Trigger {
    pub const AUTO_EVENTS: [Self; 6] = [
        Self::AutoRoll,
        Self::AutoSpot,
        Self::AutoAir,
        Self::AutoShieldGrab,
        Self::AutoGrabDodged,
        Self::AutoShieldBackup,
    ];
    pub const ALL: [Self; 7] = [
        Self::Off,
        Self::AutoRoll,
        Self::AutoSpot,
        Self::AutoAir,
        Self::AutoShieldGrab,
        Self::AutoGrabDodged,
        Self::AutoShieldBackup,
    ];
    pub fn simple(self) -> Option<usize> {
        AutomaticEvent::from_trigger(self).map(AutomaticEvent::index)
    }
    pub fn auto_name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::AutoRoll => "Roll",
            Self::AutoSpot => "Enemy spot dodge",
            Self::AutoAir => "Enemy air dodge",
            Self::AutoShieldGrab => "Automatic grab (shielded)",
            Self::AutoGrabDodged => "After dodging enemy grab",
            Self::AutoShieldBackup => "Shield grab backup",
        }
    }
    pub fn token(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::AutoRoll => "auto_roll",
            Self::AutoSpot => "auto_spot_dodge",
            Self::AutoAir => "auto_air_dodge",
            Self::AutoShieldGrab => "auto_shield_grab",
            Self::AutoGrabDodged => "auto_grab_dodged",
            Self::AutoShieldBackup => "auto_shield_backup",
        }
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
        let p: Vec<_> = s.trim().split(':').collect();
        if p.len() != 3 {
            return Err("reaction = EVENT:MAX:HEIGHT".into());
        }
        let rule = Self {
            trigger: Trigger::ALL
                .into_iter()
                .find(|t| t.token() == p[0])
                .ok_or("unknown reaction event")?,
            max: p[1].parse().map_err(|_| "invalid max distance")?,
            height: p[2].parse().map_err(|_| "invalid max height")?,
        };
        rule.validate()?;
        Ok(rule)
    }
    pub fn token(self) -> String {
        format!("{}:{}:{}", self.trigger.token(), self.max, self.height)
    }
}
