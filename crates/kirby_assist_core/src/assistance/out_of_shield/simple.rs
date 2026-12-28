//! Shielded front-target grabs and immediate Up-B backup with independent receipts.
use crate::assistance::ledge_trap::SEQUENCE_BUTTONS;
use crate::assistance::move_input::{DeliveryBudget, UpBReceipt};
use crate::shared::native_input::{MAPPER_B, MAPPER_R, MAPPER_ZR};
use crate::shared::observations::gameplay::ObservedOpponent as Target;
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};
use crate::shared::timing::NativeAttempt;

pub(super) fn shield_ready(shield: super::Context, context: GameplayContext) -> bool {
    shield.grounded
        && !shield.stopped
        && !context.stopped
        && super::ground_grab_state(shield.status)
        && shield.shield_ready
}

pub(super) fn shield_output(buttons: u32, stick: [f32; 2]) -> ControllerOutput {
    ControllerOutput { owned: SEQUENCE_BUTTONS, requested: buttons, stick: Some(stick), ..Default::default() }
}

/// Reach and mode of one automatic grab admission.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    pub range: f32,
    pub height: f32,
    pub startup: Option<f32>,
    pub shielded: bool,
}

pub(super) fn target_valid(
    shield: super::Context,
    context: GameplayContext,
    opponent: Opponent,
    reach: Reach,
) -> bool {
    grab_distance(shield, context, opponent, reach).is_some()
}

fn grab_distance(
    shield: super::Context,
    context: GameplayContext,
    opponent: Opponent,
    reach: Reach,
) -> Option<f32> {
    let Reach { range, height, startup, shielded } = reach;
    let startup = startup.filter(|&frames| frames > 0. && frames <= 120.)?;
    if !context.gameplay || !(0.0..=120.0).contains(&context.input_delay) {
        return None;
    }
    if !shielded { return None; }
    response_distance(shield, context, opponent, range, height, startup + context.input_delay, true)
}

/// Shared contact gate. Grabs rank by projected distance; other responses
/// still rank by present distance after validating the same contact facts.
pub(super) fn response_distance(
    shield: super::Context, context: GameplayContext, opponent: Opponent,
    range: f32, height: f32, frames: f32, grab: bool,
) -> Option<f32> {
    let available = if grab {
        super::facing_grab_target(shield, opponent, true)
    } else {
        super::automatic_shield_target_status(opponent.status)
    };
    if !available || !super::can_be_vulnerable(opponent) || !response_timing(context, opponent, frames) {
        return None;
    }
    if !grab {
        return projected_within_range(shield, context, opponent, range, height, frames)
            .then_some((opponent.position[0] - shield.position[0]).abs());
    }
    let offset = projected_offset(shield, context, opponent, frames)?;
    (super::target_within_range([0.; 2], offset, range, height)
        && offset[0] * shield.facing > 0.)
        .then_some(offset[0].abs())
}

fn valid_motion_frame(opponent: Opponent) -> bool {
    opponent.motion.is_none_or(|motion| motion.frame.is_finite() && motion.frame >= 0.)
}

pub(super) fn timing_feasible(opponent: Opponent, startup: Option<f32>) -> bool {
    valid_motion_frame(opponent)
        && startup.is_some_and(|frames| crate::assistance::opening::known_opening(opponent, frames))
}

fn response_timing(context: GameplayContext, opponent: Opponent, frames: f32) -> bool {
    // A proximity response needs present vulnerability. Only a confirmed
    // opening may anticipate the end of invulnerability.
    let vulnerable_now = opponent.vulnerable && opponent.vulnerable_in == Some(0.);
    if !context.shield_hit && !(context.shield_proximity && vulnerable_now) {
        return timing_feasible(opponent, Some(frames));
    }
    // A shield response is an attempt even if the attacker can act first.
    // Require a known hittable target at contact, not a guaranteed punish.
    (0.0..=120.0).contains(&frames) && valid_motion_frame(opponent)
        && opponent.actionable_in.is_none_or(|frames| frames.is_finite() && frames >= 0.)
        && opponent.vulnerable_in.is_some_and(|first| (0.0..=frames).contains(&first))
}

pub(super) fn projected_within_range(
    shield: super::Context,
    context: GameplayContext,
    opponent: Opponent,
    range: f32,
    height: f32,
    frames: f32,
) -> bool {
    projected_offset(shield, context, opponent, frames)
        .is_some_and(|offset| super::target_within_range([0.; 2], offset, range, height))
}

fn projected_offset(
    shield: super::Context,
    mut context: GameplayContext,
    opponent: Opponent,
    frames: f32,
) -> Option<[f32; 2]> {
    context.position = shield.position;
    crate::shared::observations::trajectory::Motion::contact_offset(&context, &opponent, frames)
}

#[derive(Default)]
pub(super) struct Grab {
    pub(super) target: Option<u32>,
    clock: NativeAttempt,
    delivered: bool,
    delivery_polls: DeliveryBudget,
}
impl Grab {
    pub const fn new() -> Self {
        Self {
            target: None,
            clock: NativeAttempt::new(),
            delivered: false,
            delivery_polls: DeliveryBudget::new(),
        }
    }
    pub fn cancel(&mut self) -> ControllerOutput {
        *self = Self::new();
        ControllerOutput::NONE
    }
    pub fn rebase_custom_delivery(&mut self) {
        if !self.delivery_pending() {
            self.clock = NativeAttempt::default();
        }
    }
    pub fn delivery_pending(&self) -> bool {
        self.target.is_some() && self.delivered
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        if self.target.is_some() {
            self.delivery_polls.record_poll(tick);
        }
    }
    pub fn mapped_grab(&mut self, target: u32) {
        if self.target == Some(target) {
            self.delivered = true;
        }
    }
    pub fn sample(
        &mut self,
        allowed: bool,
        shield: super::Context,
        context: GameplayContext,
        targets: [Option<Target>; 8],
        follow: Option<Opponent>,
        reach: Reach,
    ) -> ControllerOutput {
        // A mapped R may still be in the game's input queue. Once delivered,
        // release control instead of switching that unresolved request to Up+B.
        if self.delivery_pending() {
            self.settle_delivered(shield, context, follow);
            return ControllerOutput::NONE;
        }
        // shield_ready requires GUARD_ON or GUARD, excluding shield damage and catch startup.
        if !allowed
            || !context.gameplay
            || context.situation != crate::fighters::native_states::situation::GROUND
            || !shield_ready(shield, context)
            || !shield.can_grab
            || self.target.is_some() && (self.delivery_polls.reached(4)
                || crate::assistance::ledge_trap::sequence_interrupted(shield.status))
        {
            return self.cancel();
        }
        let enemy = super::ranked_enemy(self.target, &targets, follow, |opponent| {
            grab_distance(shield, context, opponent, reach)
        });
        let Some(enemy) = enemy else {
            return self.cancel();
        };
        if self.target.is_none() {
            *self = Self { target: Some(enemy.id), ..Self::new() };
        }
        self.clock.advance_pause(context, Some(enemy), 120);
        if self.clock.expired || self.clock.elapsed() >= 4. {
            return self.cancel();
        }
        super::direct_shield_input(shield.status, shield_output(MAPPER_R, [0.; 2]), [0.; 2])
    }
    /// A delivered Grab emits nothing while its bounded receipt awaits native confirmation.
    pub(super) fn settle_delivered(
        &mut self,
        shield: super::Context,
        context: GameplayContext,
        follow: Option<Opponent>,
    ) {
        if !shield.grounded || !crate::assistance::defense_response::can_wait_for_grab(context, shield.status) {
            self.cancel();
            return;
        }
        self.clock.advance_pause(context, follow, 120);
        if self.delivery_polls.exhausted() || self.clock.expired
            || self.clock.elapsed() >= crate::assistance::move_input::ACCEPTANCE_TIMEOUT
        {
            self.cancel();
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Timing {
    pub delivery: u8,
    pub timeout: u16,
    /// Catalog contact startup, independent of authored input delivery length.
    pub startup: Option<f32>,
}
impl Timing {
    pub fn fallback() -> Self {
        Self { delivery: 4, timeout: 120, startup: None }
    }
}
#[derive(Default)]
pub(super) struct ShieldUpB {
    pub(super) target: Option<u32>,
    clock: NativeAttempt,
    attempts: DeliveryBudget,
    receipt: UpBReceipt,
    waiting: bool,
}
impl ShieldUpB {
    pub const fn new() -> Self {
        Self {
            target: None,
            clock: NativeAttempt::new(),
            attempts: DeliveryBudget::new(),
            receipt: UpBReceipt::new(),
            waiting: false,
        }
    }
    pub fn cancel(&mut self) -> ControllerOutput {
        *self = Self::new();
        ControllerOutput::NONE
    }
    pub fn acknowledge(&mut self, tick: i64, target: u32, delivered: bool) {
        if self.target == Some(target) {
            self.receipt.acknowledge(&mut self.attempts, tick, delivered);
        }
    }
    pub fn receipt_pending(&self) -> bool {
        self.target.is_some() && self.receipt.sent()
    }
    pub fn awaiting(&self) -> bool {
        self.receipt_pending() && self.waiting
    }
    fn delivery_over(&self, limit: u8) -> bool {
        self.attempts.reached(limit) || self.clock.elapsed() >= f32::from(limit)
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        if self.receipt_pending() {
            self.receipt.tick(tick);
        }
    }
    #[expect(clippy::too_many_arguments, reason = "preserve the shield policy signature used by host fixtures")]
    pub fn sample(
        &mut self,
        allowed: bool,
        shield: super::Context,
        context: GameplayContext,
        targets: [Option<Target>; 8],
        follow: Option<Opponent>,
        range: f32,
        height: f32,
        timing: Timing,
    ) -> ControllerOutput {
        let ready = shield_ready(shield, context) && shield.can_up_special;
        let pending = self.receipt_pending();
        let can_continue = if pending {
            !self.receipt.expired()
                && crate::assistance::reaction_rules::automatic_up_b_receipt_status(
                    shield.status,
                    context.situation,
                    false,
                )
        } else {
            ready
        };
        if !allowed || !context.gameplay || !can_continue {
            return self.cancel();
        }
        let score = |opponent| {
            if !(0.0..=120.0).contains(&context.input_delay) { return None; }
            response_distance(shield, context, opponent, range, height, timing.startup? + context.input_delay, false)
        };
        let enemy = if pending {
            super::locked_enemy(self.target, follow, &targets).filter(|opponent| {
                crate::assistance::move_input::finite_positions(opponent.position, shield.position)
            })
        } else {
            super::ranked_enemy(self.target, &targets, follow, score)
        };
        let Some(enemy) = enemy else {
            return self.cancel();
        };
        if pending && (self.waiting || !ready || score(enemy).is_none() || self.delivery_over(timing.delivery)) {
            self.waiting = true;
            return ControllerOutput::NONE;
        }
        self.target = Some(enemy.id);
        self.clock.advance_pause(context, Some(enemy), timing.timeout);
        if self.clock.expired || self.delivery_over(timing.delivery) {
            if pending && !self.clock.expired {
                self.waiting = true;
            } else {
                self.cancel();
            }
            return ControllerOutput::NONE;
        }
        shield_output(MAPPER_B | MAPPER_ZR, [0., 1.])
    }
}
