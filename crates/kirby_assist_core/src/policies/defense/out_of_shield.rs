//! Confirmed shield-contact responses. Inputs only; never force native states.
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::Opponent;
use crate::shared::observations::gameplay::ObservedOpponent as ObservedTarget;
#[path = "out_of_shield/automatic.rs"]
mod automatic;
pub(super) use crate::policies::opening::Contact;
#[path = "out_of_shield/simple.rs"]
mod simple;
pub use automatic::{AutomaticConfig, AutomaticLimits};

/// Keeps the out-of-shield policy and its current proposal under one lifecycle.
#[derive(Default)]
pub struct Runtime {
    policy: OutOfShield,
    actor: Option<(u32, i32)>,
    hit_actor: Option<u32>,
    in_damage: bool,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: OutOfShield::new(),
            actor: None,
            hit_actor: None,
            in_damage: false,
            output: ControllerOutput::NONE,
        }
    }

    pub fn policy(&self) -> &OutOfShield {
        &self.policy
    }
    pub fn policy_mut(&mut self) -> &mut OutOfShield {
        &mut self.policy
    }
    pub fn output(&self) -> ControllerOutput {
        self.output
    }

    /// Observe native shield damage independently of competing owners.
    /// Spend the hit once on the first safe, actionable observation, even when
    /// another owner blocks its response; never defer it into a later opening.
    pub fn admit_hit(&mut self, allowed: bool, status: i32, c: Context) -> bool {
        use crate::fighters::native_states::GUARD_DAMAGE;
        if self.actor != Some((c.object, c.kind)) {
            *self = Self::new();
            self.actor = Some((c.object, c.kind));
        }
        let damage = status == GUARD_DAMAGE;
        if !c.grounded || !shielding(status) {
            self.hit_actor = None;
        } else if damage && !self.in_damage {
            self.hit_actor = Some(c.object);
        }
        self.in_damage = damage;
        let armed = self.hit_actor == Some(c.object);
        if armed && c.shield_ready && !c.stopped && !c.threatened {
            self.hit_actor = None;
        }
        allowed && (armed || self.policy.target().is_some() || self.policy.configured_committed())
    }

    /// A release never spends the shield hit or the first frame of a recipe.
    /// Recheck all targets and transitions on the next observation.
    pub fn defer_initial_press(&mut self) -> bool {
        if self.policy.grab_delivery_pending() || self.policy.up_b_delivery_started()
            || self.policy.target().is_none()
        {
            return false;
        }
        let Some((object, _)) = self.actor else { return false };
        self.hit_actor = Some(object);
        self.policy.cancel_pending();
        self.output = self.output.release_press();
        true
    }

    pub fn begin_guard_update(&mut self) {
        self.policy.guard_hold.begin_update();
    }

    /// Passive protection must not lock out a dodge or a fresh counter.
    pub fn passive_guard(&self) -> bool {
        self.policy.guard_tail_armed && !self.policy.configured_response
            && self.policy.target().is_none()
            && self.output.requested == crate::shared::native_input::MAPPER_ZR
    }

    pub fn evaluate(&mut self, sample: impl FnOnce(&mut OutOfShield) -> ControllerOutput) {
        self.output = sample(&mut self.policy);
    }

    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }

    /// Cancel losing input, not the independently observed shield contact.
    pub fn cancel_pending(&mut self) {
        self.policy.cancel_pending();
        self.clear_output();
    }

    pub fn suspend_automatic(&mut self) {
        self.policy.suspend_automatic();
        self.clear_output();
    }

    pub fn acknowledge_grab(&mut self, tick: i64, target: u32) {
        self.policy.mapped_grab(tick, target);
    }

    pub fn acknowledge_mapped_grab(&mut self, tick: i64, target: u32, buttons: u32) {
        if buttons & crate::shared::native_input::MAPPED_CATCH != 0 {
            self.acknowledge_grab(tick, target);
        }
    }

    pub fn delivery_tick(&mut self, tick: i64) {
        self.policy.delivery_tick(tick);
    }

    pub fn acknowledge_up_special(&mut self, tick: i64, target: u32, delivered: bool) {
        self.policy.attempted_up_special(tick, target);
        if delivered {
            self.policy.mapped_up_special(tick, target);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// Gets the copied target result.
fn copied_target(target: &ObservedTarget) -> Opponent {
    target.opponent(target.situation, None)
}

/// The locked target: live follow facts first, else the copied snapshot.
pub(super) fn locked_enemy(
    id: Option<u32>,
    follow: Option<Opponent>,
    targets: &[Option<ObservedTarget>; 8],
) -> Option<Opponent> {
    follow.filter(|e| Some(e.id) == id).or_else(|| {
        targets
            .iter()
            .flatten()
            .find(|t| Some(t.id) == id)
            .map(copied_target)
    })
}

/// The horizontally nearest acceptable fighter; live follow facts replace its snapshot.
pub(super) fn nearest_enemy(
    origin: f32,
    targets: &[Option<ObservedTarget>; 8],
    follow: Option<Opponent>,
    mut accept: impl FnMut(Opponent) -> bool,
) -> Option<Opponent> {
    ranked_enemy(targets, follow, |e| accept(e).then_some((e.position[0] - origin).abs()))
}

/// Score once per candidate. A fresh follow sample supersedes the roster snapshot.
fn ranked_enemy(
    targets: &[Option<ObservedTarget>; 8],
    follow: Option<Opponent>,
    mut score: impl FnMut(Opponent) -> Option<f32>,
) -> Option<Opponent> {
    targets.iter().flatten()
        .filter(|target| follow.is_none_or(|enemy| enemy.id != target.id))
        .map(copied_target)
        .chain(follow)
        .filter_map(|enemy| Some((score(enemy)?, enemy)))
        .min_by(|(a, left), (b, right)| a.total_cmp(b).then(left.id.cmp(&right.id)))
        .map(|(_, enemy)| enemy)
}

/// Checks whether target within range.
pub(super) fn target_within_range(
    origin: [f32; 2],
    target: [f32; 2],
    range: f32,
    height: f32,
) -> bool {
    range.is_finite()
        && range > 0.
        && height.is_finite()
        && height >= 0.
        && origin
            .iter()
            .chain(target.iter())
            .all(|value| value.is_finite())
        && (target[0] - origin[0]).abs() <= range
        && (target[1] - origin[1]).abs() <= height
}

/// Only shield states may start an automatic shield grab.
pub fn ground_grab_state(status: i32) -> bool {
    matches!(
        status,
        crate::fighters::native_states::GUARD_ON | crate::fighters::native_states::GUARD
    )
}

/// GUARD_OFF lies between GUARD and GUARD_DAMAGE in the native enum.
pub fn shielding(status: i32) -> bool {
    ground_grab_state(status) || status == crate::fighters::native_states::GUARD_DAMAGE
}

/// A verified zero-stun guard observation can admit an out-of-shield input
/// before the status transitions away from GUARD_DAMAGE.
pub fn shield_action_status(status: i32, stun: Option<i32>) -> i32 {
    use crate::fighters::native_states::{GUARD, GUARD_DAMAGE};
    if status == GUARD_DAMAGE && stun == Some(0) { GUARD } else { status }
}

/// Only populate these facts after confirming grounded guard and zero stun.
/// The default leaves the shield hit pending if observation was unavailable.
#[derive(Default)]
pub struct ShieldReadiness {
    pub no_target: bool,
    pub can_grab: bool,
    pub can_jump: bool,
    pub can_up_special: bool,
}

impl ShieldReadiness {
    /// Guard can return before any transition opens. Spend the hit once an
    /// action is legal, or discard it if the attacker has already left.
    pub fn ready(&self) -> bool {
        self.no_target || self.can_grab || self.can_jump || self.can_up_special
    }
}

fn can_be_vulnerable(enemy: Opponent) -> bool {
    enemy.vulnerable || enemy.vulnerable_in.is_some_and(|frames| frames > 0.)
}
/// Held guard permits direct shield grab using native standing-catch readiness.
pub fn automatic_grab_ready(status: i32, enabled: impl FnMut(i32) -> bool) -> bool {
    automatic_grab_ready_with_shield(status, true, enabled)
}
/// A fresh physical shield press counts before the native status catches up.
pub fn automatic_grab_ready_with_shield(
    status: i32,
    shielded: bool,
    mut enabled: impl FnMut(i32) -> bool,
) -> bool {
    shielded
        && ground_grab_state(status)
        && enabled(crate::fighters::native_states::transition_terms::CONT_CATCH)
}
/// Shield grabs may punish ordinary hittable opponents without enemy shield.
/// Downed/tripped bodies cannot be ordinary-grab targets; shield Up-B may hit
/// them instead. Current vulnerability/capture links and reach are checked too.
pub fn automatic_grab_target_status_with_shield(status: i32, shielded: bool) -> bool {
    shielded
        && automatic_shield_target_status(status)
        && !crate::fighters::native_states::ordinary_grab_immune(status)
}
/// Up-B may hit a vulnerable downed opponent that cannot be grabbed. Keep
/// captures, ledge visits and noncombat states outside the ordinary OOS policy.
pub fn automatic_shield_target_status(status: i32) -> bool {
    crate::policies::reaction_rules::automatic_target_available(status)
}

/// Keep guard for a direct OOS input, rather than requesting shield release and
/// the attack together. Movement/ordinary attacks keep the tape's neutral drop.
pub(crate) fn direct_shield_input(
    status: i32,
    mut out: ControllerOutput,
    right: [f32; 2],
) -> ControllerOutput {
    use crate::shared::native_input::*;
    if ground_grab_state(status) && out
        .stick
        .is_some_and(|stick| is_direct_shield_cancel(out.requested, stick, right))
    {
        out.requested |= MAPPER_ZR;
    }
    out
}

/// Controller inputs that can cancel shield without a shield-drop handoff.
pub(crate) fn is_direct_shield_cancel(buttons: u32, stick: [f32; 2], right: [f32; 2]) -> bool {
    use crate::shared::native_input::MAPPER_A;
    use crate::shared::native_input::MAPPER_B;
    use crate::shared::native_input::SEQUENCE_GRAB_BUTTONS;
    use crate::shared::native_input::SEQUENCE_JUMP_BUTTONS;
    buttons & SEQUENCE_GRAB_BUTTONS != 0 && stick[1] >= 0.
        || buttons & SEQUENCE_JUMP_BUTTONS != 0 && stick[1] >= 0.
        || buttons & MAPPER_A != 0 && stick[1] >= 0.95
        || buttons & MAPPER_B != 0 && stick[1] > 0.5
        || right[1] > 0.5
}

/// Runtime Smash data carried by `Target`.
#[derive(Clone, Copy)]
pub struct Target {
    /// battle-object ID.
    pub id: u32,
    /// world-space position.
    pub position: [f32; 2],
    /// world-space velocity.
    pub velocity: [f32; 2],
    /// grounded-state observation.
    pub grounded: bool,
    pub dangerous: bool,
    pub recovery: Option<f32>,
}
/// Runtime Smash data carried by `Context`.
#[derive(Clone, Copy)]
pub struct Context {
    pub object: u32,
    /// native fighter-kind ID.
    pub kind: i32,
    /// native fighter status.
    pub status: i32,
    /// native animation/motion ID.
    pub motion: u64,
    /// current native animation frame.
    pub frame: f32,
    /// native animation playback rate.
    pub rate: f32,
    pub stopped: bool,
    /// grounded-state observation.
    pub grounded: bool,
    /// world-space position.
    pub position: [f32; 2],
    /// left/right facing sign.
    pub facing: f32,
    pub shield_ready: bool,
    pub can_grab: bool,
    pub can_jump: bool,
    pub can_up_special: bool,
    pub threatened: bool,
}
/// Runtime Smash data carried by `OutOfShield`.
#[derive(Default)]
pub struct OutOfShield {
    object: Option<u32>,
    /// native fighter-kind ID.
    kind: Option<i32>,
    response: crate::policies::defense_response::Response,
    simple: simple::Grab,
    shield_up_b: simple::ShieldUpB,
    configured_response: bool,
    configured_backup: bool,
    configured_shielded: bool,
    configured_grab_wait: bool,
    configured_settling: bool,
    configured_contact: Option<Contact>,
    configured_clock: crate::shared::timing::NativeAttempt,
    guard_hold: crate::policies::autopilot_guard::GuardHold,
    guard_tail_armed: bool,
}

impl OutOfShield {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            object: None,
            kind: None,
            response: crate::policies::defense_response::Response::new(),
            simple: simple::Grab::new(),
            shield_up_b: simple::ShieldUpB::new(),
            configured_response: false,
            configured_backup: false,
            configured_shielded: false,
            configured_grab_wait: false,
            configured_settling: false,
            configured_contact: None,
            configured_clock: crate::shared::timing::NativeAttempt::new(),
            guard_hold: crate::policies::autopilot_guard::GuardHold::new(),
            guard_tail_armed: false,
        }
    }

    fn bind_actor(&mut self, c: Context) {
        if self.object != Some(c.object) || self.kind != Some(c.kind) {
            *self = Self::default();
            self.object = Some(c.object);
            self.kind = Some(c.kind);
        }
    }

    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.simple
            .target()
            .or(self.shield_up_b.target())
            .or(self.response.target())
    }
    /// Cancels the pending.
    pub fn cancel_pending(&mut self) {
        self.guard_tail_armed = false;
        self.response.cancel();
        self.configured_response = false;
        self.configured_backup = false;
        self.configured_shielded = false;
        self.configured_grab_wait = false;
        self.configured_settling = false;
        self.configured_contact = None;
        self.configured_clock = crate::shared::timing::NativeAttempt::new();
        self.guard_hold = crate::policies::autopilot_guard::GuardHold::new();
        self.simple.cancel();
        self.shield_up_b.cancel();
    }
    /// Ledge/manual takeover releases inputs immediately. Delivered R retains
    /// only its bounded receipt so a competing script cannot turn it into Up-B.
    pub fn suspend_automatic(&mut self) {
        self.guard_tail_armed = false;
        self.guard_hold = crate::policies::autopilot_guard::GuardHold::new();
        self.shield_up_b.cancel();
        self.response.suspend();
        if !self.simple.delivery_pending() {
            self.simple.cancel();
        }
        self.configured_response = self.response.grab_delivery_pending();
        self.configured_settling = self.simple.delivery_pending();
    }
    /// Acknowledge only an input packet actually passed to the native mapper.
    pub fn mapped_grab(&mut self, tick: i64, target: u32) {
        self.simple.mapped_grab(target);
        if self.configured_response {
            self.response.mapped_grab(tick, target);
        }
    }
    pub fn configured_committed(&self) -> bool {
        self.configured_response
    }
    /// Determines whether ground.
    pub fn needs_ground(&self) -> bool {
        self.configured_response && self.response.needs_ground()
    }
    pub fn attack_hold(&self) -> bool {
        self.response.attack_hold()
    }
    pub fn right_stick(&self) -> Option<[f32; 2]> {
        if self.configured_response {
            self.response.right_stick()
        } else if self.simple.active() || self.shield_up_b.active() {
            Some([0.; 2])
        } else {
            self.response.right_stick()
        }
    }
    pub fn walking(&self) -> bool {
        self.response.walking()
    }
    /// Samples the simple.
    pub fn sample_standing_grab(
        &mut self,
        allowed: bool,
        c: Context,
        context: crate::shared::observations::gameplay::GameplayContext,
        targets: [Option<crate::shared::observations::gameplay::ObservedOpponent>; 8],
        attacker: Option<crate::shared::observations::gameplay::Opponent>,
        range: f32,
    ) -> ControllerOutput {
        let startup = crate::fighters::fighter_data::ordinary_grab(c.kind, crate::fighters::native_states::CATCH)
            .map(|g| f32::from(g.first));
        self.sample_standing_grab_timed(allowed, c, context, targets, attacker, range, startup)
    }
    /// The live adapter supplies this fighter's resolved standing/shield startup.
    /// No new delay: this only rejects projected misses before pressing Grab.
    pub fn sample_standing_grab_timed(
        &mut self,
        allowed: bool,
        c: Context,
        context: crate::shared::observations::gameplay::GameplayContext,
        targets: [Option<crate::shared::observations::gameplay::ObservedOpponent>; 8],
        attacker: Option<crate::shared::observations::gameplay::Opponent>,
        range: f32,
        startup: Option<f32>,
    ) -> ControllerOutput {
        self.bind_actor(c);
        self.shield_up_b.cancel();
        self.simple.sample(
            allowed,
            c,
            context,
            targets,
            attacker,
            simple::Reach {
                range,
                height: 24.,
                startup,
                shielded: shielding(c.status),
            },
        )
    }
    /// Front vulnerable-target grab: direct neutral-axis R while shielding.
    pub fn sample_automatic(
        &mut self,
        allowed: bool,
        c: Context,
        context: crate::shared::observations::gameplay::GameplayContext,
        targets: [Option<crate::shared::observations::gameplay::ObservedOpponent>; 8],
        follow: Option<crate::shared::observations::gameplay::Opponent>,
        shielded: bool,
        close: f32,
        startup: Option<f32>,
    ) -> ControllerOutput {
        self.sample_automatic_configured(
            allowed,
            c,
            context,
            targets,
            follow,
            shielded,
            close,
            startup,
            crate::config::settings::AssistSettings {
                fighter_kind: c.kind,
                ..Default::default()
            },
            AutomaticConfig::default(),
        )
    }
    /// Neutral delivery waits reserve the controller just like active inputs.
    pub fn reserves_input(&self, output: ControllerOutput) -> bool {
        output.owned != 0 || self.grab_delivery_pending() || self.awaiting_up_b()
    }

    pub fn shield_up_b_pending(&self) -> bool {
        self.shield_up_b.active() || self.configured_response && self.response.automatic_up_b()
    }
    pub fn up_b_delivery_started(&self) -> bool {
        self.shield_up_b.receipt_pending()
            || self.configured_response && self.response.up_b_delivery_started()
    }
    pub fn up_b_receipt_pending(&self) -> bool {
        self.shield_up_b.receipt_pending()
            || self.configured_response && self.response.up_b_receipt_pending()
    }
    pub fn awaiting_up_b(&self) -> bool {
        self.shield_up_b.awaiting() || self.configured_response && self.response.awaiting_up_b()
    }
    pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
        if self.configured_response {
            self.response.attempted_up_special(tick, target);
        } else {
            self.shield_up_b.attempted(tick, target);
        }
    }
    pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
        if self.configured_response {
            self.response.mapped_up_special(tick, target);
        } else {
            self.shield_up_b.mapped(tick, target);
        }
    }
    pub fn grab_delivery_pending(&self) -> bool {
        self.simple.delivery_pending() || self.response.grab_delivery_pending()
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        self.shield_up_b.delivery_tick(tick);
        self.simple.delivery_tick(tick);
        self.response.delivery_tick(tick);
    }
    pub fn automatic_grab_pending(&self) -> bool {
        !self.configured_settling && (self.simple.active() && !self.configured_response
            || self.configured_response && !self.configured_backup
                && self.configured_grab_wait && !self.grab_delivery_pending())
    }

}

#[cfg(test)]
#[path = "../../../tests/unit/policy_out_of_shield.rs"]
mod tests;

impl Contact {
    pub(super) fn horizon(self) -> f32 {
        (self.setup + self.startup.unwrap_or(0.)).max(0.001)
    }

    pub(super) fn valid(self, c: Context, context: crate::shared::observations::gameplay::GameplayContext,
        enemy: Opponent, range: f32, height: f32, elapsed: f32, emitting: bool) -> bool {
        let Some([first, last]) = self.contact_times(context.input_delay, elapsed, emitting) else {
            return false;
        };
        if !can_be_vulnerable(enemy) || !automatic_shield_target_status(enemy.status)
            || self.grab && (!automatic_grab_target_status_with_shield(enemy.status, true)
                || !c.facing.is_finite() || c.facing.abs() < 0.5
                || (enemy.position[0] - c.position[0]) * c.facing <= 0.)
        {
            return false;
        }
        let reachable = |frames| {
            simple::response_timing(context, enemy, Some(frames))
                && simple::projected_offset(c, context, enemy, frames).is_some_and(|offset| {
                    target_within_range([0.; 2], offset, range, height)
                        && (!self.grab || offset[0] * c.facing > 0.)
                })
        };
        reachable(last) && (first == last || reachable(first))
    }
}
