//! Optional grounded stick helpers. Attack buttons always remain physical.
use crate::shared::observations::gameplay::ControllerOutput;
use crate::manual_controls::ManualContext;
use crate::manual_controls::LEFT_STICK_DIRECTIONS;
use crate::manual_controls::RIGHT_STICK_DIRECTIONS;
use crate::shared::native_input::ButtonTrace;
use crate::shared::native_input::MAPPER_A;
use crate::shared::native_input::MAPPER_L;
use crate::shared::native_input::MAPPER_RIGHT_STICK_DOWN;
use crate::shared::native_input::MAPPER_RIGHT_STICK_LEFT;
use crate::shared::native_input::MAPPER_RIGHT_STICK_RIGHT;
/// `AUTO_CROUCH_RANGE` is a configuration value used by the Smash runtime.
pub const AUTO_CROUCH_RANGE: f32 = 45.0;
/// `AUTO_CROUCH_HEIGHT` is a configuration value used by the Smash runtime.
pub const AUTO_CROUCH_HEIGHT: f32 = 20.0;

/// Runtime Smash data carried by `TiltSettings`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TiltSettings {
    pub down: bool,
    pub forward: bool,
    pub up: bool,
}
impl TiltSettings {
    /// Parses configured tilt directions such as `down`, `forward,up`, or `none`.
    pub fn parse(value: &str) -> Result<Option<Self>, String> {
        let mut settings = Self::default();
        let mut any = false;
        for word in value.split([',', ' ', '|']).filter(|word| !word.is_empty()) {
            match word.to_ascii_lowercase().as_str() {
                "none" | "off" => return Ok(None),
                "down" | "d" | "dtilt" => settings.down = true,
                "forward" | "side" | "f" | "ftilt" => settings.forward = true,
                "up" | "u" | "utilt" => settings.up = true,
                _ => return Err(format!("unknown auto tilt direction {word}")),
            }
            any = true;
        }
        if any {
            Ok(Some(settings))
        } else {
            Err("auto_tilt requires at least one direction".into())
        }
    }
    pub fn any(self) -> bool {
        self.down || self.forward || self.up
    }
}

/// Stick overrides for a physical tilt. The attack input remains with the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltInput {
    pub left: [f32; 2],
    pub right: Option<[f32; 2]>,
}

/// Keep the digital side aliases consistent with an angled physical C-stick.
/// Preserve physical attack edges; a target change does not invent a press.
pub struct TiltSideAliases {
    previous: Option<u32>,
}
impl Default for TiltSideAliases {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self::new()
    }
}
impl TiltSideAliases {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self { previous: None }
    }

    pub fn apply_vertical(&mut self, mut trace: ButtonTrace) -> ButtonTrace {
        let side = MAPPER_RIGHT_STICK_LEFT | MAPPER_RIGHT_STICK_RIGHT;
        trace.held &= !side;
        trace.previous &= !side;
        trace.pressed &= !side;
        trace.released &= !side;
        self.previous = None;
        trace
    }

    /// Applies the supplied configuration or action.
    pub fn apply(&mut self, mut trace: ButtonTrace, direction: Option<f32>) -> ButtonTrace {
        let current = direction.map(|x| {
            if x < 0.0 {
                MAPPER_RIGHT_STICK_LEFT
            } else {
                MAPPER_RIGHT_STICK_RIGHT
            }
        });
        let previous = self.previous.or(current);
        let map = |bits: u32, side: Option<u32>| {
            let mask = MAPPER_RIGHT_STICK_LEFT | MAPPER_RIGHT_STICK_RIGHT;
            match side {
                Some(side) if bits & mask != 0 => (bits & !mask) | side,
                _ => bits,
            }
        };
        trace.held = map(trace.held, current);
        trace.previous = map(trace.previous, previous);
        trace.pressed = map(trace.pressed, current);
        trace.released = map(trace.released, previous);
        self.previous = current;
        trace
    }
}

/// Runtime Smash data carried by `Posture`.
#[derive(Default)]
pub struct Posture;
impl Posture {
    pub fn opponent_near(offset: Option<[f32; 2]>) -> bool {
        Self::opponent_near_with(offset, AUTO_CROUCH_RANGE, AUTO_CROUCH_HEIGHT)
    }
    pub fn opponent_near_with(offset: Option<[f32; 2]>, range: f32, height: f32) -> bool {
        offset.is_some_and(|[x, y]| {
            x.is_finite() && y.is_finite() && x.abs() <= range && y.abs() <= height
        })
    }
    /// Require clean physical neutral, including button release/history.
    /// This is a handoff check, not a timer or a delayed crouch recipe.
    pub fn idle_buttons_clear(buttons: ButtonTrace) -> bool {
        buttons.held | buttons.previous | buttons.pressed | buttons.released == 0
    }
    /// Facing preparation cannot affect aerials, other attacks or frozen
    /// locomotion. Down tilt is the exception: its hitstop can buffer a reversal.
    pub fn needs_target(status: i32, situation: i32, stopped: bool) -> bool {
        situation == crate::fighters::native_states::situation::GROUND
            && (Self::grounded_locomotion(status) && !stopped
                || status == crate::fighters::native_states::status::ATTACK_LW3)
    }
    fn grounded_locomotion(status: i32) -> bool {
        use crate::fighters::native_states::status::*;
        matches!(status, WAIT..=TURN_RUN_BRAKE | SQUAT..=SQUAT_RV)
    }
    /// Determines whether configured target.
    pub fn needs_configured_target(status: i32, situation: i32, stopped: bool) -> bool {
        Self::needs_target(status, situation, stopped)
            || situation == crate::fighters::native_states::situation::GROUND
                && matches!(
                    status,
                    crate::fighters::native_states::status::ATTACK_S3
                        | crate::fighters::native_states::status::ATTACK_HI3
                )
    }
    /// Up and forward are explicitly opted in for a C-stick mapped to Tilt Attack.
    /// Require real analog input, not a stale digital direction alias.
    pub fn configured_c_stick(
        settings: TiltSettings,
        buttons: u32,
        left: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        c: ManualContext,
    ) -> Option<([f32; 2], [f32; 2])> {
        if !Self::needs_configured_target(c.status, c.situation, c.stopped)
            || !left.iter().all(|v| v.is_finite())
            || !right.iter().all(|v| v.is_finite())
            || !c.facing.is_finite()
            || c.facing.abs() < 0.5
            || buttons & !(MAPPER_L | RIGHT_STICK_DIRECTIONS | LEFT_STICK_DIRECTIONS) != 0
        {
            return None;
        }
        let toward = target.filter(|v| v.is_finite() && v.abs() > 0.5)?.signum();
        let x = toward * 0.2;
        if settings.up && right[1] > 0.5 && right[1].abs() > right[0].abs() {
            Some(([x, left[1]], [x, 0.8]))
        } else if settings.down && right[1] < -0.5 && right[1].abs() > right[0].abs() {
            Some(([toward * 0.5, left[1]], [toward * 0.5, -0.8]))
        } else if settings.forward && right[0].abs() > 0.5 && right[0].abs() > right[1].abs() {
            Some(([toward * 0.5, left[1]], [toward * right[0].abs(), right[1]]))
        } else {
            None
        }
    }
    pub fn physical_tilt_allowed(
        c_stick_tilt_mapping: bool,
        trace: ButtonTrace,
        right: [f32; 2],
        c: ManualContext,
    ) -> bool {
        (c_stick_tilt_mapping
            || right.iter().all(|v| v.is_finite() && v.abs() <= 0.08)
                && trace.held & RIGHT_STICK_DIRECTIONS == 0)
            && (trace.held & MAPPER_A == 0
                || matches!(c.status, crate::fighters::native_states::status::ATTACK_S3
                    | crate::fighters::native_states::status::ATTACK_HI3
                    | crate::fighters::native_states::status::ATTACK_LW3)
                || Self::stable_a_direction(trace))
    }
    pub fn stable_a_direction(trace: ButtonTrace) -> bool {
        let direction = trace.held & LEFT_STICK_DIRECTIONS;
        // Some reports carry moderate analog deflection without digital aliases.
        // The analog tilt window still applies when there are no recorded flick edges.
        trace.previous & LEFT_STICK_DIRECTIONS == direction
            && (trace.pressed | trace.released) & LEFT_STICK_DIRECTIONS == 0
    }

    /// Corrects the selected physical tilt once, producing the full stick packet.
    pub fn aim_tilt(
        settings: TiltSettings,
        c_stick_tilt_mapping: bool,
        buttons: ButtonTrace,
        left: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        c: ManualContext,
    ) -> Option<TiltInput> {
        if !settings.any() || !Self::physical_tilt_allowed(c_stick_tilt_mapping, buttons, right, c) {
            return None;
        }
        Self::configured_tilt(settings, buttons.held, left, right, target, c)
    }

    fn configured_tilt(
        settings: TiltSettings,
        buttons: u32,
        left: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        c: ManualContext,
    ) -> Option<TiltInput> {
        if let Some((left, right)) = Self::configured_c_stick(settings, buttons, left, right, target, c) {
            return Some(TiltInput { left, right: Some(right) });
        }
        Self::configured_a_stick(settings, buttons, left, right, target, c)
            .map(|left| TiltInput { left, right: None })
    }

    pub fn configured_a_stick(
        settings: TiltSettings,
        buttons: u32,
        stick: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        c: ManualContext,
    ) -> Option<[f32; 2]> {
        if !Self::needs_configured_target(c.status, c.situation, c.stopped)
            || buttons & MAPPER_A == 0
            || buttons & !(MAPPER_A | LEFT_STICK_DIRECTIONS) != 0
            || !stick.iter().all(|v| v.is_finite())
            || !right.iter().all(|v| v.is_finite() && v.abs() <= 0.08)
            || !c.facing.is_finite() || c.facing.abs() < 0.5
        {
            return None;
        }
        let toward = target.filter(|v| v.is_finite() && v.abs() > 0.5)?.signum();
        let vertical = stick[1].abs() > stick[0].abs();
        let (enabled, tilt_status) = if vertical && stick[1] < -0.5 {
            (settings.down, crate::fighters::native_states::status::ATTACK_LW3)
        } else if vertical && stick[1] > 0.5 {
            (settings.up, crate::fighters::native_states::status::ATTACK_HI3)
        } else if !vertical && stick[0].abs() > 0.5 {
            (settings.forward, crate::fighters::native_states::status::ATTACK_S3)
        } else {
            return None;
        };
        if !enabled {
            return None;
        }
        let confirmed = c.status == tilt_status;
        let attacking = matches!(c.status,
            crate::fighters::native_states::status::ATTACK_LW3
                | crate::fighters::native_states::status::ATTACK_HI3
                | crate::fighters::native_states::status::ATTACK_S3);
        // Full deflection may be a smash; without native flick history only
        // moderate analog input is eligible before a matching tilt is observed.
        if attacking && !confirmed
            || !confirmed && stick.iter().any(|v| v.abs() > 0.65)
        {
            return None;
        }
        Some([toward * if vertical { 0.2 } else { stick[0].abs() }, stick[1]])
    }
    /// Samples the configured.
    pub fn sample_configured(
        &mut self,
        enabled: bool,
        crouch: bool,
        turn: bool,
        settings: TiltSettings,
        buttons: u32,
        stick: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        c: ManualContext,
    ) -> ControllerOutput {
        if enabled && turn {
            if let Some(tilt) = Self::configured_tilt(settings, buttons, stick, right, target, c) {
                return ControllerOutput {
                    stick: Some(tilt.left),
                    ..ControllerOutput::default()
                };
            }
        }
        if enabled && crouch {
            Self::idle_crouch(buttons, stick, right, c)
        } else {
            ControllerOutput::default()
        }
    }
    /// Read the real pre-map C-stick axes too: digital aliases may not exist
    /// yet on the first flick. Dominant Down avoids converting side/up tilts.
    pub fn down_c_stick(buttons: u32, right: [f32; 2]) -> bool {
        if right.iter().all(|v| v.is_finite()) && right.iter().any(|v| v.abs() > 0.2) {
            right[1] < -0.5 && right[1].abs() > right[0].abs()
        } else {
            buttons & MAPPER_RIGHT_STICK_DOWN != 0
        }
    }
    pub fn down_tilt_intent(buttons: u32, left: [f32; 2], right: [f32; 2]) -> bool {
        left[1] < -0.5 || Self::down_c_stick(buttons, right)
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        enabled: bool,
        crouch: bool,
        turn: bool,
        buttons: u32,
        stick: [f32; 2],
        target: Option<f32>,
        c: ManualContext,
    ) -> ControllerOutput {
        self.sample_controls(enabled, crouch, turn, buttons, stick, [0.0; 2], target, c)
    }
    /// Samples the controls.
    pub fn sample_controls(
        &mut self,
        enabled: bool,
        crouch: bool,
        turn: bool,
        buttons: u32,
        stick: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        c: ManualContext,
    ) -> ControllerOutput {
        if !enabled {
            return ControllerOutput::default();
        }
        if turn && Self::needs_target(c.status, c.situation, c.stopped) {
            let settings = TiltSettings { down: true, ..TiltSettings::default() };
            if let Some((left, _)) = Self::configured_c_stick(settings, buttons, stick, right, target, c) {
                return ControllerOutput { stick: Some(left), ..ControllerOutput::default() };
            }
        }
        if crouch {
            Self::idle_crouch(buttons, stick, right, c)
        } else {
            ControllerOutput::default()
        }
    }

    pub fn idle_crouch(
        buttons: u32,
        stick: [f32; 2],
        right: [f32; 2],
        c: ManualContext,
    ) -> ControllerOutput {
        // Hold through crouch animation loops; no animation timer can release it.
        if c.situation == crate::fighters::native_states::situation::GROUND
            && !c.stopped
            && Self::grounded_locomotion(c.status)
            && c.facing.is_finite() && c.facing.abs() >= 0.5
            && buttons == 0
            && right.iter().all(|v| v.is_finite() && v.abs() <= 0.08)
            && stick[0].abs() <= 0.08
            && stick[1].abs() <= 0.08
        {
            return ControllerOutput {
                stick: Some([0.0, -1.0]),
                ..ControllerOutput::default()
            };
        }
        ControllerOutput::default()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/policy_posture.rs"]
mod tests;
