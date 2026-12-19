//! Shielded front-target grabs and immediate Up-B backup with independent receipts.
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;
use crate::shared::timing::NativeAttempt;
use crate::policies::ledge_trap::SEQUENCE_BUTTONS;
use crate::shared::native_input::{MAPPER_B, MAPPER_R, MAPPER_ZR};
use crate::policies::move_input::DeliveryBudget;
use crate::shared::observations::gameplay::ObservedOpponent as Target;

fn shield_ready(c: super::Context, lc: GameplayContext) -> bool {
    c.grounded && !c.stopped && !lc.stopped
        && super::ground_grab_state(c.status) && c.shield_ready
}

fn shield_output(buttons: u32, stick: [f32; 2]) -> ControllerOutput {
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

/// Checks whether target valid.
pub(super) fn target_valid(
    c: super::Context,
    lc: GameplayContext,
    e: Opponent,
    reach: Reach,
) -> bool {
    grab_distance(c, lc, e, reach).is_some()
}

fn grab_distance(c: super::Context, lc: GameplayContext, e: Opponent, reach: Reach) -> Option<f32> {
    let Reach {
        range,
        height,
        startup,
        shielded,
        ..
    } = reach;
    let Some(frames) = startup.filter(|frames| (0.0..=120.0).contains(frames) && *frames > 0.) else {
        return None;
    };
    if !lc.gameplay || !(0.0..=120.0).contains(&lc.input_delay) {
        return None;
    }
    let frames = frames + lc.input_delay;
    let offset = projected_offset(c, lc, e, frames);
    (super::can_be_vulnerable(e)
        && super::automatic_grab_target_status_with_shield(e.status, shielded)
        && c.facing.is_finite()
        && c.facing.abs() >= 0.5
        && (e.position[0] - c.position[0]) * c.facing > 0.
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
    if !lc.shield_hit {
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
    super::target_within_range([0.; 2], projected_offset(c, lc, e, frames), range, height)
}

pub(super) fn projected_offset(c: super::Context, lc: GameplayContext, e: Opponent, frames: f32) -> [f32; 2] {
    use crate::shared::observations::trajectory::Motion;
    let offset = || {
        let player = Motion { position: c.position, ..Motion::timed_player(&lc)? };
        player.offset_to(Motion::timed_target(&e)?, frames)
    };
    offset().unwrap_or([f32::NAN; 2])
}

/// Runtime Smash data carried by `Grab`.
#[derive(Default)]
pub(super) struct Grab {
    /// selected opponent/projectile target.
    target: Option<u32>,
    clock: NativeAttempt,
    delivered: bool,
    delivery_polls: DeliveryBudget,
}
impl Grab {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            target: None,
            clock: NativeAttempt::new(),
            delivered: false,
            delivery_polls: DeliveryBudget::new(),
        }
    }
    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Checks whether the feature is active.
    pub fn active(&self) -> bool {
        self.target.is_some()
    }
    /// Cancels the pending operation and clears its state.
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
            self.delivery_polls.mapped(tick);
        }
    }
    pub fn mapped_grab(&mut self, target: u32) {
        if self.target == Some(target) {
            self.delivered = true;
        }
    }
    /// Updates the toggle state from the current button sample and match state.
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
        if self.admission_lost(allowed, c, lc) {
            return ControllerOutput::default();
        }
        let enemy = if self.active() {
            let valid = super::locked_enemy(self.target, follow, &targets)
                .filter(|e| target_valid(c, lc, *e, reach));
            let Some(enemy) = valid else {
                self.cancel();
                return ControllerOutput::default();
            };
            enemy
        } else {
            let Some(enemy) = super::ranked_enemy(&targets, follow, |e| {
                grab_distance(c, lc, e, reach)
            }) else {
                return ControllerOutput::default();
            };
            self.acquire(enemy);
            enemy
        };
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
        if matches!(
            c.status,
            crate::fighters::native_states::CATCH..=crate::fighters::native_states::THROW
        ) || !lc.gameplay
            || !c.grounded
            || lc.situation != crate::fighters::native_states::situation::GROUND
            || crate::policies::ledge_trap::sequence_interrupted(c.status)
        {
            self.cancel();
            return;
        }
        self.clock.advance_pause(lc, follow, 120);
        if self.delivery_polls.exhausted() || self.clock.expired || self.clock.elapsed() >= 24. {
            self.cancel();
        }
    }
    /// True when no grab may be sampled now. Native incapacitation, a renewed
    /// shield hit or catch startup ends the previous tap; never queue it
    /// through shieldstun or force a cancel of native recovery. A delivered R
    /// keeps its receipt state while the actor is merely not ready.
    fn admission_lost(
        &mut self,
        allowed: bool,
        c: super::Context,
        lc: GameplayContext,
    ) -> bool {
        if !allowed
            || !c.grounded
            || lc.situation != crate::fighters::native_states::situation::GROUND
            || !lc.gameplay
            || lc.stopped
            || self.active()
                && (crate::policies::ledge_trap::sequence_interrupted(c.status)
                    || c.status == crate::fighters::native_states::GUARD_DAMAGE
                    // Native catch startup confirms delivery; release the input immediately.
                    || matches!(
                        c.status,
                        crate::fighters::native_states::CATCH..=crate::fighters::native_states::THROW
                    ))
        {
            self.cancel();
            return true;
        }
        let own_ready = shield_ready(c, lc) && c.can_grab;
        if !own_ready {
            self.cancel();
            return true;
        }
        false
    }
    fn acquire(&mut self, e: Opponent) {
        self.target = Some(e.id);
        self.clock = NativeAttempt::default();
        self.delivered = false;
        self.delivery_polls = DeliveryBudget::new();
    }
}

/// Runtime Smash data carried by `Timing`.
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
/// Runtime Smash data carried by `ShieldUpB`.
#[derive(Default)]
pub(super) struct ShieldUpB {
    /// selected opponent/projectile target.
    target: Option<u32>,
    clock: NativeAttempt,
    attempts: crate::policies::move_input::DeliveryBudget,
    receipt: crate::policies::move_input::UpBReceipt,
    waiting: bool,
}
impl ShieldUpB {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            target: None,
            clock: NativeAttempt::new(),
            attempts: crate::policies::move_input::DeliveryBudget::new(),
            receipt: crate::policies::move_input::UpBReceipt::new(),
            waiting: false,
        }
    }
    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Checks whether the feature is active.
    pub fn active(&self) -> bool {
        self.target.is_some()
    }
    /// Cancels the pending operation and clears its state.
    pub fn cancel(&mut self) {
        *self = Self::new();
    }
    pub fn attempted(&mut self, tick: i64, target: u32) {
        if self.target == Some(target) {
            self.attempts.mapped(tick);
        }
    }
    /// Checks whether the requested input was acknowledged by the mapper.
    pub fn mapped(&mut self, tick: i64, target: u32) {
        self.attempted(tick, target);
        if self.target == Some(target) {
            self.receipt.mapped(tick);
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
    /// Updates the toggle state from the current button sample and match state.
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
        if !allowed || !lc.gameplay || !self.receipt_pending() && !ready {
            self.cancel();
            return ControllerOutput::default();
        }
        if self.receipt_pending()
            && (!crate::policies::reaction_rules::automatic_up_b_receipt_status(
                c.status,
                lc.situation,
                false,
            ) || self.receipt.expired())
        {
            self.cancel();
            return ControllerOutput::default();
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
                if self.receipt_pending() {
                    e.position
                        .iter()
                        .chain(c.position.iter())
                        .all(|v| v.is_finite())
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
        if self.receipt_pending()
            && (self.waiting
                || !ready
                || !valid(enemy)
                || self.attempts.reached(timing.delivery)
                || self.clock.elapsed() >= f32::from(timing.delivery))
        {
            self.waiting = true;
            return ControllerOutput::default();
        };
        if self.target.is_none() {
            self.target = Some(enemy.id);
        }
        self.clock.advance_pause(lc, Some(enemy), timing.timeout);
        if self.attempts.reached(timing.delivery)
            || self.clock.expired
            || self.clock.elapsed() >= f32::from(timing.delivery)
        {
            if self.receipt_pending() && !self.clock.expired {
                self.waiting = true;
                return ControllerOutput::default();
            }
            self.cancel();
            return ControllerOutput::default();
        }
        shield_output(MAPPER_B | MAPPER_ZR, [0., 1.])
    }
}
