//! Stable reaction identities, saved tokens, and validated rule fields.
use super::{Feedback, GameplayContext};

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

/// Serialized event identities used to select a saved response.
///
/// An event says *what was observed*, not which move to perform. The sequence's
/// actions supply controller inputs; own-state/range/side conditions admit it.
/// `Auto*` events use the simplified distance/height configuration. Other events
/// retain detailed conditions. A token remaining in this enum is not proof of
/// live support: `LedgeRegrab`, for example, is retained but inert.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trigger {
    #[default]
    /// `Off` option in the `Trigger` Smash policy state.
    Off,
    /// `Roll` option in the `Trigger` Smash policy state.
    Roll,
    /// `Crossed` option in the `Trigger` Smash policy state.
    Crossed,
    /// `Vulnerable` option in the `Trigger` Smash policy state.
    Vulnerable,
    /// `CrossVulnerable` option in the `Trigger` Smash policy state.
    CrossVulnerable,
    /// `ShieldHit` option in the `Trigger` Smash policy state.
    ShieldHit,
    /// `GrabDodged` option in the `Trigger` Smash policy state.
    GrabDodged,
    /// `LedgeRegrab` option in the `Trigger` Smash policy state.
    LedgeRegrab,
    /// `SpotDodge` option in the `Trigger` Smash policy state.
    SpotDodge,
    /// `EnemyShield` option in the `Trigger` Smash policy state.
    EnemyShield,
    /// `ShieldRoll` option in the `Trigger` Smash policy state.
    ShieldRoll,
    /// `ShieldCross` option in the `Trigger` Smash policy state.
    ShieldCross,
    /// `ShieldVulnerable` option in the `Trigger` Smash policy state.
    ShieldVulnerable,
    /// `ShieldCrossVulnerable` option in the `Trigger` Smash policy state.
    ShieldCrossVulnerable,
    /// `ShieldAway` option in the `Trigger` Smash policy state.
    ShieldAway,
    /// `ShieldAwayVulnerable` option in the `Trigger` Smash policy state.
    ShieldAwayVulnerable,
    /// `ShieldPressureVulnerable` option in the `Trigger` Smash policy state.
    ShieldPressureVulnerable,
    /// `ShieldHitVulnerable` option in the `Trigger` Smash policy state.
    ShieldHitVulnerable,
    /// `GrabDodgedVulnerable` option in the `Trigger` Smash policy state.
    GrabDodgedVulnerable,
    /// `SpotDodgeAny` option in the `Trigger` Smash policy state.
    SpotDodgeAny,
    /// `AutoRoll` option in the `Trigger` Smash policy state.
    AutoRoll,
    /// `AutoSpot` option in the `Trigger` Smash policy state.
    AutoSpot,
    /// `AutoAir` option in the `Trigger` Smash policy state.
    AutoAir,
    /// `AutoShieldGrab` option in the `Trigger` Smash policy state.
    AutoShieldGrab,
    /// `AutoGrabDodged` option in the `Trigger` Smash policy state.
    AutoGrabDodged,
    /// `AutoShieldBackup` option in the `Trigger` Smash policy state.
    AutoShieldBackup,
}
impl Trigger {
    /// Automatic events exposed in the simplified rules menu.
    pub const AUTO_EVENTS: [Self; 6] = [
        AutomaticEvent::Roll.trigger(),
        AutomaticEvent::Spot.trigger(),
        AutomaticEvent::Air.trigger(),
        AutomaticEvent::ShieldGrab.trigger(),
        AutomaticEvent::GrabDodged.trigger(),
        AutomaticEvent::ShieldBackup.trigger(),
    ];
    pub fn auto_name(self) -> &'static str {
        match self {
            Self::AutoRoll => "Roll",
            Self::AutoSpot => "Enemy spot dodge",
            Self::AutoAir => "Enemy air dodge",
            Self::AutoShieldGrab => "Automatic grab (shielded)",
            Self::AutoGrabDodged => "After dodging enemy grab",
            Self::AutoShieldBackup => "Shield grab backup",
            _ => "Reaction",
        }
    }

    /// `ALL` is a configuration value used by the Smash runtime.
    pub const ALL: [Self; 26] = [
        Self::Off,
        Self::Roll,
        Self::Crossed,
        Self::Vulnerable,
        Self::CrossVulnerable,
        Self::ShieldHit,
        Self::GrabDodged,
        Self::LedgeRegrab,
        Self::SpotDodge,
        Self::EnemyShield,
        Self::ShieldRoll,
        Self::ShieldCross,
        Self::ShieldVulnerable,
        Self::ShieldCrossVulnerable,
        Self::ShieldAway,
        Self::ShieldAwayVulnerable,
        Self::ShieldPressureVulnerable,
        Self::ShieldHitVulnerable,
        Self::GrabDodgedVulnerable,
        Self::SpotDodgeAny,
        Self::AutoRoll,
        Self::AutoSpot,
        Self::AutoAir,
        Self::AutoShieldGrab,
        Self::AutoGrabDodged,
        Self::AutoShieldBackup,
    ];
    pub fn family(self) -> usize {
        match self {
            t if t.simple().is_some() => 6,
            Self::ShieldHit | Self::ShieldHitVulnerable => 1,
            Self::GrabDodged | Self::GrabDodgedVulnerable => 2,
            Self::LedgeRegrab => 3,
            Self::SpotDodge | Self::SpotDodgeAny => 4,
            t if t.shield_pressure() => 5,
            _ => 0,
        }
    }
    pub fn simple(self) -> Option<usize> {
        AutomaticEvent::from_trigger(self).map(AutomaticEvent::index)
    }
    pub fn shield_pressure(self) -> bool {
        matches!(
            self,
            Self::EnemyShield
                | Self::ShieldRoll
                | Self::ShieldCross
                | Self::ShieldVulnerable
                | Self::ShieldCrossVulnerable
                | Self::ShieldAway
                | Self::ShieldAwayVulnerable
                | Self::ShieldPressureVulnerable
        )
    }
    /// `SHIELD_EVENTS` is a configuration value used by the Smash runtime.
    pub const SHIELD_EVENTS: [Self; 8] = [
        Self::EnemyShield,
        Self::ShieldRoll,
        Self::ShieldCross,
        Self::ShieldVulnerable,
        Self::ShieldCrossVulnerable,
        Self::ShieldAway,
        Self::ShieldAwayVulnerable,
        Self::ShieldPressureVulnerable,
    ];
    pub fn defensive(self) -> bool {
        self.shield_pressure()
            || matches!(
                self,
                Self::ShieldHit
                    | Self::ShieldHitVulnerable
                    | Self::GrabDodged
                    | Self::GrabDodgedVulnerable
                    | Self::LedgeRegrab
                    | Self::SpotDodge
                    | Self::SpotDodgeAny
            )
    }
    pub fn event_matches(self, event: Self) -> bool {
        self == event
            || matches!(
                (self, event),
                (Self::ShieldHitVulnerable, Self::ShieldHit)
                    | (Self::GrabDodgedVulnerable, Self::GrabDodged)
                    | (Self::SpotDodgeAny, Self::SpotDodge)
            )
    }
    /// Determines whether vulnerable.
    pub fn needs_vulnerable(self) -> bool {
        matches!(
            self,
            Self::ShieldHitVulnerable
                | Self::GrabDodgedVulnerable
                | Self::SpotDodge
                | Self::ShieldPressureVulnerable
        )
    }
    pub fn events(self) -> &'static [Self] {
        match self.family() {
            6 => &Self::AUTO_EVENTS,
            0 => &[
                Self::Roll,
                Self::Crossed,
                Self::Vulnerable,
                Self::CrossVulnerable,
            ],
            1 => &[Self::ShieldHit, Self::ShieldHitVulnerable],
            2 => &[Self::GrabDodged, Self::GrabDodgedVulnerable],
            3 => &[Self::LedgeRegrab],
            4 => &[Self::SpotDodge, Self::SpotDodgeAny],
            _ => &Self::SHIELD_EVENTS,
        }
    }
    /// Returns the serialized token for the value.
    pub fn token(self) -> &'static str {
        match self {
            Self::AutoShieldGrab => "auto_shield_grab",
            Self::AutoGrabDodged => "auto_grab_dodged",
            Self::AutoShieldBackup => "auto_shield_backup",
            Self::AutoRoll => "auto_roll",
            Self::AutoSpot => "auto_spot_dodge",
            Self::AutoAir => "auto_air_dodge",
            Self::Off => "off",
            Self::Roll => "roll",
            Self::Crossed => "roll_cross",
            Self::Vulnerable => "roll_vulnerable",
            Self::CrossVulnerable => "roll_cross_vulnerable",
            Self::ShieldHit => "shield_hit",
            Self::GrabDodged => "grab_dodged",
            Self::LedgeRegrab => "ledge_regrab",
            Self::SpotDodge => "spot_dodge",
            Self::EnemyShield => "enemy_shield",
            Self::ShieldRoll => "shield_roll",
            Self::ShieldCross => "shield_roll_cross",
            Self::ShieldVulnerable => "shield_roll_vulnerable",
            Self::ShieldCrossVulnerable => "shield_roll_cross_vulnerable",
            Self::ShieldAway => "shield_roll_away",
            Self::ShieldAwayVulnerable => "shield_roll_away_vulnerable",
            Self::ShieldPressureVulnerable => "shield_pressure_vulnerable",
            Self::ShieldHitVulnerable => "shield_hit_vulnerable",
            Self::GrabDodgedVulnerable => "grab_dodged_vulnerable",
            Self::SpotDodgeAny => "spot_dodge_any",
        }
    }
}
/// Available `SelfState` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelfState {
    #[default]
    /// `Any` option in the `SelfState` Smash policy state.
    Any,
    /// `Grounded` option in the `SelfState` Smash policy state.
    Grounded,
    /// `Airborne` option in the `SelfState` Smash policy state.
    Airborne,
    /// `Standing` option in the `SelfState` Smash policy state.
    Standing,
    /// `Walking` option in the `SelfState` Smash policy state.
    Walking,
    /// `Running` option in the `SelfState` Smash policy state.
    Running,
    /// `Shielding` option in the `SelfState` Smash policy state.
    Shielding,
}
impl SelfState {
    /// `ALL` is a configuration value used by the Smash runtime.
    pub const ALL: [Self; 7] = [
        Self::Any,
        Self::Grounded,
        Self::Airborne,
        Self::Standing,
        Self::Walking,
        Self::Running,
        Self::Shielding,
    ];
    /// Returns the serialized token for the value.
    pub fn token(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Grounded => "grounded",
            Self::Airborne => "airborne",
            Self::Standing => "standing",
            Self::Walking => "walking",
            Self::Running => "running",
            Self::Shielding => "shielding",
        }
    }
    pub(crate) fn matches(self, c: GameplayContext) -> bool {
        use crate::fighters::native_states::{situation, status};
        if self == Self::Any {
            return true;
        }
        if self == Self::Airborne {
            return c.situation == situation::AIR;
        }
        c.situation == situation::GROUND
            && match self {
                Self::Any | Self::Airborne => false,
                Self::Grounded => true,
                Self::Standing => c.status == status::WAIT,
                Self::Walking => c.status == status::WALK,
                Self::Running => matches!(
                    c.status,
                    status::DASH | status::RUN | status::TURN_DASH | status::TURN_RUN
                ),
                Self::Shielding => matches!(c.status, status::GUARD_ON..=status::GUARD_DAMAGE),
            }
    }
}
/// Available `Side` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    /// `Any` option in the `Side` Smash policy state.
    Any,
    /// `Front` option in the `Side` Smash policy state.
    Front,
    /// `Behind` option in the `Side` Smash policy state.
    Behind,
}
impl Side {
    /// `ALL` is a configuration value used by the Smash runtime.
    pub const ALL: [Self; 3] = [Self::Any, Self::Front, Self::Behind];
    /// Returns the serialized token for the value.
    pub fn token(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Front => "front",
            Self::Behind => "behind",
        }
    }
}
/// Activation group, independent of trigger conditions and response actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Control {
    #[default]
    /// `Menu` option in the `Control` Smash policy state.
    Menu,
    /// `ToggleX` option in the `Control` Smash policy state.
    ToggleX,
    /// `ToggleY` option in the `Control` Smash policy state.
    ToggleY,
    /// `ToggleUp` option in the `Control` Smash policy state.
    ToggleUp,
    /// `ToggleDown` option in the `Control` Smash policy state.
    ToggleDown,
    /// `ToggleLeft` option in the `Control` Smash policy state.
    ToggleLeft,
    /// `ToggleRight` option in the `Control` Smash policy state.
    ToggleRight,
}
impl Control {
    /// `ALL` is a configuration value used by the Smash runtime.
    pub const ALL: [Self; 7] = [
        Self::Menu,
        Self::ToggleX,
        Self::ToggleY,
        Self::ToggleUp,
        Self::ToggleDown,
        Self::ToggleLeft,
        Self::ToggleRight,
    ];
    /// Tests whether the requested bit is set in the value.
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
    /// Returns the serialized token for the value.
    pub fn token(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::ToggleX => "toggle_x",
            Self::ToggleY => "toggle_y",
            Self::ToggleUp => "toggle_up",
            Self::ToggleDown => "toggle_down",
            Self::ToggleLeft => "toggle_left",
            Self::ToggleRight => "toggle_right",
        }
    }
    /// Returns the display label for the value.
    pub fn label(self) -> &'static str {
        match self {
            Self::Menu => "Menu",
            Self::ToggleX => "Toggle X",
            Self::ToggleY => "Toggle Y",
            Self::ToggleUp => "Toggle D-pad Up",
            Self::ToggleDown => "Toggle D-pad Down",
            Self::ToggleLeft => "Toggle D-pad Left",
            Self::ToggleRight => "Toggle D-pad Right",
        }
    }
    /// Returns the button associated with the binding.
    pub fn button(self) -> u32 {
        use crate::manual_controls::*;
        use crate::shared::native_input::*;
        match self {
            Self::Menu => 0,
            Self::ToggleX => MAPPER_X,
            Self::ToggleY => MAPPER_Y,
            Self::ToggleUp => DPAD_UP,
            Self::ToggleDown => crate::policies::ledge_trap::DPAD_DOWN,
            Self::ToggleLeft => DPAD_LEFT,
            Self::ToggleRight => DPAD_RIGHT,
        }
    }
}
/// Runtime Smash data carried by `Rule`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub trigger: Trigger,
    pub state: SelfState,
    pub min: f32,
    pub max: f32,
    pub height: f32,
    pub side: Side,
    pub priority: u8,
    pub control: Control,
}
impl Default for Rule {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            trigger: Trigger::Off,
            state: SelfState::Any,
            min: 0.,
            max: 25.,
            height: 12.,
            side: Side::Any,
            priority: 1,
            control: Control::Menu,
        }
    }
}
impl Rule {
    /// Checks whether the feature is active.
    pub fn active(self) -> bool {
        self.trigger != Trigger::Off
    }
    /// The first failing self-state/range/height/side gate for a target at
    /// `target`, in the order shown as feedback. Non-finite geometry never fits.
    pub(crate) fn rejects(self, c: GameplayContext, target: [f32; 2]) -> Option<Feedback> {
        if !self.state.matches(c) {
            return Some(Feedback::State);
        }
        let dx = target[0] - c.position[0];
        let dy = target[1] - c.position[1];
        if !dx.is_finite() || dx.abs() < self.min || dx.abs() > self.max {
            return Some(Feedback::Range);
        }
        if !dy.is_finite() || dy.abs() > self.height {
            return Some(Feedback::Height);
        }
        let in_front = dx * c.facing;
        if matches!(self.side, Side::Front) && in_front <= 0.001
            || matches!(self.side, Side::Behind) && in_front >= -0.001
        {
            return Some(Feedback::Side);
        }
        None
    }
    pub fn field(self, n: u8) -> String {
        match n {
            0 => format!(
                "Auto reaction: {}",
                match self.trigger {
                    Trigger::AutoRoll => "Opponent roll (any)",
                    Trigger::AutoSpot => "Opponent spot dodge (any)",
                    Trigger::AutoAir => "Opponent air dodge (any)",
                    Trigger::ShieldPressureVulnerable => "Shield / shield roll vulnerable",
                    Trigger::ShieldHitVulnerable => "After shield hit: enemy vulnerable",
                    Trigger::GrabDodgedVulnerable => "After dodging grab: enemy vulnerable",
                    Trigger::SpotDodgeAny => "Any enemy spot dodge",
                    Trigger::EnemyShield => "Opponent holding shield",
                    Trigger::ShieldRoll => "Roll out of shield",
                    Trigger::ShieldCross => "Shield roll crossed me",
                    Trigger::ShieldVulnerable => "Shield roll vulnerable",
                    Trigger::ShieldCrossVulnerable => "Shield roll crossed + vulnerable",
                    Trigger::ShieldAway => "Roll away out of shield",
                    Trigger::ShieldAwayVulnerable => "Shield roll away + vulnerable",
                    Trigger::SpotDodge => "Opponent spot dodge vulnerable",
                    Trigger::ShieldHit => "After shield hit",
                    Trigger::GrabDodged => "After dodging grab",
                    Trigger::LedgeRegrab => "Vulnerable ledge hang / regrab",
                    _ => self.trigger.token(),
                }
            ),
            1 => format!("    My state: {}", self.state.token()),
            2 => format!("    Min X distance: {:.0}", self.min),
            3 => format!("    Max X distance: {:.0}", self.max),
            4 => format!("    Max height difference: {:.0}", self.height),
            5 => format!("    Enemy side: {}", self.side.token()),
            6 => format!("    Priority: {} (1 first)", self.priority),
            _ if self.trigger.shield_pressure() => {
                "    Mode control: Shield pressure ON/OFF".into()
            }
            _ if self.trigger.family() == Trigger::SpotDodge.family() => {
                "    Mode control: Spot punish ON/OFF".into()
            }
            _ if self.trigger.family() == Trigger::ShieldHit.family() => {
                "    Mode control: Out of shield ON/OFF".into()
            }
            _ if self.trigger == Trigger::LedgeRegrab => {
                "    Mode control: Ledge regrab punish (while ledge assist active)".into()
            }
            _ if self.trigger.family() == Trigger::GrabDodged.family() => {
                "    Mode control: Grab dodge + punish ON/OFF".into()
            }
            _ => format!(
                "    Mode control: {}{}",
                self.control.label(),
                if self.control == Control::Menu {
                    ""
                } else {
                    " (replaces button input)"
                }
            ),
        }
    }
    pub fn adjust(&mut self, n: u8, up: bool) {
        /// Advances the selected choice to the next value.
        fn cycle<T: Copy + PartialEq>(v: &mut T, all: &[T], up: bool) {
            let i = all.iter().position(|x| x == v).unwrap_or(0);
            *v = all[(i + if up { 1 } else { all.len() - 1 }) % all.len()]
        }
        let d = if up { 1. } else { -1. };
        match n {
            0 => {
                cycle(&mut self.trigger, &Trigger::ALL, up);
                if self.trigger == Trigger::LedgeRegrab {
                    cycle(&mut self.trigger, &Trigger::ALL, up);
                }
                if self.trigger.defensive() {
                    self.control = Control::Menu;
                }
            }
            1 => cycle(&mut self.state, &SelfState::ALL, up),
            2 => self.min = (self.min + d).clamp(0., self.max),
            3 => self.max = (self.max + d).clamp(self.min, 100.),
            4 => self.height = (self.height + d).clamp(0., 100.),
            5 => cycle(&mut self.side, &Side::ALL, up),
            7 if self.trigger.defensive() => self.control = Control::Menu,
            7 => cycle(&mut self.control, &Control::ALL, up),
            _ => {
                self.priority = if up {
                    self.priority.saturating_add(1).min(8)
                } else {
                    self.priority.saturating_sub(1).max(1)
                }
            }
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if (self.trigger.defensive() || self.trigger.simple().is_some())
            && self.control != Control::Menu
        {
            return Err("defensive reactions use their ON/OFF mode, not a button control".into());
        }
        if ![self.min, self.max, self.height]
            .iter()
            .all(|x| x.is_finite())
            || self.min < 0.
            || self.max < self.min
            || self.max > 100.
            || !(0. ..=100.).contains(&self.height)
            || !(1..=8).contains(&self.priority)
        {
            Err("reaction needs 0 <= min <= max <= 100, height 0..100 and priority 1..8".into())
        } else {
            Ok(())
        }
    }
    /// Parses the supplied source into the module’s validated representation.
    pub fn parse(s: &str) -> Result<Self, String> {
        let p: Vec<_> = s.trim().split(':').take(9).collect();
        if p.len() == 3 {
            let trigger = Trigger::ALL
                .into_iter()
                .find(|t| t.token() == p[0] && t.simple().is_some())
                .ok_or("short reaction syntax requires an auto-react event")?;
            let rule = Self {
                trigger,
                state: SelfState::Grounded,
                min: 0.,
                max: p[1].parse().map_err(|_| "invalid max distance")?,
                height: p[2].parse().map_err(|_| "invalid max height")?,
                side: Side::Any,
                priority: 1,
                control: Control::Menu,
            };
            rule.validate()?;
            return Ok(rule);
        }
        if p.len() != 7 && p.len() != 8 {
            return Err("reaction = TRIGGER:STATE:MIN:MAX:HEIGHT:SIDE:PRIORITY[:CONTROL]".into());
        }
        let r = Self {
            trigger: Trigger::ALL
                .into_iter()
                .find(|x| x.token() == p[0])
                .ok_or("unknown reaction trigger")?,
            state: SelfState::ALL
                .into_iter()
                .find(|x| x.token() == p[1])
                .ok_or("unknown reaction state")?,
            min: p[2].parse().map_err(|_| "invalid reaction min")?,
            max: p[3].parse().map_err(|_| "invalid reaction max")?,
            height: p[4].parse().map_err(|_| "invalid reaction height")?,
            side: Side::ALL
                .into_iter()
                .find(|x| x.token() == p[5])
                .ok_or("unknown reaction side")?,
            priority: p[6].parse().map_err(|_| "invalid reaction priority")?,
            control: match p.get(7) {
                None => Control::Menu,
                Some(value) => Control::ALL
                    .into_iter()
                    .find(|c| c.token() == *value)
                    .ok_or("unknown reaction control")?,
            },
        };
        r.validate()?;
        Ok(if r.trigger.simple().is_some() {
            Self {
                state: SelfState::Grounded,
                min: 0.,
                side: Side::Any,
                priority: 1,
                control: Control::Menu,
                ..r
            }
        } else {
            r
        })
    }
    /// Returns the serialized token for the value.
    pub fn token(self) -> String {
        if self.trigger.simple().is_some() {
            return format!("{}:{}:{}", self.trigger.token(), self.max, self.height);
        }
        let token = format!(
            "{}:{}:{}:{}:{}:{}:{}",
            self.trigger.token(),
            self.state.token(),
            self.min,
            self.max,
            self.height,
            self.side.token(),
            self.priority
        );
        if self.control == Control::Menu {
            token
        } else {
            format!("{token}:{}", self.control.token())
        }
    }
}
