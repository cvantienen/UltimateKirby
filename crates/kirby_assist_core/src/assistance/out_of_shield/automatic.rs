//! File configuration over the existing grab/backup admission and delivery paths.
use super::*;
use crate::assistance::reaction_rules::{first_ground_transition, immediate_up_b, starts_direct_up_b};
use crate::config::settings::AssistSettings;
use crate::sequence_config::Sequence;
use crate::shared::native_input::{MAPPER_B, MAPPER_ZR, SEQUENCE_GRAB_BUTTONS};
use crate::shared::observations::gameplay::{GameplayContext, Opponent};

/// Optional file-authored shield-grab and backup responses for one fighter.
///
/// `Option<&Sequence>` borrows a sequence without copying its action list;
/// `None` means that configured response is absent. A missing backup never
/// borrows another fighter's attack. The live automatic path is shield-only.
#[derive(Clone, Copy, Default)]
pub struct AutomaticConfig<'a> {
    pub shield_grab: Option<&'a Sequence>,
    pub backup: Option<&'a Sequence>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomaticLimits {
    pub close: f32,
    pub shield_height: f32,
    pub backup: f32,
    pub backup_height: f32,
}
impl AutomaticLimits {
    fn response(self, backup: bool) -> (f32, f32) {
        if backup {
            (self.backup, self.backup_height)
        } else {
            (self.close, self.shield_height)
        }
    }

    pub(super) fn reach(self, shielded: bool, startup: Option<f32>) -> simple::Reach {
        simple::Reach { range: self.close, height: self.shield_height, startup, shielded }
    }
}
impl AutomaticConfig<'_> {
    pub fn limits(self, close: f32) -> AutomaticLimits {
        let close = self.shield_grab.map_or(close, |sequence| {
            let configured = sequence.reaction.max;
            if close.is_finite() && close > 0. { configured.min(close) } else { configured }
        });
        AutomaticLimits {
            close,
            shield_height: self.shield_grab.map_or(0., |sequence| sequence.reaction.height),
            backup: self.backup.map_or(close, |sequence| sequence.reaction.max),
            backup_height: self.backup.map_or(0., |sequence| sequence.reaction.height),
        }
    }
}
/// Only an immediate, single Up-B press uses the bounded delivery fast path.
fn direct_up_b_timing(sequence: &Sequence, kind: i32) -> Option<simple::Timing> {
    if sequence.len != 1
        || !starts_direct_up_b(sequence)
        || f32::from(sequence.timeout) < crate::assistance::move_input::ACCEPTANCE_TIMEOUT
    {
        return None;
    }
    let (.., delivery) = sequence.actions()[0].held_input()?;
    Some(simple::Timing {
        delivery,
        timeout: sequence.timeout,
        startup: crate::assistance::opening::up_b_startup(kind),
    })
}

/// One automatic sample's facts, shared by the steps below.
#[derive(Clone, Copy)]
struct ShieldSample<'a> {
    allowed: bool,
    shield: Context,
    context: GameplayContext,
    targets: [Option<ObservedTarget>; 8],
    follow: Option<Opponent>,
    shielded: bool,
    limits: AutomaticLimits,
    startup: Option<f32>,
    settings: AssistSettings,
    config: AutomaticConfig<'a>,
}
impl ShieldSample<'_> {
    // No verified end of the final swing yet. A gap between hits does not
    // make a nearby opponent safe to grab, even when another target is ready.
    fn unresolved_attack(&self) -> bool {
        use crate::fighters::native_states::status;
        let limits = self.limits;
        let nearby = |enemy: Opponent| {
            (enemy.attack_active == Some(true) || enemy.actionable_in.is_none()
                && matches!(enemy.status, status::ATTACK..=status::ATTACK_AIR
                    | status::SPECIAL_N | status::SPECIAL_S | status::SPECIAL_HI | status::SPECIAL_LW))
                && target_within_range(self.shield.position, enemy.position,
                    limits.close.max(limits.backup), limits.shield_height.max(limits.backup_height))
        };
        self.follow.is_some_and(nearby) || self.targets.iter().flatten()
            .filter(|t| self.follow.is_none_or(|live| live.id != t.id))
            .any(|t| nearby(copied_target(t)))
    }

    fn grab_reach(&self) -> simple::Reach {
        let Some(sequence) = self.config.shield_grab else {
            return self.limits.reach(self.shielded, self.startup);
        };
        let contact = match nearest_enemy(self.shield.position[0], &self.targets, self.follow, |_| true) {
            Some(enemy) => self.contact(sequence, enemy),
            None => {
                Contact::recipe(sequence, self.shield.kind, self.startup, self.context.sequence_input_delay)
            }
        };
        // The grab projection adds input delay after validating startup.
        let budget = (120. - self.context.input_delay).max(0.001);
        self.limits.reach(self.shielded, Some(contact.horizon().min(budget)))
    }

    fn locked(&self, id: Option<u32>) -> Option<Opponent> {
        locked_enemy(id, self.follow, &self.targets)
    }

    fn contact(&self, sequence: &Sequence, enemy: Opponent) -> Contact {
        Contact::reaction_recipe(sequence, self.shield.kind, self.startup, self.context, enemy)
    }

    fn reachable(&self, contact: Contact, enemy: Opponent, backup: bool, elapsed: f32, emitting: bool) -> bool {
        let (range, height) = self.limits.response(backup);
        contact.valid(self.shield, self.context, enemy, range, height, elapsed, emitting)
    }

    /// Filter fresh admissions only. Delivery receipts retain their locked target.
    fn admitted(&self, pending: bool, backup: bool) -> Self {
        if pending {
            return *self;
        }
        let Some(sequence) = (if backup { self.config.backup } else { self.config.shield_grab }) else {
            return *self;
        };
        let valid = |enemy| self.reachable(self.contact(sequence, enemy), enemy, backup, 0., false);
        let follow = self.follow.filter(|opponent| valid(*opponent));
        let targets = self.targets.map(|target| {
            target.filter(|opponent| {
                // A rejected live observation must also exclude its older snapshot.
                if self.follow.is_some_and(|live| live.id == opponent.id) {
                    follow.is_some()
                } else {
                    valid(super::copied_target(opponent))
                }
            })
        });
        Self { targets, follow, ..*self }
    }
}

impl OutOfShield {
    /// Samples configured shield grabs and backup responses in that order.
    #[expect(clippy::too_many_arguments, reason = "preserve the public automatic API used by host tests and adapters")]
    pub fn sample_automatic_configured(
        &mut self,
        allowed: bool,
        shield: Context,
        context: GameplayContext,
        targets: [Option<ObservedTarget>; 8],
        follow: Option<Opponent>,
        shielded: bool,
        close: f32,
        startup: Option<f32>,
        settings: AssistSettings,
        config: AutomaticConfig<'_>,
    ) -> ControllerOutput {
        self.bind_actor(shield);
        let context = GameplayContext { can_jump: shield.can_jump, ..context };
        if config.backup.is_none()
            && (self.shield_up_b.target.is_some() || self.configured_response && self.configured_backup)
        {
            self.shield_up_b.cancel();
            self.response.suspend();
            self.configured_response = self.response.grab_delivery_pending();
            self.configured_backup = false;
            return ControllerOutput::NONE;
        }
        let facts = ShieldSample {
            allowed,
            shield,
            context,
            targets,
            follow,
            shielded: shielded || super::shielding(shield.status),
            limits: config.limits(close),
            startup,
            settings,
            config,
        };
        self.revalidate_grab_wait(&facts);
        // A proposal is not delivery. A fresh swing can interrupt a grab or
        // Up-B until it maps. Keep existing receipts and confirmed follow-ups.
        if self.configured_response && (self.configured_contact.is_none() || self.response.up_b_delivery_started()) {
            if self.waiting_for_configured_grab()
                || self.response.automatic_up_b() && !self.response.up_b_delivery_started()
            {
                if let Some(output) = self.sample_guard_lock(&facts) {
                    return output;
                }
            }
            return self.continue_response(&facts);
        }
        if self.shield_up_b.receipt_pending() {
            return self.sample_backup(&facts);
        }
        if let Some(output) = self.sample_guard_lock(&facts) {
            return output;
        }
        self.sample_response_or_grab(&facts)
    }

    fn sample_guard_lock(&mut self, facts: &ShieldSample) -> Option<ControllerOutput> {
        let guard_status = super::shield_action_status(facts.shield.status, facts.context.shield_stun_frames);
        let threatened = facts.shield.threatened || facts.context.shield_threat
            || facts.shield.stopped || facts.context.stopped
            || facts.context.shield_stun_frames.is_some_and(|frames| frames > 0)
            || guard_status == crate::fighters::native_states::GUARD_DAMAGE
            || facts.shielded && (facts.config.shield_grab.is_some() || facts.config.backup.is_some())
                && facts.unresolved_attack();
        let eligible = facts.allowed
            && facts.shielded
            && facts.context.gameplay
            && facts.shield.grounded
            && facts.context.situation == crate::fighters::native_states::situation::GROUND
            && super::shielding(facts.shield.status);
        if eligible && threatened && self.configured_response && !self.simple.delivery_pending() {
            self.cancel_pending();
        }
        // Shieldstun and hitstop can begin before the first observed hit.
        let waiting = facts.context.shield_hit && !facts.shield.shield_ready;
        self.guard_locked = eligible && (threatened || waiting);
        if self.guard_locked && !self.simple.delivery_pending() && !self.configured_response {
            self.simple.cancel();
            self.shield_up_b.cancel();
            return Some(simple::shield_output(MAPPER_ZR, [0.; 2]));
        }
        None
    }

    fn sample_response_or_grab(&mut self, facts: &ShieldSample) -> ControllerOutput {
        if self.configured_settling {
            return self.settle_grab(facts);
        }
        if self.configured_response {
            // A queued setup or undelivered Up-B can yield to a grab. Sent
            // specials already took the receipt path before guard evaluation.
            if self.configured_backup
                && facts.shielded
                && !self.grab_delivery_pending()
                && (self.configured_contact.is_some() || self.response.automatic_up_b())
            {
                if let Some(output) = self.sample_grab(facts) {
                    if self.configured_backup {
                        self.response.cancel();
                        self.end_response();
                    }
                    return output;
                }
            }
            return self.continue_response(facts);
        }
        if !facts.shielded {
            self.simple.cancel();
            return ControllerOutput::NONE;
        }
        // Sent specials were handled above as receipts. Until delivery a
        // newly reachable front target wins over an earlier backup proposal.
        if let Some(output) = self.sample_grab(facts) {
            self.shield_up_b.cancel();
            return output;
        }
        self.sample_backup(facts)
    }

    /// A configured response waiting for its Grab to be mapped must still match
    /// the current shield/target; otherwise no R was delivered and the stale
    /// response yields to a fresh evaluation.
    fn revalidate_grab_wait(&mut self, facts: &ShieldSample) {
        if !self.waiting_for_configured_grab() {
            return;
        }
        let valid = facts.allowed
            && self.configured_shielded == facts.shielded
            && facts.shield.shield_ready
            && facts.shield.can_grab
            && facts.shield.grounded
            && facts.context.situation == crate::fighters::native_states::situation::GROUND
            && super::ground_grab_state(facts.shield.status)
            && facts.locked(self.response.target()).is_some_and(
                |opponent| {
                    if self.configured_contact.is_some() {
                        super::facing_grab_target(facts.shield, opponent, facts.shielded)
                    } else {
                        simple::target_valid(
                            facts.shield,
                            facts.context,
                            opponent,
                            facts.limits.reach(facts.shielded, facts.startup),
                        )
                    }
                },
            );
        if !valid {
            self.cancel_pending();
        }
    }

    /// The configured tape is over; a Grab already delivered keeps settling.
    fn end_response(&mut self) {
        self.configured_contact = None;
        self.configured_response = false;
        self.configured_settling = self.simple.delivery_pending();
    }

    fn settle_grab(&mut self, facts: &ShieldSample) -> ControllerOutput {
        self.response.sample(false, facts.settings, facts.context, facts.follow);
        self.configured_response = self.response.grab_delivery_pending();
        self.simple.settle_delivered(facts.shield, facts.context, facts.follow);
        if !self.simple.delivery_pending() {
            self.configured_settling = false;
            self.simple.cancel();
        }
        ControllerOutput::NONE
    }

    fn continue_response(&mut self, facts: &ShieldSample) -> ControllerOutput {
        let enemy = facts.locked(self.response.target());
        if let Some(contact) = self.configured_contact {
            if !facts.allowed || facts.shield.threatened {
                return self.cancel_output();
            }
            let Some(elapsed) = self.response.projected_elapsed(facts.context, enemy) else {
                return self.cancel_output();
            };
            if !enemy.is_some_and(|enemy| facts.reachable(contact, enemy, self.configured_backup, elapsed, false)) {
                let replace_grab = self.waiting_for_configured_grab();
                self.cancel_pending();
                if replace_grab {
                    return self.sample_grab(facts).unwrap_or_else(|| self.sample_backup(facts));
                }
                return ControllerOutput::NONE;
            }
        }
        // A mapped grab only advances the receipt clock. It cannot emit another input.
        if self.simple.delivery_pending() {
            self.simple.settle_delivered(facts.shield, facts.context, facts.follow);
            self.response.cancel();
            self.end_response();
            return ControllerOutput::NONE;
        }
        let output = self.sample_response(facts, facts.context, enemy);
        if self.response.target().is_none() {
            self.end_response();
            self.simple.cancel();
        }
        output
    }

    /// The shielded ordinary Grab path. `None` when it neither owns inputs nor
    /// awaits a delivered request, so the backup may be considered.
    fn sample_grab(&mut self, facts: &ShieldSample) -> Option<ControllerOutput> {
        let delivered = self.simple.delivery_pending();
        let admitted = facts.admitted(delivered, false);
        let grab = self.simple.sample(
            facts.allowed, facts.shield, facts.context, admitted.targets, admitted.follow, admitted.grab_reach(),
        );
        if grab.owned == 0 && !delivered {
            return None;
        }
        if grab.requested & SEQUENCE_GRAB_BUTTONS != 0 {
            if let Some(sequence) = facts.config.shield_grab {
                return Some(self.commit_configured(*sequence, facts, false, facts.locked(self.simple.target)));
            }
        }
        Some(grab)
    }

    fn sample_backup(&mut self, facts: &ShieldSample) -> ControllerOutput {
        let Some(sequence) = facts.config.backup else { return ControllerOutput::NONE };
        if let Some(timing) = direct_up_b_timing(sequence, facts.shield.kind) {
            let pending = self.shield_up_b.receipt_pending();
            let admitted = facts.admitted(pending, true);
            return self.shield_up_b.sample(
                facts.allowed && (pending || facts.shielded),
                facts.shield,
                facts.context,
                admitted.targets,
                admitted.follow,
                facts.limits.backup,
                facts.limits.backup_height,
                timing,
            );
        }

        // A changed recipe cannot inherit an in-flight special or its locked target.
        if self.shield_up_b.target.is_some() {
            let sent = self.shield_up_b.receipt_pending();
            self.shield_up_b.cancel();
            if sent {
                return ControllerOutput::NONE;
            }
        }
        let shield = facts.shield;
        use crate::fighters::native_states::transition_terms::*;
        let start = crate::shared::timing::scheduled_start(sequence.start_delay, facts.context.sequence_input_delay);
        let transition = start.filter(|&wait| wait == 0).and_then(|_| first_ground_transition(sequence));
        let ready = match transition {
            Some(CONT_SPECIAL_HI) => shield.can_up_special,
            Some(CONT_ATTACK_HI4_START) => shield.can_up_smash,
            Some(CONT_JUMP_SQUAT_BUTTON) => shield.can_jump,
            Some(CONT_CATCH) => shield.can_grab,
            // Other recipes start by dropping shield or performing setup.
            _ => shield.can_grab || shield.can_jump,
        };
        if !facts.allowed || !facts.shielded || !facts.context.gameplay
            || !simple::shield_ready(shield, facts.context) || !ready
        {
            return ControllerOutput::NONE;
        }
        // Resolve setup and contact against each live opponent. A conditional
        // action can already be satisfied for one target and still block another.
        let enemy = nearest_enemy(shield.position[0], &facts.targets, facts.follow, |enemy| {
            facts.reachable(facts.contact(sequence, enemy), enemy, true, 0., false)
        });
        self.commit_configured(*sequence, facts, true, enemy)
    }

    fn cancel_output(&mut self) -> ControllerOutput {
        self.cancel_pending();
        ControllerOutput::NONE
    }

    fn commit_configured(
        &mut self,
        sequence: Sequence,
        facts: &ShieldSample,
        backup: bool,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        let Some(enemy) = enemy else {
            return self.cancel_output();
        };
        let contact = facts.contact(&sequence, enemy);
        if !facts.reachable(contact, enemy, backup, 0., false) {
            return self.cancel_output();
        }
        // Backup admission checked its own transition. A custom grab override
        // that starts with Up-B also needs native special permission.
        let mut context = facts.context;
        context.can_act = backup || !immediate_up_b(&sequence, context.sequence_input_delay) || facts.shield.can_up_special;
        if !self.response.start_sequence(sequence, context, enemy) {
            return self.cancel_output();
        }
        self.configured_contact = Some(contact);
        self.configured_response = true;
        self.configured_backup = backup;
        self.configured_shielded = facts.shielded;
        self.configured_grab_wait = sequence.actions().iter().any(|a| a.requests_grab());
        self.sample_response(facts, context, Some(enemy))
    }

    /// Both the first press and subsequent tape steps must still reach the locked target.
    fn sample_response(
        &mut self,
        facts: &ShieldSample,
        context: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        let output = self.response.sample(facts.allowed, facts.settings, context, enemy);
        if !self.validate_attack_output(facts, enemy, output) {
            return self.cancel_output();
        }
        if output.requested & SEQUENCE_GRAB_BUTTONS != 0 {
            self.simple.rebase_custom_delivery();
        }
        output
    }

    fn validate_attack_output(
        &mut self,
        facts: &ShieldSample,
        enemy: Option<Opponent>,
        output: ControllerOutput,
    ) -> bool {
        if output.requested & (crate::shared::native_input::MAPPER_A | MAPPER_B | SEQUENCE_GRAB_BUTTONS) == 0
            && self.response.right_stick().is_none_or(|stick| stick == [0.; 2])
        {
            return true;
        }
        let Some(contact) = self.configured_contact else {
            return true;
        };
        if !enemy.is_some_and(|enemy| facts.reachable(contact, enemy, self.configured_backup, 0., true)) {
            return false;
        }
        // Input emission is not native confirmation. Subsequent delivery and
        // receipt handling remain with their existing bounded owners.
        self.configured_contact = None;
        true
    }
}
