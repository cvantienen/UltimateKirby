//! Shielded front-target grabs and immediate Up-B backup with independent receipts.
use crate::policies::ledge_trap::SEQUENCE_BUTTONS;
use crate::policies::move_input::{DeliveryBudget, UpBReceipt};
use crate::shared::native_input::{MAPPER_B, MAPPER_R, MAPPER_ZR};
use crate::shared::observations::gameplay::ObservedOpponent as Target;
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};
use crate::shared::timing::NativeAttempt;

fn shield_ready(shield: super::Context, context: GameplayContext) -> bool {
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
    let frames = startup + context.input_delay;
    let offset = projected_offset(shield, context, opponent, frames)?;
    (super::can_be_vulnerable(opponent)
        && super::facing_grab_target(shield, opponent, shielded)
        && offset[0] * shield.facing > 0.
        && super::grab_contact_height(shield, context, opponent, offset[1])
        && super::target_within_range([0.; 2], offset, range, height)
        && response_timing(context, opponent, Some(frames)))
    .then_some(offset[0].abs())
}

pub(super) fn timing_feasible(opponent: Opponent, startup: Option<f32>) -> bool {
    use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    if opponent.motion.is_some_and(|motion| !motion.frame.is_finite() || motion.frame < 0.) {
        return false;
    }
    startup.and_then(|frames| ContactEstimate::new(frames, ContactConfidence::Estimated)).is_some_and(
        |contact| {
            crate::shared::observations::gameplay::PunishOpportunity::from_opponent(opponent, contact, 0.)
                .within_known_opening()
        },
    )
}

pub(super) fn response_timing(context: GameplayContext, opponent: Opponent, startup: Option<f32>) -> bool {
    // A proximity response needs present vulnerability. Only a confirmed
    // opening may anticipate the end of invulnerability.
    if !context.shield_hit
        && !(context.shield_proximity && opponent.vulnerable && opponent.vulnerable_in == Some(0.))
    {
        return timing_feasible(opponent, startup);
    }
    // A shield response is an attempt even if the attacker can act first.
    // Require a known hittable target at contact, not a guaranteed punish.
    let Some(frames) = startup.filter(|f| (0.0..=120.0).contains(f)) else {
        return false;
    };
    opponent.motion.is_none_or(|m| m.frame.is_finite() && m.frame >= 0.)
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

pub(super) fn projected_offset(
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
    target: Option<u32>,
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
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    pub fn active(&self) -> bool {
        self.target.is_some()
    }
    pub fn cancel(&mut self) {
        *self = Self::new();
    }
    pub fn rebase_custom_delivery(&mut self) {
        if !self.delivery_pending() {
            self.clock = NativeAttempt::default();
        }
    }
    pub fn delivery_pending(&self) -> bool {
        self.active() && self.delivered
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        if self.active() {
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
        if self.active() && self.delivery_polls.reached(4)
            || !allowed
            || !context.gameplay
            || context.situation != crate::fighters::native_states::situation::GROUND
            || !shield_ready(shield, context)
            || !shield.can_grab
            || self.active() && crate::policies::ledge_trap::sequence_interrupted(shield.status)
        {
            self.cancel();
            return ControllerOutput::NONE;
        }
        let enemy = if self.active() {
            super::locked_enemy(self.target, follow, &targets)
                .filter(|opponent| target_valid(shield, context, *opponent, reach))
        } else {
            super::ranked_enemy(&targets, follow, |opponent| grab_distance(shield, context, opponent, reach))
        };
        let Some(enemy) = enemy else {
            self.cancel();
            return ControllerOutput::NONE;
        };
        if !self.active() {
            self.acquire(enemy);
        }
        self.clock.advance_pause(context, Some(enemy), 120);
        if self.clock.expired || self.clock.elapsed() >= 4. {
            self.cancel();
            return ControllerOutput::NONE;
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
        if !shield.grounded || !crate::policies::defense_response::can_wait_for_grab(context, shield.status) {
            self.cancel();
            return;
        }
        self.clock.advance_pause(context, follow, 120);
        if self.delivery_polls.exhausted() || self.clock.expired || self.clock.elapsed() >= 24. {
            self.cancel();
        }
    }
    fn acquire(&mut self, opponent: Opponent) {
        self.target = Some(opponent.id);
        self.clock = NativeAttempt::default();
        self.delivered = false;
        self.delivery_polls = DeliveryBudget::new();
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
    target: Option<u32>,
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
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    pub fn active(&self) -> bool {
        self.target.is_some()
    }
    pub fn cancel(&mut self) {
        *self = Self::new();
    }
    pub fn acknowledge(&mut self, tick: i64, target: u32, delivered: bool) {
        if self.target == Some(target) {
            self.attempts.record_poll(tick);
            if delivered {
                self.receipt.mapped(tick);
            }
        }
    }
    pub fn receipt_pending(&self) -> bool {
        self.active() && self.receipt.sent()
    }
    pub fn awaiting(&self) -> bool {
        self.receipt_pending() && self.waiting
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        if self.receipt_pending() {
            self.receipt.tick(tick);
        }
    }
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
                && crate::policies::reaction_rules::automatic_up_b_receipt_status(
                    shield.status,
                    context.situation,
                    false,
                )
        } else {
            ready
        };
        if !allowed || !context.gameplay || !can_continue {
            self.cancel();
            return ControllerOutput::NONE;
        }
        let startup = timing.startup.map(|frames| frames + context.input_delay);
        let valid = |opponent: Opponent| {
            (0.0..=120.0).contains(&context.input_delay)
                && response_timing(context, opponent, startup)
                && startup.is_some_and(|frames| {
                    projected_within_range(shield, context, opponent, range, height, frames)
                })
                && super::can_be_vulnerable(opponent)
                && super::automatic_shield_target_status(opponent.status)
        };
        let enemy = if let Some(id) = self.target {
            super::locked_enemy(Some(id), follow, &targets).filter(|opponent| {
                if pending {
                    crate::policies::move_input::finite_positions(opponent.position, shield.position)
                } else {
                    valid(*opponent)
                }
            })
        } else {
            super::nearest_enemy(shield.position[0], &targets, follow, valid)
        };
        let Some(enemy) = enemy else {
            self.cancel();
            return ControllerOutput::NONE;
        };
        let delivery_over = |response: &Self| {
            response.attempts.reached(timing.delivery)
                || response.clock.elapsed() >= f32::from(timing.delivery)
        };
        if pending && (self.waiting || !ready || !valid(enemy) || delivery_over(self)) {
            self.waiting = true;
            return ControllerOutput::NONE;
        }
        self.target = Some(enemy.id);
        self.clock.advance_pause(context, Some(enemy), timing.timeout);
        if self.clock.expired || delivery_over(self) {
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
