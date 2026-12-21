//! File configuration over the existing grab/backup admission and delivery paths.
use super::*;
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
        let close = self.shield_grab.map_or(close, |s| s.reaction.max);
        AutomaticLimits {
            close,
            shield_height: self.shield_grab.map_or(24., |s| s.reaction.height),
            backup: self.backup.map_or(close, |s| s.reaction.max),
            backup_height: self.backup.map_or(24., |s| s.reaction.height),
        }
    }
}
fn backup_timing(s: &Sequence) -> Option<simple::Timing> {
    let [action] = s.actions() else { return None };
    let (buttons, stick, right, frames) = action.held_input()?;
    if s.start_delay != 0
        || s.timeout < 24
        || frames == 0
        || buttons != MAPPER_B
        || stick != [0., 1.]
        || right != [0.; 2]
    {
        return None;
    }
    Some(simple::Timing { delivery: frames, timeout: s.timeout, startup: None })
}

/// One automatic sample's facts, shared by the steps below.
#[derive(Clone, Copy)]
struct Sample<'a> {
    allowed: bool,
    shield: Context,
    context: GameplayContext,
    targets: [Option<crate::shared::observations::gameplay::ObservedOpponent>; 8],
    follow: Option<Opponent>,
    shielded: bool,
    limits: AutomaticLimits,
    startup: Option<f32>,
    settings: AssistSettings,
    config: AutomaticConfig<'a>,
}
impl Sample<'_> {
    fn grab_reach(&self) -> simple::Reach {
        let Some(sequence) = self.config.shield_grab else {
            return self.limits.reach(self.shielded, self.startup);
        };
        let contact = match nearest_enemy(self.shield.position[0], &self.targets, self.follow, |_| true) {
            Some(enemy) => {
                Contact::reaction_recipe(sequence, self.shield.kind, self.startup, self.context, enemy)
            }
            None => {
                Contact::recipe(sequence, self.shield.kind, self.startup, self.context.sequence_input_delay)
            }
        };
        // The grab projection adds input delay after validating startup.
        let budget = (120. - self.context.input_delay).max(0.001);
        self.limits.reach(self.shielded, Some(contact.horizon().min(budget)))
    }

    fn backup_timing(&self) -> Option<simple::Timing> {
        self.config.backup.and_then(backup_timing)
    }
}

impl OutOfShield {
    /// Samples configured shield grabs and backup responses in that order.
    pub fn sample_automatic_configured(
        &mut self,
        allowed: bool,
        shield: Context,
        context: GameplayContext,
        targets: [Option<crate::shared::observations::gameplay::ObservedOpponent>; 8],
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
            && (self.shield_up_b.active() || self.configured_response && self.configured_backup)
        {
            self.shield_up_b.cancel();
            self.response.suspend();
            self.configured_response = self.response.grab_delivery_pending();
            self.configured_backup = false;
            return ControllerOutput::NONE;
        }
        let facts = Sample {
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
        // Delivered Up-B owns an input-free receipt, not a new shield tail.
        // Process native confirmation or cancellation even after shield ends.
        if self.configured_response && self.response.up_b_delivery_started() {
            return self.continue_response(&facts);
        }
        if self.shield_up_b.receipt_pending() {
            return self.run_backup(&facts, facts.allowed, facts.shield);
        }
        if let Some(output) = self.sample_guard_tail(&facts) {
            return output;
        }
        self.sample_response_or_grab(&facts)
    }

    fn simple_receipt_pending(&self) -> bool {
        self.simple.delivery_pending() || self.shield_up_b.receipt_pending()
    }

    fn sample_guard_tail(&mut self, facts: &Sample) -> Option<ControllerOutput> {
        use crate::policies::autopilot_guard::GuardClock;
        let guard_status = super::shield_action_status(facts.shield.status, facts.context.shield_stun_frames);
        let threatened =
            facts.shield.threatened || guard_status == crate::fighters::native_states::GUARD_DAMAGE;
        let eligible = facts.allowed
            && facts.shielded
            && facts.context.gameplay
            && facts.shield.grounded
            && facts.context.situation == crate::fighters::native_states::situation::GROUND
            && super::shielding(facts.shield.status);
        if eligible && threatened {
            if self.configured_response && !self.simple_receipt_pending() {
                self.cancel_pending();
            }
            self.guard_tail_armed = true;
        }
        let enemy = facts
            .follow
            .or_else(|| nearest_enemy(facts.shield.position[0], &facts.targets, None, |_| true))
            .and_then(|opponent| {
                let motion = opponent.motion?;
                Some((
                    opponent.id,
                    GuardClock {
                        status: opponent.status,
                        motion: motion.kind,
                        frame: motion.frame,
                        rate: motion.rate,
                        stopped: false,
                    },
                ))
            });
        let native_locked = facts.shield.stopped
            || facts.context.stopped
            || facts.context.shield_stun_frames.is_some_and(|frames| frames > 0);
        let holding = self.guard_hold.sample_with_progress(
            eligible,
            facts.shield.threatened,
            GuardClock {
                status: guard_status,
                motion: facts.shield.motion,
                frame: facts.shield.frame,
                rate: facts.shield.rate,
                stopped: facts.shield.stopped || facts.context.stopped,
            },
            6.,
            enemy,
        );
        let holding = holding || eligible && self.guard_tail_armed && native_locked;
        if !eligible || !holding {
            self.guard_tail_armed = false;
        }
        if holding && !native_locked && !threatened && facts.shield.shield_ready {
            // The tail is a safety fallback once the incoming attack is clear.
            // Run the normal timing/range checks for every configured option.
            let output = self.sample_response_or_grab(facts);
            if output.owned != 0 || self.configured_response || self.simple_receipt_pending() {
                return Some(output);
            }
        }
        if holding && !self.simple_receipt_pending() && !self.configured_response {
            self.simple.cancel();
            self.shield_up_b.cancel();
            return Some(simple::shield_output(MAPPER_ZR, [0.; 2]));
        }
        None
    }

    pub(crate) fn up_b_startup(kind: i32) -> Option<f32> {
        crate::policies::opening::up_b_startup(kind)
    }

    fn sample_response_or_grab(&mut self, facts: &Sample) -> ControllerOutput {
        if self.configured_settling {
            return self.settle_grab(facts);
        }
        if self.configured_response {
            // A queued setup or undelivered Up-B can yield to a grab. Sent
            // specials already took the receipt path before guard evaluation.
            if self.configured_backup
                && facts.shielded
                && !self.grab_delivery_pending()
                && !self.response.up_b_delivery_started()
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

    /// Filter fresh admissions only. Delivery receipts retain their locked target.
    fn recipe_admission<'a>(facts: &Sample<'a>, pending: bool, backup: bool) -> Option<Sample<'a>> {
        if pending {
            return None;
        }
        let sequence = (if backup { facts.config.backup } else { facts.config.shield_grab })?;
        let (range, height) = facts.limits.response(backup);
        let valid = |opponent| {
            Contact::reaction_recipe(sequence, facts.shield.kind, facts.startup, facts.context, opponent)
                .valid(facts.shield, facts.context, opponent, range, height, 0., false)
        };
        let follow = facts.follow.filter(|opponent| valid(*opponent));
        let targets = facts.targets.map(|target| {
            target.filter(|opponent| {
                // A rejected live observation must also exclude its older snapshot.
                if facts.follow.is_some_and(|live| live.id == opponent.id) {
                    follow.is_some()
                } else {
                    valid(super::copied_target(opponent))
                }
            })
        });
        Some(Sample { targets, follow, ..*facts })
    }

    /// Samples the configured grab.
    fn sample_configured_grab(&mut self, facts: &Sample) -> ControllerOutput {
        let filtered = Self::recipe_admission(facts, self.simple.delivery_pending(), false);
        let facts = filtered.as_ref().unwrap_or(facts);
        self.simple.sample(
            facts.allowed,
            facts.shield,
            facts.context,
            facts.targets,
            facts.follow,
            facts.grab_reach(),
        )
    }

    fn run_backup(&mut self, facts: &Sample, allowed: bool, shield: Context) -> ControllerOutput {
        let filtered = Self::recipe_admission(facts, self.shield_up_b.receipt_pending(), true);
        let facts = filtered.as_ref().unwrap_or(facts);
        let mut timing = facts.backup_timing().unwrap_or_else(simple::Timing::fallback);
        timing.startup = if let Some(sequence) = facts.config.backup {
            let contact =
                Contact::recipe(sequence, shield.kind, facts.startup, facts.context.sequence_input_delay);
            contact.startup.map(|startup| contact.setup + startup)
        } else {
            Self::up_b_startup(shield.kind)
        };
        self.shield_up_b.sample(
            allowed,
            shield,
            facts.context,
            facts.targets,
            facts.follow,
            facts.limits.backup,
            facts.limits.backup_height,
            timing,
        )
    }

    /// A configured response waiting for its Grab to be mapped must still match
    /// the current shield/target; otherwise no R was delivered and the stale
    /// response yields to a fresh evaluation.
    fn revalidate_grab_wait(&mut self, facts: &Sample) {
        if !(self.configured_response
            && !self.configured_backup
            && self.configured_grab_wait
            && !self.grab_delivery_pending())
        {
            return;
        }
        let valid = facts.allowed
            && self.configured_shielded == facts.shielded
            && facts.shield.shield_ready
            && facts.shield.can_grab
            && facts.shield.grounded
            && facts.context.situation == crate::fighters::native_states::situation::GROUND
            && super::ground_grab_state(facts.shield.status)
            && super::locked_enemy(self.response.target(), facts.follow, &facts.targets).is_some_and(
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

    fn settle_grab(&mut self, facts: &Sample) -> ControllerOutput {
        let _ = self.response.sample(false, facts.settings, facts.context, facts.follow);
        self.configured_response = self.response.grab_delivery_pending();
        let _ = self.sample_configured_grab(facts);
        if !self.simple.delivery_pending() {
            self.configured_settling = false;
            self.simple.cancel();
        }
        ControllerOutput::NONE
    }

    fn continue_response(&mut self, facts: &Sample) -> ControllerOutput {
        let enemy = super::locked_enemy(self.response.target(), facts.follow, &facts.targets);
        if let Some(contact) = self.configured_contact {
            self.configured_clock.advance_pause(facts.context, enemy, 3600);
            let (range, height) = facts.limits.response(self.configured_backup);
            if !facts.allowed || facts.shield.threatened || self.configured_clock.expired {
                self.cancel_pending();
                return ControllerOutput::NONE;
            }
            if !enemy.is_some_and(|opponent| {
                contact.valid(
                    facts.shield,
                    facts.context,
                    opponent,
                    range,
                    height,
                    self.configured_clock.elapsed(),
                    false,
                )
            }) {
                let replace_grab =
                    !self.configured_backup && self.configured_grab_wait && !self.grab_delivery_pending();
                self.cancel_pending();
                if replace_grab {
                    return self.sample_grab(facts).unwrap_or_else(|| self.sample_backup(facts));
                }
                return ControllerOutput::NONE;
            }
        }
        let delivered = self.simple.delivery_pending();
        if delivered {
            let receipt = self.sample_configured_grab(facts);
            if receipt.owned == 0 {
                self.response.cancel();
                self.end_response();
                return ControllerOutput::NONE;
            }
        }
        let output = self.sample_response(facts, facts.context, enemy);
        if delivered {
            // A delivered Grab is a receipt, not another tape input or punish.
            self.response.cancel();
            self.end_response();
            return ControllerOutput::NONE;
        }
        if self.response.target().is_none() {
            self.end_response();
            if !self.simple.delivery_pending() {
                self.simple.cancel();
            }
        }
        output
    }

    /// The shielded ordinary Grab path. `None` when it neither owns inputs nor
    /// awaits a delivered request, so the backup may be considered.
    fn sample_grab(&mut self, facts: &Sample) -> Option<ControllerOutput> {
        let delivered = self.simple.delivery_pending();
        let grab = self.sample_configured_grab(facts);
        if grab.owned == 0 && !delivered && !self.simple.delivery_pending() {
            return None;
        }
        if grab.requested & SEQUENCE_GRAB_BUTTONS != 0 {
            if let Some(s) = facts.config.shield_grab {
                return Some(self.commit_configured(*s, facts, false));
            }
        }
        Some(grab)
    }

    /// Samples the backup.
    fn sample_backup(&mut self, facts: &Sample) -> ControllerOutput {
        // Reuse only the fallback's target/range admission for a custom
        // ordinary recipe. Its placeholder B is replaced below and never
        // delivered; Up-B availability must gate only an actual Up-B start.
        let shield =
            if facts.config.backup.is_some_and(|s| !crate::policies::reaction_rules::starts_direct_up_b(s)) {
                Context {
                    can_up_special: facts.shield.shield_ready
                        && (facts.shield.can_grab || facts.shield.can_jump || facts.shield.can_up_special),
                    ..facts.shield
                }
            } else {
                facts.shield
            };
        let output =
            self.run_backup(facts, facts.allowed && facts.shielded && facts.config.backup.is_some(), shield);
        if output.requested & MAPPER_B != 0 {
            if let Some(s) = facts.config.backup.filter(|_| facts.backup_timing().is_none()) {
                return self.commit_configured(*s, facts, true);
            }
        }
        output
    }

    fn commit_configured(&mut self, sequence: Sequence, facts: &Sample, backup: bool) -> ControllerOutput {
        let id = if backup { self.shield_up_b.target() } else { self.simple.target() };
        let Some(enemy) = super::locked_enemy(id, facts.follow, &facts.targets) else {
            self.cancel_pending();
            return ControllerOutput::NONE;
        };
        let contact =
            Contact::reaction_recipe(&sequence, facts.shield.kind, facts.startup, facts.context, enemy);
        let (range, height) = facts.limits.response(backup);
        if !contact.valid(facts.shield, facts.context, enemy, range, height, 0., false) {
            self.cancel_pending();
            return ControllerOutput::NONE;
        }
        // Grab readiness already authorized an ordinary configured response;
        // direct Up-B additionally keeps its specific native readiness gate.
        let mut context = facts.context;
        context.can_act =
            facts.shield.can_up_special || !crate::policies::reaction_rules::starts_direct_up_b(&sequence);
        if !self.response.start_sequence(sequence, context, enemy) {
            self.cancel_pending();
            return ControllerOutput::NONE;
        }
        if backup {
            self.shield_up_b.cancel();
        }
        self.configured_contact = Some(contact);
        self.configured_clock = crate::shared::timing::NativeAttempt::new();
        self.configured_clock.advance_pause(context, Some(enemy), sequence.timeout);
        self.configured_response = true;
        self.configured_backup = backup;
        self.configured_shielded = facts.shielded;
        self.configured_grab_wait = sequence.actions().iter().any(|a| a.requests_grab());
        self.sample_response(facts, context, Some(enemy))
    }

    /// Both the first press and subsequent tape steps must still reach the locked target.
    fn sample_response(
        &mut self,
        facts: &Sample,
        context: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        let output = self.response.sample(facts.allowed, facts.settings, context, enemy);
        if !self.validate_attack_output(facts, enemy, output) {
            self.cancel_pending();
            return ControllerOutput::NONE;
        }
        if output.requested & SEQUENCE_GRAB_BUTTONS != 0 {
            self.simple.rebase_custom_delivery();
        }
        output
    }

    fn validate_attack_output(
        &mut self,
        facts: &Sample,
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
        let (range, height) = facts.limits.response(self.configured_backup);
        if !enemy.is_some_and(|opponent| {
            contact.valid(facts.shield, facts.context, opponent, range, height, 0., true)
        }) {
            return false;
        }
        // Input emission is not native confirmation. Subsequent delivery and
        // receipt handling remain with their existing bounded owners.
        self.configured_contact = None;
        true
    }
}
