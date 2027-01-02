//! Shield-contact and actionable guard-proximity responses. Controller inputs only.
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};
use crate::shared::observations::gameplay::ObservedOpponent as ObservedTarget;
mod automatic;
pub(super) use crate::assistance::opening::Contact;
mod simple;
pub use automatic::{AutomaticConfig, AutomaticLimits};

/// Keeps the out-of-shield policy and its current proposal under one lifecycle.
#[derive(Default)]
pub struct Runtime {
    policy: OutOfShield,
    actor: Option<(u32, i32)>,
    hit_pending: bool,
    admitted_hit: bool,
    in_damage: bool,
    recovery_wait: u8,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: OutOfShield::new(),
            actor: None,
            hit_pending: false,
            admitted_hit: false,
            in_damage: false,
            recovery_wait: 0,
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
    pub fn admit_hit(&mut self, allowed: bool, status: i32, shield: Context) -> bool {
        use crate::fighters::native_states::GUARD_DAMAGE;
        let actor = Some((shield.object, shield.kind));
        if self.actor != actor {
            *self = Self { actor, ..Self::new() };
        }
        let damage = status == GUARD_DAMAGE;
        if !shield.grounded || !shielding(status) {
            self.hit_pending = false;
        } else if damage && !self.in_damage {
            self.hit_pending = true;
        }
        self.in_damage = damage;
        self.admitted_hit = allowed && self.hit_pending;
        if self.hit_pending && shield.shield_ready && !shield.stopped && !shield.threatened {
            self.hit_pending = false;
        }
        self.admitted_hit || allowed && (self.policy.target().is_some() || self.policy.configured_committed())
    }

    /// A block or a ready guard permits an opening check. Neither waives
    /// the target's vulnerability, recovery deadline or contact test.
    pub fn admit_response(
        &mut self,
        allowed: bool,
        status: i32,
        shield: Context,
        gameplay: &mut GameplayContext,
    ) -> bool {
        // Preserve an existing shield even when a target scan is empty or
        // the first shield hit was already spent. Never initiate guard here.
        let unsafe_guard = shield.threatened || gameplay.shield_threat
            || shield.stopped || gameplay.stopped
            || gameplay.shield_stun_frames.is_some_and(|frames| frames > 0)
            || shield_action_status(status, gameplay.shield_stun_frames)
                == crate::fighters::native_states::GUARD_DAMAGE;
        let existing = self.admit_hit(allowed, status, Context { threatened: unsafe_guard, ..shield });
        gameplay.shield_hit = self.admitted_hit && !self.policy.configured_committed() && self.policy.target().is_none();
        // Guard can recover a little before CONT_CATCH or the backup
        // transition. Bridge at most two new observations, never mapper polls.
        // An empty scan reports ready and therefore releases immediately.
        let recovering = gameplay.shield_hit && !shield.shield_ready && !shield.threatened
            && !shield.stopped && !gameplay.stopped && !gameplay.shield_threat
            && ground_grab_state(shield_action_status(shield.status, gameplay.shield_stun_frames))
            && gameplay.shield_stun_frames.is_none_or(|stun| stun == 0);
        if recovering {
            self.recovery_wait = self.recovery_wait.saturating_add(1);
            if self.recovery_wait > 2 {
                self.hit_pending = false;
                gameplay.shield_hit = false;
                return false;
            }
        } else {
            self.recovery_wait = 0;
        }
        gameplay.shield_proximity = allowed
            && gameplay.gameplay
            && simple::shield_ready(shield, *gameplay)
            && shielding(status)
            && !shield.threatened
            && !gameplay.shield_threat
            && gameplay.situation == crate::fighters::native_states::situation::GROUND
            && gameplay.shield_stun_frames.is_none_or(|frames| frames == 0);
        existing || gameplay.shield_proximity || allowed && shield.grounded && shielding(status) && unsafe_guard
    }

    /// A release never spends the shield hit or the first frame of a recipe.
    /// Recheck all targets and transitions on the next observation.
    pub fn defer_initial_press(&mut self) -> bool {
        if self.policy.grab_delivery_pending() || self.policy.up_b_delivery_started()
            || self.policy.target().is_none() || self.actor.is_none()
        {
            return false;
        }
        // Only restore a real block. A proximity grab must qualify again
        // with standing startup after the release report.
        self.hit_pending |= self.admitted_hit;
        self.policy.cancel_pending();
        self.output = self.output.release_press();
        true
    }

    /// Passive protection must not lock out a dodge or a fresh counter.
    pub fn passive_guard(&self) -> bool {
        self.policy.guard_locked && !self.policy.configured_response
            && self.policy.target().is_none()
            && self.output.requested == crate::shared::native_input::MAPPER_ZR
    }

    pub fn evaluate(&mut self, sample: impl FnOnce(&mut OutOfShield) -> ControllerOutput) {
        self.output = sample(&mut self.policy);
        // A later swing can be identified during target validation. Preserve
        // post-block grab startup until the first actual opening.
        if self.admitted_hit && self.passive_guard() {
            self.hit_pending = true;
        }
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
        self.policy.acknowledge_up_special(tick, target, delivered);
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

fn copied_target(target: &ObservedTarget) -> Opponent {
    target.opponent(target.situation, None)
}

/// The locked target: live follow facts first, else the copied snapshot.
pub(super) fn locked_enemy(
    id: Option<u32>,
    follow: Option<Opponent>,
    targets: &[Option<ObservedTarget>; 8],
) -> Option<Opponent> {
    let id = id?;
    follow.filter(|e| e.id == id).or_else(|| {
        targets
            .iter()
            .flatten()
            .find(|t| t.id == id)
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
    ranked_enemy(None, targets, follow, |e| accept(e).then_some((e.position[0] - origin).abs()))
}

/// Score once per candidate. A fresh follow sample supersedes the roster snapshot.
fn ranked_enemy(
    locked: Option<u32>,
    targets: &[Option<ObservedTarget>; 8],
    follow: Option<Opponent>,
    mut score: impl FnMut(Opponent) -> Option<f32>,
) -> Option<Opponent> {
    if locked.is_some() {
        return locked_enemy(locked, follow, targets).filter(|enemy| score(*enemy).is_some());
    }
    targets.iter().flatten()
        .filter(|target| follow.is_none_or(|enemy| enemy.id != target.id))
        .map(copied_target)
        .chain(follow)
        .filter_map(|enemy| Some((score(enemy)?, enemy)))
        .min_by(|(a, left), (b, right)| a.total_cmp(b).then(left.id.cmp(&right.id)))
        .map(|(_, enemy)| enemy)
}

pub(super) fn target_within_range(origin: [f32; 2], target: [f32; 2], range: f32, height: f32) -> bool {
    range.is_finite()
        && range > 0.
        && height.is_finite()
        && height >= 0.
        && crate::assistance::move_input::finite_positions(origin, target)
        && (target[0] - origin[0]).abs() <= range
        && (target[1] - origin[1]).abs() <= height
}

/// Only shield states may start an automatic shield grab.
pub fn ground_grab_state(status: i32) -> bool {
    matches!(status, crate::fighters::native_states::GUARD_ON | crate::fighters::native_states::GUARD)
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
    pub can_up_smash: bool,
    pub can_up_special: bool,
}

impl ShieldReadiness {
    /// A shared native Up-B read may have been requested by a different event.
    /// Only a usable shield recipe can spend the block on that transition.
    pub fn for_recipes(mut self, grab_up_special: bool, backup_transition: Option<i32>) -> Self {
        use crate::fighters::native_states::transition_terms::CONT_SPECIAL_HI;
        if grab_up_special {
            self.can_grab &= self.can_up_special;
        }
        self.can_up_special &= backup_transition == Some(CONT_SPECIAL_HI)
            || grab_up_special && self.can_grab;
        self
    }

    /// Guard can return before any transition opens. Spend the hit once an
    /// action is legal, or discard it if the attacker has already left.
    pub fn ready(&self) -> bool {
        self.no_target || self.can_grab || self.can_jump || self.can_up_smash || self.can_up_special
    }
}

fn can_be_vulnerable(enemy: Opponent) -> bool {
    enemy.vulnerable || enemy.vulnerable_in.is_some_and(|frames| frames > 0.)
}

fn facing_grab_target(shield: Context, enemy: Opponent, shielded: bool) -> bool {
    automatic_grab_target_status_with_shield(enemy.status, shielded)
        && shield.facing.is_finite() && shield.facing.abs() >= 0.5
        && (enemy.position[0] - shield.position[0]) * shield.facing > 0.
}

/// CONT_CATCH may be enabled while the native grab cooldown is still active.
/// Read the cooldown only for a legal standing catch. Unknown values fail closed.
pub fn standing_catch_ready(
    stopped: bool,
    capture_link: bool,
    enabled: impl FnOnce(i32) -> bool,
    work_int: impl FnOnce(i32) -> i32,
) -> bool {
    use crate::fighters::native_states::{transition_terms, work_ids};
    !stopped && !capture_link
        && enabled(transition_terms::CONT_CATCH)
        && work_int(work_ids::FIGHTER_INSTANCE_WORK_ID_INT_INVALID_CATCH_FRAME) == 0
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
    crate::assistance::reaction_rules::automatic_target_available(status)
}

/// Keep guard for a direct OOS input, rather than requesting shield release and
/// the attack together. Movement/ordinary attacks keep the tape's neutral drop.
pub(crate) fn direct_shield_input(
    status: i32,
    mut out: ControllerOutput,
    right: [f32; 2],
) -> ControllerOutput {
    use crate::shared::native_input::*;
    if ground_grab_state(status)
        && out.stick.is_some_and(|stick| is_direct_shield_cancel(out.requested, stick, right))
    {
        out.requested |= MAPPER_ZR;
    }
    out
}

/// Controller inputs that can cancel shield without a shield-drop handoff.
pub(crate) fn is_direct_shield_cancel(buttons: u32, stick: [f32; 2], right: [f32; 2]) -> bool {
    use crate::shared::native_input::{MAPPER_A, MAPPER_B, SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS};
    buttons & SEQUENCE_GRAB_BUTTONS != 0 && stick[1] >= 0.
        || buttons & SEQUENCE_JUMP_BUTTONS != 0 && stick[1] >= 0.
        || buttons & MAPPER_A != 0 && stick[1] >= 0.95
        || buttons & MAPPER_B != 0 && stick[1] > 0.5
        || right[1] > 0.5
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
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
    #[serde(default)]
    pub can_up_smash: bool,
    pub can_up_special: bool,
    pub threatened: bool,
}
#[derive(Default)]
pub struct OutOfShield {
    actor: Option<(u32, i32)>,
    response: crate::assistance::defense_response::Response,
    simple: simple::Grab,
    shield_up_b: simple::ShieldUpB,
    configured_response: bool,
    configured_backup: bool,
    configured_shielded: bool,
    configured_grab_wait: bool,
    configured_settling: bool,
    configured_contact: Option<Contact>,
    guard_locked: bool,
}

impl OutOfShield {
    pub const fn new() -> Self {
        Self {
            actor: None,
            response: crate::assistance::defense_response::Response::new(),
            simple: simple::Grab::new(),
            shield_up_b: simple::ShieldUpB::new(),
            configured_response: false,
            configured_backup: false,
            configured_shielded: false,
            configured_grab_wait: false,
            configured_settling: false,
            configured_contact: None,
            guard_locked: false,
        }
    }

    fn bind_actor(&mut self, shield: Context) {
        let actor = Some((shield.object, shield.kind));
        if self.actor != actor {
            *self = Self { actor, ..Self::new() };
        }
    }

    pub fn target(&self) -> Option<u32> {
        self.simple.target.or(self.shield_up_b.target).or(self.response.target())
    }
    /// Drop all responses and receipts while keeping this fighter bound.
    pub fn cancel_pending(&mut self) {
        *self = Self { actor: self.actor, ..Self::new() };
    }

    /// Ledge/manual takeover releases inputs immediately. Delivered R retains
    /// only its bounded receipt so a competing script cannot turn it into Up-B.
    pub fn suspend_automatic(&mut self) {
        self.guard_locked = false;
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
    pub fn needs_ground(&self) -> bool {
        self.configured_response && self.response.needs_ground()
    }
    pub fn right_stick(&self) -> Option<[f32; 2]> {
        if !self.configured_response && (self.simple.target.is_some() || self.shield_up_b.target.is_some()) {
            Some([0.; 2])
        } else {
            self.response.right_stick()
        }
    }
    pub fn walking(&self) -> bool {
        self.response.walking()
    }
    /// Sample a standing grab using the fighter's catalog startup.
    pub fn sample_standing_grab(
        &mut self,
        allowed: bool,
        shield: Context,
        context: GameplayContext,
        targets: [Option<ObservedTarget>; 8],
        attacker: Option<Opponent>,
        range: f32,
    ) -> ControllerOutput {
        let startup = crate::fighters::fighter_data::standing_grab_startup(shield.kind);
        self.sample_standing_grab_timed(allowed, shield, context, targets, attacker, range, startup)
    }
    /// The live adapter supplies this fighter's resolved standing/shield startup.
    /// No new delay: this only rejects projected misses before pressing Grab.
    #[expect(clippy::too_many_arguments, reason = "preserve the public out of shield API used by host tests and adapters")]
    pub fn sample_standing_grab_timed(
        &mut self,
        allowed: bool,
        shield: Context,
        context: GameplayContext,
        targets: [Option<ObservedTarget>; 8],
        attacker: Option<Opponent>,
        range: f32,
        startup: Option<f32>,
    ) -> ControllerOutput {
        self.bind_actor(shield);
        self.shield_up_b.cancel();
        self.simple.sample(
            allowed,
            shield,
            context,
            targets,
            attacker,
            simple::Reach { range, height: 0., startup, shielded: shielding(shield.status) },
        )
    }
    /// Front vulnerable-target grab: direct neutral-axis R while shielding.
    #[expect(clippy::too_many_arguments, reason = "preserve the public out of shield API used by host tests and adapters")]
    pub fn sample_automatic(
        &mut self,
        allowed: bool,
        shield: Context,
        context: GameplayContext,
        targets: [Option<ObservedTarget>; 8],
        follow: Option<Opponent>,
        shielded: bool,
        close: f32,
        startup: Option<f32>,
    ) -> ControllerOutput {
        self.sample_automatic_configured(
            allowed,
            shield,
            context,
            targets,
            follow,
            shielded,
            close,
            startup,
            crate::config::settings::AssistSettings { fighter_kind: shield.kind, ..Default::default() },
            AutomaticConfig::default(),
        )
    }
    /// Neutral delivery waits reserve the controller just like active inputs.
    pub fn reserves_input(&self, output: ControllerOutput) -> bool {
        output.owned != 0 || self.grab_delivery_pending() || self.awaiting_up_b()
    }

    pub fn shield_up_b_pending(&self) -> bool {
        self.shield_up_b.target.is_some() || self.configured_response && self.response.automatic_up_b()
    }
    pub fn up_b_delivery_started(&self) -> bool {
        self.shield_up_b.receipt_pending()
            || self.configured_response && self.response.up_b_delivery_started()
    }
    pub fn up_b_receipt_pending(&self) -> bool {
        self.shield_up_b.receipt_pending() || self.configured_response && self.response.up_b_receipt_pending()
    }
    pub fn awaiting_up_b(&self) -> bool {
        self.shield_up_b.awaiting() || self.configured_response && self.response.awaiting_up_b()
    }
    pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
        self.acknowledge_up_special(tick, target, false);
    }
    pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
        self.acknowledge_up_special(tick, target, true);
    }
    fn acknowledge_up_special(&mut self, tick: i64, target: u32, delivered: bool) {
        if self.configured_response {
            self.response.acknowledge_up_special(tick, target, delivered);
        } else {
            self.shield_up_b.acknowledge(tick, target, delivered);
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
    fn waiting_for_configured_grab(&self) -> bool {
        self.configured_response
            && !self.configured_backup
            && self.configured_grab_wait
            && !self.grab_delivery_pending()
    }

    pub fn automatic_grab_pending(&self) -> bool {
        !self.configured_settling
            && ((self.simple.target.is_some() && !self.configured_response) || self.waiting_for_configured_grab())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/policy_out_of_shield.rs"]
mod tests;

impl Contact {
    pub(super) fn horizon(self) -> f32 {
        (self.setup + self.startup.unwrap_or(0.)).max(0.001)
    }

    #[expect(clippy::too_many_arguments, reason = "preserve the shield policy signature used by host fixtures")]
    pub(super) fn valid(self, shield: Context, context: GameplayContext,
        enemy: Opponent, range: f32, height: f32, elapsed: f32, emitting: bool) -> bool {
        self.at_contacts(context.input_delay, elapsed, emitting, |frames| {
            simple::response_distance(shield, context, enemy, range, height, frames, self.grab).is_some()
        })
    }
}
