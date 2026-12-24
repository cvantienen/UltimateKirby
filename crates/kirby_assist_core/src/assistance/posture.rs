//! Grounded stick helpers. A tilt gesture may wait for a native turn before attacking.
use crate::fighters::native_states::{situation, status};
use crate::shared::observations::gameplay::ControllerOutput;
use crate::manual_controls::{ManualContext, LEFT_STICK_DIRECTIONS, RIGHT_STICK_DIRECTIONS};
use crate::shared::native_input::{
    ButtonTrace, MAPPER_A, MAPPER_L, MAPPER_RIGHT_STICK_DOWN, MAPPER_RIGHT_STICK_LEFT,
    MAPPER_RIGHT_STICK_RIGHT,
};
pub const AUTO_CROUCH_RANGE: f32 = 45.0;
pub const AUTO_CROUCH_HEIGHT: f32 = 20.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TiltSettings {
    pub down: bool,
    pub forward: bool,
    pub up: bool,
}
impl TiltSettings {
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

#[derive(Clone, Copy)]
struct PendingTilt {
    started: i64,
    toward: f32,
    attack: [f32; 2],
}

/// One physical tilt gesture, including short taps released during the turn.
/// Never turn for an idle target change or retry a rejected attack.
#[derive(Default)]
pub struct TiltTurn {
    pending: Option<PendingTilt>,
    right_held: bool,
    consumed: bool,
}

impl TiltTurn {
    pub const fn new() -> Self {
        Self { pending: None, right_held: false, consumed: false }
    }

    pub fn pending_down_tilt(&self) -> bool {
        self.pending.is_some_and(|tilt| tilt.attack[1] < 0.)
    }

    #[expect(clippy::too_many_arguments, reason = "preserve the public posture API used by host tests and adapters")]
    pub fn sample(
        &mut self, tick: i64, settings: TiltSettings, tilt_stick: bool, trace: ButtonTrace,
        left: [f32; 2], right: [f32; 2], target: Option<f32>, context: ManualContext,
    ) -> Option<ControllerOutput> {
        let peak = right[0].abs().max(right[1].abs());
        let tilt_stick_pressed = peak > 0.5 && !self.right_held;
        self.right_held = peak > 0.5 || self.right_held && peak > 0.2;
        let attack_pressed = trace.held & trace.pressed & MAPPER_A != 0;
        let held = trace.held & MAPPER_A != 0 || self.right_held;
        let release = ControllerOutput {
            owned: MAPPER_A | RIGHT_STICK_DIRECTIONS,
            ..ControllerOutput::default()
        };
        if !settings.any() || !right.iter().chain(&left).all(|v| v.is_finite())
            || trace.held & !(MAPPER_A | LEFT_STICK_DIRECTIONS | RIGHT_STICK_DIRECTIONS) != 0
            || !tilt_stick && self.right_held
            || self.right_held && trace.held & MAPPER_A != 0
        {
            self.pending = None;
            self.consumed = false;
            return None;
        }
        let side = Posture::tilt_direction(context, left, target).filter(|_| {
            !context.stopped && context.frame.is_finite() && context.frame >= 0.
                && matches!(context.status, status::WAIT..=status::WALK_BRAKE
                    | status::TURN | status::SQUAT..=status::SQUAT_RV)
        });
        if self.pending.is_none() {
            if self.consumed {
                self.consumed = held;
                return held.then_some(release);
            }
            let toward = side?;
            let stick = if tilt_stick_pressed && tilt_stick {
                right
            } else if attack_pressed && peak <= 0.08 {
                // Preserve full-stick smash flicks. A settled crouch + A
                // is a down tilt even when Down is held all the way.
                if left.iter().any(|v| v.abs() > 0.65)
                    && !(left[1] < -0.65 && left[0].abs() <= 0.5
                        && matches!(context.status, status::SQUAT | status::SQUAT_WAIT)
                        && Posture::stable_a_direction(trace))
                {
                    return None;
                }
                left
            } else {
                return None;
            };
            let [x, y] = stick;
            let attack = if x.abs() > y.abs() && x.abs() > 0.5 && settings.forward {
                [toward * 0.6, 0.]
            } else if y.abs() > x.abs() && y.abs() > 0.5
                && (y < 0. && settings.down || y > 0. && settings.up)
            {
                [0., y.signum() * 0.6]
            } else {
                return None;
            };
            // A direct physical tilt already facing the opponent needs no delay.
            if !tilt_stick_pressed && context.facing.signum() == toward { return None; }
            self.pending = Some(PendingTilt { started: tick, toward, attack });
        }
        let PendingTilt { started, toward, attack } = self.pending?;
        self.consumed = held;
        let enabled = if attack[0] != 0. { settings.forward }
            else if attack[1] > 0. { settings.up } else { settings.down };
        if !enabled || side != Some(toward) || !(0..=16).contains(&tick.saturating_sub(started)) {
            self.pending = None;
            return Some(release);
        }
        if context.facing.signum() != toward {
            // A walk-strength input turns without dashing. Wait for feedback,
            // since leaving a crouch takes longer than turning from stand.
            return Some(ControllerOutput { stick: Some([toward * 0.62, 0.]), ..release });
        }
        self.pending = None;
        Some(ControllerOutput { requested: MAPPER_A, stick: Some(attack), ..release })
    }
}

/// Keep the digital side aliases consistent with an angled physical C-stick.
/// Preserve physical attack edges; a target change does not invent a press.
#[derive(Default)]
pub struct TiltSideAliases {
    previous: Option<u32>,
}
impl TiltSideAliases {
    pub const fn new() -> Self {
        Self { previous: None }
    }

    pub fn apply_vertical(&mut self, trace: ButtonTrace) -> ButtonTrace {
        self.previous = None;
        trace.without(MAPPER_RIGHT_STICK_LEFT | MAPPER_RIGHT_STICK_RIGHT)
    }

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
        situation == situation::GROUND
            && (Self::grounded_locomotion(status) && !stopped || status == status::ATTACK_LW3)
    }
    fn grounded_locomotion(status: i32) -> bool {
        use crate::fighters::native_states::status::*;
        matches!(status, WAIT..=TURN_RUN_BRAKE | SQUAT..=SQUAT_RV)
    }
    fn tilt_active(status: i32) -> bool {
        matches!(status, status::ATTACK_LW3 | status::ATTACK_HI3 | status::ATTACK_S3)
    }

    pub fn needs_configured_target(status: i32, situation: i32, stopped: bool) -> bool {
        Self::needs_target(status, situation, stopped)
            || situation == situation::GROUND && matches!(status, status::ATTACK_S3 | status::ATTACK_HI3)
    }
    fn tilt_direction(context: ManualContext, left: [f32; 2], target: Option<f32>) -> Option<f32> {
        if !Self::needs_configured_target(context.status, context.situation, context.stopped)
            || !crate::fighters::valid_facing(context.facing)
            || !left.iter().all(|axis| axis.is_finite())
        {
            return None;
        }
        target.filter(|offset| offset.is_finite() && offset.abs() > 0.5).map(f32::signum)
    }

    /// Up and forward are explicitly opted in for a C-stick mapped to Tilt Attack.
    /// Require real analog input, not a stale digital direction alias.
    pub fn configured_c_stick(
        settings: TiltSettings,
        buttons: u32,
        left: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        context: ManualContext,
    ) -> Option<([f32; 2], [f32; 2])> {
        if buttons & !(MAPPER_L | RIGHT_STICK_DIRECTIONS | LEFT_STICK_DIRECTIONS) != 0
            || !right.iter().all(|axis| axis.is_finite())
        {
            return None;
        }
        let toward = Self::tilt_direction(context, left, target)?;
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
        context: ManualContext,
    ) -> bool {
        (c_stick_tilt_mapping
            || right.iter().all(|v| v.abs() <= 0.08) && trace.held & RIGHT_STICK_DIRECTIONS == 0)
            && (trace.held & MAPPER_A == 0 || Self::tilt_active(context.status) || Self::stable_a_direction(trace))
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
        context: ManualContext,
    ) -> Option<TiltInput> {
        if !settings.any() || !Self::physical_tilt_allowed(c_stick_tilt_mapping, buttons, right, context) {
            return None;
        }
        Self::configured_tilt(settings, buttons.held, left, right, target, context)
    }

    fn configured_tilt(
        settings: TiltSettings,
        buttons: u32,
        left: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        context: ManualContext,
    ) -> Option<TiltInput> {
        if let Some((left, right)) = Self::configured_c_stick(settings, buttons, left, right, target, context) {
            return Some(TiltInput { left, right: Some(right) });
        }
        Self::configured_a_stick(settings, buttons, left, right, target, context)
            .map(|left| TiltInput { left, right: None })
    }

    pub fn configured_a_stick(
        settings: TiltSettings,
        buttons: u32,
        stick: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        context: ManualContext,
    ) -> Option<[f32; 2]> {
        if buttons & !LEFT_STICK_DIRECTIONS != MAPPER_A || !right.iter().all(|axis| axis.abs() <= 0.08) {
            return None;
        }
        let toward = Self::tilt_direction(context, stick, target)?;
        let vertical = stick[1].abs() > stick[0].abs();
        let (enabled, tilt_status) = if vertical && stick[1] < -0.5 {
            (settings.down, status::ATTACK_LW3)
        } else if vertical && stick[1] > 0.5 {
            (settings.up, status::ATTACK_HI3)
        } else if !vertical && stick[0].abs() > 0.5 {
            (settings.forward, status::ATTACK_S3)
        } else {
            return None;
        };
        if !enabled {
            return None;
        }
        let confirmed = context.status == tilt_status;
        // Full deflection may be a smash; without native flick history only
        // moderate analog input is eligible before a matching tilt is observed.
        if !confirmed && (Self::tilt_active(context.status) || stick.iter().any(|v| v.abs() > 0.65)) {
            return None;
        }
        Some([toward * if vertical { 0.2 } else { stick[0].abs() }, stick[1]])
    }
    #[expect(clippy::too_many_arguments, reason = "preserve the public posture API used by host tests and adapters")]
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
        context: ManualContext,
    ) -> ControllerOutput {
        let tilt = if enabled && turn {
            Self::configured_tilt(settings, buttons, stick, right, target, context).map(|tilt| tilt.left)
        } else {
            None
        };
        Self::tilt_or_crouch(tilt, enabled && crouch, buttons, stick, right, context)
    }

    fn tilt_or_crouch(
        tilt: Option<[f32; 2]>, crouch: bool, buttons: u32,
        left: [f32; 2], right: [f32; 2], context: ManualContext,
    ) -> ControllerOutput {
        if tilt.is_some() {
            ControllerOutput { stick: tilt, ..ControllerOutput::NONE }
        } else if crouch {
            Self::idle_crouch(buttons, left, right, context)
        } else {
            ControllerOutput::NONE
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
    #[expect(clippy::too_many_arguments, reason = "preserve the public posture API used by host tests and adapters")]
    pub fn sample(
        &mut self,
        enabled: bool,
        crouch: bool,
        turn: bool,
        buttons: u32,
        stick: [f32; 2],
        target: Option<f32>,
        context: ManualContext,
    ) -> ControllerOutput {
        self.sample_controls(enabled, crouch, turn, buttons, stick, [0.0; 2], target, context)
    }
    /// Down-tilt C-stick correction only; physical A is left untouched.
    #[expect(clippy::too_many_arguments, reason = "preserve the public posture API used by host tests and adapters")]
    pub fn sample_controls(
        &mut self,
        enabled: bool,
        crouch: bool,
        turn: bool,
        buttons: u32,
        stick: [f32; 2],
        right: [f32; 2],
        target: Option<f32>,
        context: ManualContext,
    ) -> ControllerOutput {
        let tilt = if enabled && turn && Self::needs_target(context.status, context.situation, context.stopped) {
            let settings = TiltSettings { down: true, ..TiltSettings::default() };
            Self::configured_c_stick(settings, buttons, stick, right, target, context).map(|(left, _)| left)
        } else {
            None
        };
        Self::tilt_or_crouch(tilt, enabled && crouch, buttons, stick, right, context)
    }

    pub fn idle_crouch(buttons: u32, stick: [f32; 2], right: [f32; 2], context: ManualContext) -> ControllerOutput {
        // Hold through crouch animation loops; no animation timer can release it.
        if context.situation == situation::GROUND
            && !context.stopped
            && Self::grounded_locomotion(context.status)
            && crate::fighters::valid_facing(context.facing)
            && buttons == 0
            && right.iter().all(|v| v.abs() <= 0.08)
            && stick[0].abs() <= 0.08
            && stick[1].abs() <= 0.08
        {
            return ControllerOutput { stick: Some([0.0, -1.0]), ..ControllerOutput::default() };
        }
        ControllerOutput::default()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/policy_posture.rs"]
mod tests;
