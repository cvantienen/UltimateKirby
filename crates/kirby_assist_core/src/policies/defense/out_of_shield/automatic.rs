//! File configuration over the existing grab/backup admission and delivery paths.
use super::*;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;
use crate::shared::native_input::MAPPER_B;
use crate::shared::native_input::MAPPER_R;
use crate::shared::native_input::MAPPER_ZR;
use crate::sequence_config::Action;
use crate::sequence_config::Sequence;
use crate::config::settings::AssistSettings;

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
/// Runtime Smash data carried by `AutomaticLimits`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomaticLimits {
    pub close: f32,
    pub shield_height: f32,
    pub backup: f32,
    pub backup_height: f32,
}
impl AutomaticLimits {
    pub(super) fn reach(self, shielded: bool, startup: Option<f32>) -> simple::Reach {
        simple::Reach {
            range: self.close,
            height: self.shield_height,
            startup,
            shielded,
        }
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
/// Checks whether literal input.
fn literal_input(action: &Action, buttons: u32, stick: [f32; 2], frames: u8) -> bool {
    match action {
        Action::Input {
            buttons: b,
            stick: s,
            frames: f,
            ..
        }
        | Action::OpponentInput {
            buttons: b,
            stick: s,
            frames: f,
        } => *b == buttons && *s == stick && *f == frames,
        Action::Controller {
            buttons: b,
            stick: s,
            cstick,
            frames: f,
            ..
        } => *b == buttons && *s == stick && *f == frames && *cstick == [0.; 2],
        _ => false,
    }
}
/// Gets backup timing if it is available.
fn backup_timing(s: &Sequence) -> Option<super::shield_up_b::Timing> {
    if s.start_delay != 0 || s.timeout < 24 {
        return None;
    }
    let frames = match s.actions().first()? {
        Action::Input { frames, .. }
        | Action::OpponentInput { frames, .. }
        | Action::Controller { frames, .. } => *frames,
        _ => return None,
    };
    if frames == 0 || !literal_input(&s.actions()[0], MAPPER_B, [0., 1.], frames) {
        return None;
    }
    if s.actions().len() != 1 {
        return None;
    }
    Some(super::shield_up_b::Timing {
        delivery: frames,
        timeout: s.timeout,
        startup: None,
    })
}

/// One automatic sample's facts, shared by the steps below.
#[derive(Clone, Copy)]
struct Sample<'a> {
    allowed: bool,
    c: Context,
    context: GameplayContext,
    targets: [Option<crate::policies::spot_dodge::roll_read::Target>; 8],
    follow: Option<Opponent>,
    shielded: bool,
    limits: AutomaticLimits,
    startup: Option<f32>,
    settings: AssistSettings,
    config: AutomaticConfig<'a>,
    tail_punish: bool,
}
impl Sample<'_> {
    fn backup_timing(&self) -> Option<super::shield_up_b::Timing> {
        self.config.backup.and_then(backup_timing)
    }
}

impl OutOfShield {
    /// Samples the automatic configured.
    pub fn sample_automatic_configured(
        &mut self,
        allowed: bool,
        c: Context,
        context: GameplayContext,
        targets: [Option<crate::policies::spot_dodge::roll_read::Target>; 8],
        follow: Option<Opponent>,
        shielded: bool,
        close: f32,
        startup: Option<f32>,
        settings: AssistSettings,
        config: AutomaticConfig<'_>,
    ) -> ControllerOutput {
        self.bind_actor(c);
        if config.backup.is_none()
            && (self.shield_up_b.active() || self.configured_response && self.configured_backup)
        {
            self.shield_up_b.cancel();
            self.response.suspend();
            self.configured_response = self.response.grab_delivery_pending();
            self.configured_backup = false;
            return ControllerOutput::default();
        }
        let f = Sample {
            allowed,
            c,
            context,
            targets,
            follow,
            shielded: shielded
                || matches!(
                    c.status,
                    crate::fighters::native_states::GUARD_ON..=crate::fighters::native_states::GUARD_DAMAGE
                ),
            limits: config.limits(close),
            startup,
            settings,
            config,
            tail_punish: false,
        };
        self.revalidate_grab_wait(&f);
        // Delivered Up-B owns an input-free receipt, not a new shield tail.
        // Process native confirmation or cancellation even after shield ends.
        if self.configured_response && self.response.up_b_delivery_started() {
            return self.continue_response(&f);
        }
        if self.shield_up_b.delivery_started() {
            return self.run_backup(&f, f.allowed, f.c);
        }
        if let Some(output) = self.sample_guard_tail(&f) {
            return output;
        }
        self.sample_response_or_grab(&f)
    }

    fn sample_guard_tail(&mut self, f: &Sample) -> Option<ControllerOutput> {
        let eligible = f.allowed
            && f.shielded
            && f.context.gameplay
            && matches!(
                f.c.status,
                crate::fighters::native_states::GUARD_ON
                    | crate::fighters::native_states::GUARD
                    | crate::fighters::native_states::GUARD_DAMAGE
            );
        if eligible
            && (f.c.threatened || f.c.status == crate::fighters::native_states::GUARD_DAMAGE)
            && self.configured_response
            && !self.simple.delivery_pending()
            && !self.shield_up_b.receipt_pending()
        {
            self.cancel_pending();
        }
        let enemy = f
            .follow
            .or_else(|| nearest_enemy(f.c.position[0], &f.targets, None, |_| true))
            .and_then(|e| {
                e.motion.map(|m| {
                    (
                        e.id,
                        crate::policies::autopilot_guard::GuardClock {
                            status: e.status,
                            motion: m.kind,
                            frame: m.frame,
                            rate: m.rate,
                            stopped: false,
                        },
                    )
                })
            });
        let threatened = f.c.threatened
            || f.c.status == crate::fighters::native_states::GUARD_DAMAGE;
        if eligible && threatened {
            self.guard_tail_armed = true;
            self.guard_unknown_polls = 0;
        }
        let clock_known = f.c.motion != crate::shared::timing::NO_MOTION_KIND
            && f.c.frame.is_finite() && f.c.frame >= 0.
            && f.c.rate.is_finite() && f.c.rate >= 0.
            && (self.guard_previous_pose.is_some_and(|(status, motion, frame)| {
                status == f.c.status && motion == f.c.motion
                    && f.c.rate > 0. && f.c.frame > frame
            }) || enemy.is_some_and(|(_, e)| {
                e.motion != crate::shared::timing::NO_MOTION_KIND
                    && e.frame.is_finite() && e.frame >= 0.
                    && e.rate.is_finite() && e.rate > 0.
            }));
        self.guard_previous_pose = eligible.then_some((f.c.status, f.c.motion, f.c.frame));
        // Missing clocks are not evidence that the block gap is safe. Keep a
        // bounded conservative hold without changing the shared guard clock.
        let uncertain = eligible && self.guard_tail_armed && !clock_known;
        if uncertain && !threatened && !f.c.stopped && !f.context.stopped {
            self.guard_unknown_polls = self.guard_unknown_polls.saturating_add(1);
        }
        let holding = self.guard_hold.sample_with_progress(
            eligible,
            f.c.threatened,
            crate::policies::autopilot_guard::GuardClock {
                status: f.c.status,
                motion: f.c.motion,
                frame: f.c.frame,
                rate: f.c.rate,
                stopped: f.c.stopped || f.context.stopped,
            },
            6.,
            enemy,
        );
        let holding = holding || uncertain && self.guard_unknown_polls < 24;
        if !eligible || !holding {
            self.guard_tail_armed = false;
            self.guard_unknown_polls = 0;
        }
        // A safe ordinary catch does not need the expired attack's tail clock.
        if holding && self.immediate_catch_opportunity(f) {
            return Some(self.sample_response_or_grab(f));
        }
        if holding && self.immediate_tail_punish(f) {
            let mut punish = *f;
            punish.tail_punish = true;
            punish.targets = f.targets.map(|target| target.filter(|e| {
                e.actionable_in.is_some_and(|last| last.is_finite() && last > 0.)
            }));
            punish.follow = f.follow.filter(|e| {
                e.actionable_in.is_some_and(|last| last.is_finite() && last > 0.)
            });
            punish.c.can_grab &= f.startup.is_some() && Self::immediate_grab_recipe(f);
            if !f.config.backup.is_some_and(|s| s.start_delay == 0
                && crate::policies::reaction_rules::starts_direct_up_b(s)) {
                punish.config.backup = None;
            }
            return Some(self.sample_response_or_grab(&punish));
        }
        if holding
            && !self.simple.delivery_pending()
            && !self.shield_up_b.receipt_pending()
            && !self.configured_response
        {
            self.simple.cancel();
            self.shield_up_b.cancel();
            return Some(ControllerOutput {
                owned: crate::policies::ledge_trap::SEQUENCE_BUTTONS,
                requested: MAPPER_ZR,
                stick: Some([0.; 2]),
                ..Default::default()
            });
        }
        None
    }

    pub(super) fn up_b_startup(kind: i32) -> Option<f32> {
        let fighter = crate::fighters::fighter_data::fighter(kind)?;
        let motion = fighter.move_for_motion(crate::shared::timing::motion_hash("special_hi"))
            .and_then(|data| data.active.iter().map(|span| span.first).min())
            .map(f32::from);
        motion.or_else(|| {
            [("outofshield.fastestmoves", "outofshield.1"),
             ("outofshield.2ndfastestmoves", "outofshield.2"),
             ("outofshield.3rdfastestmoves", "outofshield.3")]
                .into_iter().filter_map(|(name, frames)| {
                    (fighter.stat(name)? == "UpB").then(|| fighter.numeric_stat(frames)).flatten()
                }).filter(|frames| frames.is_finite() && (1.0..=120.0).contains(frames))
                .min_by(f32::total_cmp)
        })
    }

    fn immediate_grab_recipe(f: &Sample) -> bool {
        f.config.shield_grab.is_none_or(|s| {
            s.start_delay == 0 && s.actions().first().is_some_and(|a| match a {
                Action::Input { buttons, stick, frames, .. }
                | Action::OpponentInput { buttons, stick, frames } =>
                    *buttons == MAPPER_R && *stick == [0.; 2] && *frames > 0,
                Action::Controller { buttons, stick, cstick, frames, .. } =>
                    *buttons == MAPPER_R && *stick == [0.; 2]
                        && *cstick == [0.; 2] && *frames > 0,
                _ => false,
            })
        })
    }

    fn immediate_catch_opportunity(&self, f: &Sample) -> bool {
        if !f.allowed || !f.context.gameplay || !f.c.grounded
            || f.context.situation != crate::fighters::native_states::situation::GROUND
            || !super::ground_grab_state(f.c.status) || !f.c.shield_ready
            || f.c.stopped || f.context.stopped || f.c.threatened
            || self.configured_response || self.simple.active() || self.shield_up_b.active()
        {
            return false;
        }
        if f.c.can_grab && nearest_enemy(f.c.position[0], &f.targets, f.follow, |e| {
            simple::catch_opportunity(e)
                && simple::target_valid(f.c, f.context, e, f.limits.reach(f.shielded, f.startup))
        }).is_some() {
            return true;
        }
        let Some(backup) = f.config.backup else { return false; };
        let direct = crate::policies::reaction_rules::starts_direct_up_b(backup);
        let ready = if direct { f.c.can_up_special }
            else { f.c.can_grab || f.c.can_jump || f.c.can_up_special };
        let startup = direct.then(|| Self::up_b_startup(f.c.kind)).flatten()
            .map(|frames| frames + f.context.input_delay);
        ready && f.context.input_delay.is_finite()
            && (0.0..=120.0).contains(&f.context.input_delay)
            && nearest_enemy(f.c.position[0], &f.targets, f.follow, |e| {
                simple::catch_opportunity(e) && e.vulnerable
                    && super::automatic_shield_target_status(e.status)
                    && simple::timing_feasible(e, startup)
                    && super::target_within_range(f.c.position, e.position,
                        f.limits.backup, f.limits.backup_height)
                    && startup.is_none_or(|frames| simple::projected_within_range(
                        f.c, f.context, e, f.limits.backup, f.limits.backup_height, frames))
            }).is_some()
    }

    fn immediate_tail_punish(&self, f: &Sample) -> bool {
        if !f.allowed || !f.context.gameplay || !f.c.grounded
            || f.context.situation != crate::fighters::native_states::situation::GROUND
            || !super::ground_grab_state(f.c.status) || !f.c.shield_ready
            || f.c.stopped || f.context.stopped || f.c.threatened
            || self.configured_response || self.simple.active() || self.shield_up_b.active()
        {
            return false;
        }
        let known_window = |e: Opponent| e.actionable_in
            .is_some_and(|last| last.is_finite() && last > 0.);
        if f.c.can_grab && Self::immediate_grab_recipe(f) && f.startup.is_some()
            && nearest_enemy(f.c.position[0], &f.targets, f.follow, |e| {
                known_window(e)
                    && simple::target_valid(f.c, f.context, e, f.limits.reach(true, f.startup))
            }).is_some()
        {
            return true;
        }
        if !f.config.backup.is_some_and(|s| s.start_delay == 0
            && crate::policies::reaction_rules::starts_direct_up_b(s)) {
            return false;
        }
        let startup = Self::up_b_startup(f.c.kind)
            .map(|first| first + f.context.input_delay);
        f.c.can_up_special && f.context.input_delay.is_finite()
            && (0.0..=120.0).contains(&f.context.input_delay)
            && startup.is_some_and(|frames| nearest_enemy(f.c.position[0], &f.targets, f.follow, |e| {
                known_window(e) && e.vulnerable
                    && super::automatic_shield_target_status(e.status)
                    && simple::timing_feasible(e, Some(frames))
                    && super::target_within_range(f.c.position, e.position, f.limits.backup, f.limits.backup_height)
                    && simple::projected_within_range(f.c, f.context, e, f.limits.backup, f.limits.backup_height, frames)
            }).is_some())
    }

    fn sample_response_or_grab(&mut self, f: &Sample) -> ControllerOutput {
        if self.configured_settling {
            return self.settle_grab(f);
        }
        if self.configured_response {
            return self.continue_response(f);
        }
        if !f.shielded {
            self.simple.cancel();
            return ControllerOutput::default();
        }
        let mut fallback_ended = false;
        if self.shield_up_b.active() {
            self.simple.cancel();
            let output = self.run_backup(f, f.allowed, f.c);
            if output.owned != 0 || self.shield_up_b.active() {
                return output;
            }
            fallback_ended = true;
        }
        if let Some(output) = self.sample_grab(f, fallback_ended) {
            return output;
        }
        self.sample_backup(f)
    }

    fn recipe_sample<'a>(f: &Sample<'a>, sequence: &Sequence, range: f32, height: f32) -> Sample<'a> {
        let contact = super::contact::Contact::recipe(sequence, f.c.kind, f.startup, f.context.sequence_input_delay);
        let valid = |e| contact.valid(f.c, f.context, e, range, height, 0., false);
        let mut filtered = *f;
        filtered.targets = f.targets.map(|target| target.filter(|e| {
            valid(super::locked_enemy(Some(e.id), f.follow, &f.targets).unwrap_or_else(|| super::copied_target(e)))
        }));
        filtered.follow = f.follow.filter(|e| valid(*e));
        filtered
    }

    /// Samples the configured grab.
    fn sample_configured_grab(&mut self, f: &Sample) -> ControllerOutput {
        let filtered;
        let f = if !self.simple.delivery_pending() {
            if let Some(sequence) = f.config.shield_grab {
                filtered = Self::recipe_sample(f, sequence, f.limits.close, f.limits.shield_height);
                &filtered
            } else { f }
        } else { f };
        self.simple.sample(
            f.allowed,
            f.c,
            f.context,
            f.targets,
            f.follow,
            f.limits.reach(f.shielded, f.config.shield_grab.map(|s| {
                super::contact::Contact::recipe(s, f.c.kind, f.startup, f.context.sequence_input_delay).horizon().min((120. - f.context.input_delay).max(0.001))
            }).or(f.startup)),
        )
    }

    /// Runs the backup.
    fn run_backup(&mut self, f: &Sample, allowed: bool, c: Context) -> ControllerOutput {
        let filtered;
        let f = if !self.shield_up_b.receipt_pending() {
            if let Some(sequence) = f.config.backup {
                filtered = Self::recipe_sample(f, sequence, f.limits.backup, f.limits.backup_height);
                &filtered
            } else { f }
        } else { f };
        let mut timing = f
            .backup_timing()
            .unwrap_or_else(super::shield_up_b::Timing::legacy);
        if f.config.backup.is_none_or(crate::policies::reaction_rules::starts_direct_up_b) {
            timing.startup = if f.tail_punish {
                Self::up_b_startup(c.kind)
            } else {
                crate::fighters::fighter_data::fighter(c.kind)
                    .and_then(|fighter| fighter.move_for_motion(crate::shared::timing::motion_hash("special_hi")))
                    .and_then(|data| data.active.iter().map(|span| span.first).min())
                    .map(f32::from)
            };
        }
        self.shield_up_b.sample(
            allowed,
            c,
            f.context,
            f.targets,
            f.follow,
            f.limits.backup,
            f.limits.backup_height,
            timing,
        )
    }

    /// A configured response waiting for its Grab to be mapped must still match
    /// the current shield/target; otherwise no R was delivered and the stale
    /// response yields to a fresh evaluation.
    fn revalidate_grab_wait(&mut self, f: &Sample) {
        if !(self.configured_response
            && !self.configured_backup
            && self.configured_grab_wait
            && !self.grab_delivery_pending())
        {
            return;
        }
        let valid = f.allowed
            && self.configured_shielded == f.shielded
            && f.c.grounded
            && f.context.situation == crate::fighters::native_states::situation::GROUND
            && super::ground_grab_state(f.c.status)
            && super::locked_enemy(self.response.target(), f.follow, &f.targets).is_some_and(|e| {
                self.configured_contact.is_some()
                    || simple::target_valid(f.c, f.context, e, f.limits.reach(f.shielded, f.startup))
            });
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

    fn settle_grab(&mut self, f: &Sample) -> ControllerOutput {
        let _ = self.response.sample(false, f.settings, f.context, f.follow);
        self.configured_response = self.response.grab_delivery_pending();
        let _ = self.sample_configured_grab(f);
        if !self.simple.delivery_pending() {
            self.configured_settling = false;
            self.simple.cancel();
        }
        ControllerOutput::default()
    }

    fn continue_response(&mut self, f: &Sample) -> ControllerOutput {
        let enemy = super::locked_enemy(self.response.target(), f.follow, &f.targets);
        if let Some(contact) = self.configured_contact {
            self.configured_clock.advance_pause(f.context, enemy, 3600);
            let (range, height) = if self.configured_backup {
                (f.limits.backup, f.limits.backup_height)
            } else { (f.limits.close, f.limits.shield_height) };
            if !f.allowed || f.c.threatened
                || self.configured_clock.expired
                || !enemy.is_some_and(|e| contact.valid(f.c, f.context, e, range, height,
                    self.configured_clock.elapsed(), false)) {
                self.cancel_pending();
                return ControllerOutput::default();
            }
        }
        let delivered = self.simple.delivery_pending();
        if delivered {
            let receipt = self.sample_configured_grab(f);
            if receipt.owned == 0 {
                self.response.cancel();
                self.end_response();
                return ControllerOutput::default();
            }
        }
        let output = self
            .response
            .sample(f.allowed, f.settings, f.context, enemy);
        if !self.validate_attack_output(f, enemy, output) {
            self.cancel_pending();
            return ControllerOutput::default();
        }
        if delivered && output.requested & MAPPER_R == 0 {
            // A queued Grab must never become a throw-producing B/Up input.
            self.response.cancel();
            self.end_response();
            return ControllerOutput::default();
        }
        if !self.simple.delivery_pending() && output.requested & MAPPER_R != 0 {
            self.simple.rebase_custom_delivery();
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
    fn sample_grab(&mut self, f: &Sample, fallback_ended: bool) -> Option<ControllerOutput> {
        if !f.shielded {
            return None;
        }
        let delivered = self.simple.delivery_pending();
        let grab = self.sample_configured_grab(f);
        if grab.owned == 0 && !fallback_ended && !delivered && !self.simple.delivery_pending() {
            return None;
        }
        if grab.requested & MAPPER_R != 0 {
            if let Some(s) = f.config.shield_grab {
                return Some(self.commit_configured(*s, f, false));
            }
        }
        Some(grab)
    }

    /// Samples the backup.
    fn sample_backup(&mut self, f: &Sample) -> ControllerOutput {
        // Reuse only the fallback's target/range admission for a custom
        // ordinary recipe. Its placeholder B is replaced below and never
        // delivered; Up-B availability must gate only an actual Up-B start.
        let c = if f
            .config
            .backup
            .is_some_and(|s| !crate::policies::reaction_rules::starts_direct_up_b(s))
        {
            Context {
                can_up_special: f.c.shield_ready
                    && (f.c.can_grab || f.c.can_jump || f.c.can_up_special),
                ..f.c
            }
        } else {
            f.c
        };
        let output = self.run_backup(f, f.allowed && f.shielded && f.config.backup.is_some(), c);
        if output.requested & MAPPER_B != 0 {
            if let Some(s) = f.config.backup.filter(|_| f.backup_timing().is_none()) {
                return self.commit_configured(*s, f, true);
            }
        }
        output
    }

    fn commit_configured(
        &mut self,
        sequence: Sequence,
        f: &Sample,
        backup: bool,
    ) -> ControllerOutput {
        let id = if backup {
            self.shield_up_b.target()
        } else {
            self.simple.target()
        };
        let Some(enemy) = super::locked_enemy(id, f.follow, &f.targets) else {
            self.cancel_pending();
            return ControllerOutput::default();
        };
        let contact = super::contact::Contact::recipe(&sequence, f.c.kind, f.startup, f.context.sequence_input_delay);
        let (range, height) = if backup { (f.limits.backup, f.limits.backup_height) }
            else { (f.limits.close, f.limits.shield_height) };
        if !contact.valid(f.c, f.context, enemy, range, height, 0., false) {
            self.cancel_pending();
            return ControllerOutput::default();
        }
        // Grab readiness already authorized an ordinary configured response;
        // direct Up-B additionally keeps its specific native readiness gate.
        let mut context = f.context;
        if !crate::policies::reaction_rules::starts_direct_up_b(&sequence) {
            context.can_act = true;
        }
        if !self.response.start_sequence(sequence, context, enemy) {
            self.cancel_pending();
            return ControllerOutput::default();
        }
        if backup {
            self.shield_up_b.cancel();
        }
        self.configured_contact = Some(contact);
        self.configured_clock = crate::policies::ledge_trap::NativeAttempt::new();
        self.configured_clock.advance_pause(context, Some(enemy), sequence.timeout);
        self.configured_response = true;
        self.configured_backup = backup;
        self.configured_shielded = f.shielded;
        self.configured_grab_wait = sequence.actions().iter().any(|a| match a {
            Action::Input { buttons, .. }
            | Action::OpponentInput { buttons, .. }
            | Action::Controller { buttons, .. }
            | Action::Tap { buttons, .. } => buttons & MAPPER_R != 0,
            _ => false,
        });
        let output = self
            .response
            .sample(f.allowed, f.settings, context, Some(enemy));
        if !self.validate_attack_output(f, Some(enemy), output) {
            self.cancel_pending();
            return ControllerOutput::default();
        }
        if output.requested & MAPPER_R != 0 {
            self.simple.rebase_custom_delivery();
        }
        output
    }

    fn validate_attack_output(&mut self, f: &Sample, enemy: Option<Opponent>, output: ControllerOutput) -> bool {
        if output.requested & (crate::shared::native_input::MAPPER_A | MAPPER_B | MAPPER_R) == 0
            && self.response.right_stick().is_none_or(|stick| stick == [0.; 2]) {
            return true;
        }
        let Some(contact) = self.configured_contact else { return true; };
        let (range, height) = if self.configured_backup { (f.limits.backup, f.limits.backup_height) }
            else { (f.limits.close, f.limits.shield_height) };
        if !enemy.is_some_and(|e| contact.valid(f.c, f.context, e, range, height, 0., true)) {
            return false;
        }
        // Input emission is not native confirmation. Subsequent delivery and
        // receipt handling remain with their existing bounded owners.
        self.configured_contact = None;
        true
    }
}
