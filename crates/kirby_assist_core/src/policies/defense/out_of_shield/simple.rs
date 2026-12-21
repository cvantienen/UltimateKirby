//! Shielded front-target grabs and immediate Up-B backup with independent receipts.
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};
use crate::shared::timing::NativeAttempt;
use crate::policies::ledge_trap::SEQUENCE_BUTTONS;
use crate::shared::native_input::{MAPPER_B, MAPPER_R, MAPPER_ZR};
use crate::policies::move_input::{DeliveryBudget, UpBReceipt};
use crate::shared::observations::gameplay::ObservedOpponent as Target;

fn shield_ready(c: super::Context, lc: GameplayContext) -> bool {
    c.grounded && !c.stopped && !lc.stopped
        && super::ground_grab_state(c.status) && c.shield_ready
}

pub(super) fn shield_output(buttons: u32, stick: [f32; 2]) -> ControllerOutput {
    ControllerOutput {
        owned: SEQUENCE_BUTTONS,
        requested: buttons,
        stick: Some(stick),
        ..Default::default()
    }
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
    c: super::Context,
    lc: GameplayContext,
    e: Opponent,
    reach: Reach,
) -> bool {
    grab_distance(c, lc, e, reach).is_some()
}

fn grab_distance(c: super::Context, lc: GameplayContext, e: Opponent, reach: Reach) -> Option<f32> {
    let Reach { range, height, startup, shielded } = reach;
    let frames = startup.filter(|frames| (0.0..=120.0).contains(frames) && *frames > 0.)?;
    if !lc.gameplay || !(0.0..=120.0).contains(&lc.input_delay) {
        return None;
    }
    let frames = frames + lc.input_delay;
    let offset = projected_offset(c, lc, e, frames)?;
    (super::can_be_vulnerable(e)
        && super::facing_grab_target(c, e, shielded)
        && offset[0] * c.facing > 0.
        && super::target_within_range([0.; 2], offset, range, height)
        && response_timing(lc, e, Some(frames)))
        .then_some(offset[0].abs())
}

pub(super) fn timing_feasible(e: Opponent, startup: Option<f32>) -> bool {
    use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    if e.motion.is_some_and(|motion| !motion.frame.is_finite() || motion.frame < 0.) {
        return false;
    }
    startup.and_then(|frames| ContactEstimate::new(frames, ContactConfidence::Estimated))
        .is_some_and(|contact| crate::shared::observations::gameplay::PunishOpportunity::from_opponent(
            e, contact, 0.,
        ).within_known_opening())
}

pub(super) fn response_timing(lc: GameplayContext, e: Opponent, startup: Option<f32>) -> bool {
    // A proximity response needs present vulnerability. Only a confirmed
    // opening may anticipate the end of invulnerability.
    if !lc.shield_hit && !(lc.shield_proximity && e.vulnerable && e.vulnerable_in == Some(0.)) {
        return timing_feasible(e, startup);
    }
    // A shield response is an attempt even if the attacker can act first.
    // Require a known hittable target at contact, not a guaranteed punish.
    let Some(frames) = startup.filter(|f| (0.0..=120.0).contains(f)) else {
        return false;
    };
    e.motion.is_none_or(|m| m.frame.is_finite() && m.frame >= 0.)
        && e.actionable_in.is_none_or(|frames| frames.is_finite() && frames >= 0.)
        && e.vulnerable_in
            .is_some_and(|first| (0.0..=frames).contains(&first))
}

pub(super) fn projected_within_range(
    c: super::Context,
    lc: GameplayContext,
    e: Opponent,
    range: f32,
    height: f32,
    frames: f32,
) -> bool {
    projected_offset(c, lc, e, frames)
        .is_some_and(|offset| super::target_within_range([0.; 2], offset, range, height))
}

pub(super) fn projected_offset(c: super::Context, mut lc: GameplayContext, e: Opponent, frames: f32) -> Option<[f32; 2]> {
    lc.position = c.position;
    crate::shared::observations::trajectory::Motion::contact_offset(&lc, &e, frames)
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
        c: super::Context,
        lc: GameplayContext,
        targets: [Option<Target>; 8],
        follow: Option<Opponent>,
        reach: Reach,
    ) -> ControllerOutput {
        if self.active() && !self.delivery_pending() && self.delivery_polls.reached(4) {
            self.cancel();
            return ControllerOutput::default();
        }
        // A mapped R may still be in the game's input queue. Once delivered,
        // release control instead of switching that unresolved request to Up+B.
        if self.delivery_pending() {
            self.settle_delivered(c, lc, follow);
            return ControllerOutput::default();
        }
        // shield_ready requires GUARD_ON or GUARD, excluding shield damage and catch startup.
        if !allowed || !lc.gameplay || lc.situation != crate::fighters::native_states::situation::GROUND
            || !shield_ready(c, lc) || !c.can_grab
            || self.active() && crate::policies::ledge_trap::sequence_interrupted(c.status)
        {
            self.cancel();
            return ControllerOutput::NONE;
        }
        let enemy = if self.active() {
            super::locked_enemy(self.target, follow, &targets).filter(|e| target_valid(c, lc, *e, reach))
        } else {
            super::ranked_enemy(&targets, follow, |e| grab_distance(c, lc, e, reach))
        };
        let Some(enemy) = enemy else {
            self.cancel();
            return ControllerOutput::NONE;
        };
        if !self.active() { self.acquire(enemy); }
        self.clock.advance_pause(lc, Some(enemy), 120);
        if self.clock.expired || self.clock.elapsed() >= 4. {
            self.cancel();
            return ControllerOutput::default();
        }
        super::direct_shield_input(c.status, shield_output(MAPPER_R, [0.; 2]), [0.; 2])
    }
    /// A delivered Grab emits nothing while its bounded receipt awaits native confirmation.
    fn settle_delivered(
        &mut self,
        c: super::Context,
        lc: GameplayContext,
        follow: Option<Opponent>,
    ) {
        if !c.grounded || !crate::policies::defense_response::can_wait_for_grab(lc, c.status) {
            self.cancel();
            return;
        }
        self.clock.advance_pause(lc, follow, 120);
        if self.delivery_polls.exhausted() || self.clock.expired || self.clock.elapsed() >= 24. {
            self.cancel();
        }
    }
    fn acquire(&mut self, e: Opponent) {
        self.target = Some(e.id);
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
        Self {
            delivery: 4,
            timeout: 120,
            startup: None,
        }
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
        c: super::Context,
        lc: GameplayContext,
        targets: [Option<Target>; 8],
        follow: Option<Opponent>,
        range: f32,
        height: f32,
        timing: Timing,
    ) -> ControllerOutput {
        let ready = shield_ready(c, lc) && c.can_up_special;
        let pending = self.receipt_pending();
        let can_continue = if pending {
            !self.receipt.expired() && crate::policies::reaction_rules::automatic_up_b_receipt_status(
                c.status, lc.situation, false,
            )
        } else {
            ready
        };
        if !allowed || !lc.gameplay || !can_continue {
            self.cancel();
            return ControllerOutput::NONE;
        }
        let startup = timing.startup.map(|frames| frames + lc.input_delay);
        let valid = |e: Opponent| {
            lc.input_delay.is_finite()
                && (0.0..=120.0).contains(&lc.input_delay)
                && response_timing(lc, e, startup)
                && startup.is_some_and(|frames| projected_within_range(c, lc, e, range, height, frames))
                && super::can_be_vulnerable(e)
                && super::automatic_shield_target_status(e.status)
        };
        let enemy = if let Some(id) = self.target {
            super::locked_enemy(Some(id), follow, &targets).filter(|e| {
                if pending {
                    crate::policies::move_input::finite_positions(e.position, c.position)
                } else {
                    valid(*e)
                }
            })
        } else {
            super::nearest_enemy(c.position[0], &targets, follow, valid)
        };
        let Some(enemy) = enemy else {
            self.cancel();
            return ControllerOutput::default();
        };
        let delivery_over = |response: &Self| response.attempts.reached(timing.delivery)
            || response.clock.elapsed() >= f32::from(timing.delivery);
        if pending && (self.waiting || !ready || !valid(enemy) || delivery_over(self)) {
            self.waiting = true;
            return ControllerOutput::NONE;
        }
        self.target = Some(enemy.id);
        self.clock.advance_pause(lc, Some(enemy), timing.timeout);
        if self.clock.expired || delivery_over(self) {
            if pending && !self.clock.expired { self.waiting = true; } else { self.cancel(); }
            return ControllerOutput::NONE;
        }
        shield_output(MAPPER_B | MAPPER_ZR, [0., 1.])
    }
}
