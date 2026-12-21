//! Bounded, input-only roll reaction rules. No native queries or file access.
use crate::config::settings::AssistSettings;
use crate::policies::ledge_trap::InputTimeline;
use crate::policies::move_input::{finite_positions, UpBFlow, UpBVerdict};
use crate::sequence_config::{Action, Sequence};
use crate::shared::observations::gameplay::ObservedOpponent as Target;
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};
mod automatic_watch;
pub use automatic_watch::starts_direct_up_b;

mod scope {
    //! Cheap admission/observation gates. No scans, native writes or recovery waits.

    use crate::fighters::native_states::{self as states, situation, status};

    /// Controllable grounded movement, ordinary landing, or native ready shield.
    /// A cancel flag alone never admits a new punish during an attack or dodge.
    pub fn automatic_start_status(status: i32) -> bool {
        matches!(
            status,
            status::WAIT..=status::TURN_RUN_BRAKE
                | status::SQUAT..=status::LANDING_LIGHT
                | states::GUARD_ON
                | states::GUARD
                | status::OTTOTTO
                | status::OTTOTTO_WAIT
        )
    }
    pub fn automatic_start_allowed(
        status: i32,
        situation: i32,
        stopped: bool,
        linked: bool,
    ) -> bool {
        situation == situation::GROUND && !stopped && !linked && automatic_start_status(status)
    }
    /// Grab attempts may be defended/punished. Pull/hold/pummel/throw and victims
    /// already in capture are not ordinary automatic-punish targets.
    pub fn automatic_target_available(status: i32) -> bool {
        status >= status::WAIT
            && !states::captured_or_scripted(status)
            && !matches!(
                status,
                status::CATCH_PULL | status::CATCH_DASH_PULL | status::CATCH_WAIT..=status::THROW
                    | status::CLIFF_CATCH_MOVE..=status::CLIFF_JUMP3 | status::DEAD | status::REBIRTH
            )
    }
    /// An existing authored sequence may keep reading its locked target through
    /// ledge invulnerability; it cannot acquire or retarget an attack there.
    pub fn automatic_follow_target_available(status: i32) -> bool {
        automatic_target_available(status)
            || (status::CLIFF_CATCH_MOVE..=status::CLIFF_JUMP3).contains(&status)
    }
    pub fn automatic_up_b_status(kind: i32, status: i32, _previous: i32) -> bool {
        states::up_special_status(kind, status)
    }

    /// Passive receipt observation is grounded and cannot admit an attack. A dodge
    /// cancel receipt belongs only to the already assisted own spot dodge.
    pub fn automatic_up_b_receipt_status(
        status: i32,
        situation: i32,
        assisted_dodge: bool,
    ) -> bool {
        situation == situation::GROUND
            && (automatic_start_status(status)
                || matches!(status, states::GUARD_OFF | states::GUARD_DAMAGE)
                || assisted_dodge && status == states::ESCAPE)
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct AutomaticObservationScope {
        pub acquire: bool,
        pub follow: bool,
    }
    impl AutomaticObservationScope {
        pub fn new(
            suspended: bool,
            status: i32,
            situation: i32,
            stopped: bool,
            linked: bool,
            assisted_dodge: bool,
            committed_sequence: bool,
        ) -> Self {
            if suspended || linked {
                return Self::default();
            }
            let follow_dodge =
                assisted_dodge && situation == situation::GROUND && status == states::ESCAPE;
            let follow_sequence = committed_sequence
                && automatic_target_available(status)
                && !crate::shared::controller::action_owner::native_grab_active(status)
                && !crate::policies::ledge_trap::sequence_interrupted(status)
                && !matches!(
                    status,
                    states::ESCAPE..=states::ESCAPE_AIR_SLIDE
                        | status::PASSIVE..=status::PASSIVE_CEIL
                        | status::DOWN_STAND..=status::DOWN_STAND_ATTACK
                );
            Self {
                acquire: automatic_start_allowed(status, situation, stopped, false),
                follow: follow_dodge || follow_sequence,
            }
        }

        pub fn with_up_b_receipt(
            mut self,
            suspended: bool,
            linked: bool,
            receipt: bool,
            status: i32,
            situation: i32,
            assisted_dodge: bool,
        ) -> Self {
            if suspended || linked {
                return Self::default();
            }
            self.follow |=
                receipt && automatic_up_b_receipt_status(status, situation, assisted_dodge);
            self
        }
        pub fn observe_targets(self) -> bool {
            self.acquire || self.follow
        }
    }

    pub fn automatic_fighter_target_available(kind: i32, status: i32) -> bool {
        automatic_target_available(status) && !states::fighter_noncombat(kind, status)
    }

    #[cfg(test)]
    mod tests {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/policy_reaction_scope.rs"));
    }
}
pub use automatic_watch::event as simple_event_for_status;
pub use automatic_watch::{sample_optional_simple, simple_readiness, SimpleStart};
pub use scope::{
    automatic_fighter_target_available, automatic_follow_target_available, automatic_start_allowed,
    automatic_start_status, automatic_target_available, automatic_up_b_receipt_status,
    automatic_up_b_status, AutomaticObservationScope,
};
/// Reactions and defensive follow-ups expose the same timeline and receipt
/// state. Admission, cancellation and any pending grab stay with each mode.
macro_rules! playback_accessors {
    ($direct:ident) => {
        pub fn target(&self) -> Option<u32> {
            self.target
        }
        pub fn needs_ground(&self) -> bool {
            self.plan.as_ref().is_some_and(InputTimeline::needs_ground)
        }
        pub fn attack_hold(&self) -> bool {
            self.plan.as_ref().is_some_and(InputTimeline::attack_hold)
        }
        pub fn right_stick(&self) -> Option<[f32; 2]> {
            self.plan.as_ref().map(InputTimeline::right_stick)
        }
        pub fn walking(&self) -> bool {
            self.plan.as_ref().is_some_and(InputTimeline::walking)
        }
        pub fn $direct(&self) -> bool {
            self.up_b.armed() && self.plan.is_some()
        }
        pub fn up_b_delivery_started(&self) -> bool {
            self.$direct() && self.up_b.started()
        }
        pub fn up_b_receipt_pending(&self) -> bool {
            self.$direct() && self.up_b.receipt_pending()
        }
        pub fn awaiting_up_b(&self) -> bool {
            self.$direct() && self.up_b.awaiting()
        }
        pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
            self.acknowledge_up_special(tick, target, false);
        }
        pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
            self.acknowledge_up_special(tick, target, true);
        }
        pub(crate) fn acknowledge_up_special(&mut self, tick: i64, target: u32, delivered: bool) {
            if self.$direct() && self.target == Some(target) {
                self.up_b.acknowledge(tick, delivered);
            }
        }
    };
}
pub(crate) use playback_accessors;

/// An automatic reaction tape: gaps inside delivered holds are safe, but missed
/// boundaries abort without replaying or retiming authored inputs.
pub(crate) fn automatic_plan(mut sequence: Sequence, enemy: Opponent) -> InputTimeline {
    sequence.while_held = false;
    let mut plan = InputTimeline::new(sequence, enemy);
    plan.guard_automatic_ground_actions();
    plan
}

pub(crate) enum PlaybackStep {
    Output(ControllerOutput),
    Waiting,
    MissingTarget,
    Cancelled,
}

/// Advance one already-admitted response. Only the locked actor can confirm
/// the initial special. A receipt wait must never emit another button press.
pub(crate) fn sample_automatic_plan(
    plan: &mut InputTimeline,
    up_b: &mut UpBFlow,
    settings: AssistSettings,
    mut context: GameplayContext,
    locked: Option<Opponent>,
) -> PlaybackStep {
    use PlaybackStep::*;
    if up_b.armed() {
        if up_b.receipt_pending()
            && !locked.is_some_and(|enemy| finite_positions(enemy.position, context.position))
        {
            return Cancelled;
        }
        match up_b.advance(context, settings.fighter_kind) {
            UpBVerdict::Cancel => return Cancelled,
            UpBVerdict::Wait => return Waiting,
            UpBVerdict::Confirm => {
                if let Some(enemy) = locked {
                    plan.confirm_initial_up_b(context, enemy);
                }
            }
            UpBVerdict::Continue => {}
        }
    }
    let enemy = locked.filter(|enemy| automatic_follow_target_available(enemy.status));
    if enemy.is_none() && !plan.inputs_only() {
        return MissingTarget;
    }
    context.held = true;
    let output = plan.sample(settings, context, enemy, None, 0.);
    match up_b.after_sample(output.requested) {
        UpBVerdict::Wait => Waiting,
        UpBVerdict::Cancel => Cancelled,
        _ => Output(output),
    }
}

/// Per-actor memory of a native event that may already have been answered.
#[derive(Clone, Copy)]
pub(crate) struct Track {
    pub id: u32,
    pub status: i32,
    pub motion: u64,
    pub frame: f32,
    pub rate: f32,
    pub used: bool,
}

pub(crate) type Tracks =
    [Option<Track>; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];

impl Track {
    pub fn observe(history: &Tracks, id: u32, status: i32, motion: u64, frame: f32, rate: f32) -> Self {
        let used = history.iter().flatten().any(|p| p.used && p.matches(id, status, motion, frame));
        Self { id, status, motion, frame, rate, used }
    }

    pub fn matches(&self, id: u32, status: i32, motion: u64, frame: f32) -> bool {
        crate::shared::timing::same_motion_event(
            (self.id, self.status, self.motion, self.frame),
            (id, status, motion, frame),
        )
    }

    fn continues(&self, target: &Target) -> bool {
        self.matches(target.id, target.status, target.motion, target.frame)
    }

    pub fn ended(&self, known: &[Option<(u32, i32)>]) -> bool {
        known
            .iter()
            .flatten()
            .any(|&(id, status)| id == self.id && status >= 0 && status != self.status)
    }
}

fn valid_event(target: &Target) -> bool {
    target.frame.is_finite()
        && target.frame >= 0.
        && target.rate.is_finite()
        && target.rate >= 0.
        && target.position.iter().all(|v| v.is_finite())
}

pub(crate) fn forget_ended(tracks: &mut Tracks, known: &[Option<(u32, i32)>]) {
    for track in tracks {
        if track.is_some_and(|event| event.ended(known)) {
            *track = None;
        }
    }
}

/// Missing samples are not evidence of a new event: keep selected memories of
/// actors absent from this poll in spare slots until a different status is seen.
pub(crate) fn retain_missing(
    tracks: &mut [Option<Track>],
    old: impl IntoIterator<Item = Track>,
    observed: impl Iterator<Item = (u32, i32)> + Clone,
    keep: impl Fn(&Track) -> bool,
) {
    for previous in old.into_iter().filter(|p| keep(p)) {
        if tracks.iter().flatten().any(|t| t.id == previous.id)
            || observed
                .clone()
                .any(|(id, status)| id == previous.id && status >= 0 && status != previous.status)
        {
            continue;
        }
        if let Some(empty) = tracks.iter_mut().find(|t| t.is_none()) {
            *empty = Some(previous);
        }
    }
}
/// Sets the upper bound for rules per mode.
pub const MAX_RULES_PER_MODE: usize = 8;
/// Sets the upper bound for rules.
pub const MAX_RULES: usize = 6;

#[path = "reaction_rules/schema.rs"]
mod schema;
pub use schema::{AutomaticEvent, Rule, Trigger};

/// Validates the response.
pub fn validate_response(s: Sequence) -> Result<(), String> {
    s.reaction.validate()?;
    crate::sequence_config::validate_facing_blocks(s.actions())?;
    if !s.reaction.active() {
        return Ok(());
    }
    if s.len == 0 || s.mode.is_some() {
        return Err("reaction requires an input recipe".into());
    }
    if s.actions().iter().any(|a| a.needs_ledge()) {
        return Err("onstage reaction has no ledge anchor; use opponent/away_from_opponent/facing/backward directions".into());
    }
    Ok(())
}
#[derive(Clone, Copy)]
pub struct Candidate {
    pub slot: usize,
    pub index: usize,
    pub sequence: Sequence,
}
pub struct Resolved {
    pub rules: Vec<Option<Candidate>>,
    pub len: usize,
    simple: Option<Box<[Option<Sequence>; 6]>>,
    simple_starts: [Option<SimpleStart>; 3],
    automatic_ground: [Option<(f32, f32)>; 6],
    automatic_up_special: u8,
}
impl Default for Resolved {
    fn default() -> Self {
        Self {
            rules: Vec::new(),
            len: 0,
            simple: None,
            simple_starts: [None; 3],
            automatic_ground: [None; 6],
            automatic_up_special: 0,
        }
    }
}
impl Resolved {
    /// Returns a configured automatic sequence without exposing its array
    /// layout to callers.
    pub fn automatic_sequence(&self, event: AutomaticEvent) -> Option<&Sequence> {
        self.simple_sequence(event.index())
    }
    pub fn simple_sequence(&self, index: usize) -> Option<&Sequence> {
        self.simple.as_ref().and_then(|s| s.get(index)).and_then(Option::as_ref)
    }
    pub fn has_simple_events(&self) -> bool {
        (0..3).any(|i| self.simple_sequence(i).is_some())
    }
    pub fn add(&mut self, c: Candidate) -> Result<(), String> {
        if !c.sequence.reaction.active() {
            return Ok(());
        }
        validate_response(c.sequence)?;
        if let Some(event) = AutomaticEvent::from_trigger(c.sequence.reaction.trigger) {
            let index = event.index();
            let simple = self.simple.get_or_insert_with(|| Box::new([None; 6]));
            if simple[index].is_some() {
                return Err(
                    "Auto-react supports one sequence per event; edit the existing event sequence"
                        .into(),
                );
            }
            simple[index] = Some(c.sequence);
            let up_special = starts_direct_up_b(&c.sequence);
            if up_special {
                self.automatic_up_special |= 1 << index;
            }
            if index < 3 {
                self.simple_starts[index] = Some(SimpleStart {
                    distance: c.sequence.reaction.max,
                    height: c.sequence.reaction.height,
                    up_special,
                });
            }
            if automatic_watch::needs_ground(&c.sequence) {
                self.automatic_ground[index] =
                    Some((c.sequence.reaction.max, c.sequence.reaction.height));
            }
        }
        self.rules.try_reserve(1).map_err(|_| "Not enough memory for assist rules")?;
        self.rules.push(Some(c));
        self.len += 1;
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feedback {
    #[default]
    Watching,
    State,
    Range,
    Height,
    Side,
    Crossing,
    Invulnerable,
    Matched(
        /// Carries the index of the matched rule in `Feedback`.
        u8,
    ),
    Cancelled,
    MissingTarget,
    Finished,
    UnknownTiming,
    Opening,
    IncomingThreat,
    Readiness,
}
impl Feedback {
    /// Returns the display label for the value.
    pub fn label(self) -> &'static str {
        match self {
            Self::Watching => "watching rolls",
            Self::State => "self state",
            Self::Range => "outside range",
            Self::Height => "height",
            Self::Side => "enemy side",
            Self::Crossing => "waiting for crossing",
            Self::Invulnerable => "waiting for vulnerability",
            Self::Matched(_) => "matched",
            Self::Cancelled => "preempted",
            Self::MissingTarget => "target lost",
            Self::Finished => "finished",
            Self::UnknownTiming => "unknown move/setup timing",
            Self::Opening => "contact outside recovery window",
            Self::IncomingThreat => "incoming attack",
            Self::Readiness => "waiting for native readiness",
        }
    }
}
/// Owns reaction playback and its proposal while preserving optional, boxed allocation.
#[derive(Default)]
pub struct Runtime {
    engine: Option<Box<Engine>>,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self { engine: None, output: ControllerOutput::NONE }
    }

    /// A finished plan still owns its last output until the mapper sees it.
    pub fn reserves_input(&self) -> bool {
        self.output.owned != 0 || self.policy().is_some_and(Engine::committed)
    }

    pub fn policy(&self) -> Option<&Engine> {
        self.engine.as_deref()
    }
    pub fn policy_mut(&mut self) -> Option<&mut Engine> {
        self.engine.as_deref_mut()
    }
    pub fn output(&self) -> ControllerOutput {
        self.output
    }

    pub fn evaluate(&mut self, sample: impl FnOnce(&mut Option<Box<Engine>>) -> ControllerOutput) {
        self.output = sample(&mut self.engine);
    }

    /// Recheck the same observed event after a held physical button is released.
    pub fn defer_initial_press(&mut self) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        if !engine.acquisition.is_some_and(|a| !a.delivered && a.pending.is_none())
            || engine.up_b_delivery_started()
        {
            return false;
        }
        engine.suspend();
        self.output = self.output.release_press();
        true
    }

    /// Cross-feature grab preemption retains the engine's lazy allocation.
    pub fn acquire_policy(&mut self) -> &mut Engine {
        self.engine.get_or_insert_with(Box::default)
    }

    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }
    pub fn cancel(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            engine.cancel();
        }
        self.clear_output();
    }
    /// Temporary owners cancel playback, not untouched observed events.
    /// This preserves event eligibility, never playback continuity or queued inputs.
    pub fn suspend(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            engine.suspend();
        }
        self.clear_output();
    }
    pub fn reset(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            **engine = Engine::default();
        }
        self.clear_output();
    }

    pub fn prepare(&mut self) {
        self.acquire_policy();
    }

    pub fn delivery_tick(&mut self, tick: i64) {
        if let Some(engine) = self.engine.as_mut() {
            engine.delivery_tick(tick);
        }
    }

    pub fn acknowledge_up_special(&mut self, tick: i64, target: u32, delivered: bool) {
        if let Some(engine) = self.engine.as_mut() {
            engine.acknowledge_up_special(tick, target, delivered);
        }
    }
}

/// One acquisition's delivery fence; preemption never resumes its old tape.
#[derive(Clone, Copy)]
struct Acquisition {
    generation: u64,
    event: Track,
    delivered: bool,
    pending: Option<i64>,
    preempted: bool,
}

#[derive(Default)]
pub struct Engine {
    tracks: Tracks,
    plan: Option<InputTimeline>,
    target: Option<u32>,
    pub feedback: Feedback,
    up_b: crate::policies::move_input::UpBFlow,
    acquisition: Option<Acquisition>,
    generation: u64,
}
impl Engine {
    /// Fence a selected report until the original mapper returns its result.
    pub fn prepare_delivery(&mut self, tick: i64) -> Option<u64> {
        let acquisition = self.acquisition.as_mut()?;
        if acquisition.preempted || self.plan.is_none() {
            return None;
        }
        acquisition.pending = Some(tick);
        Some(acquisition.generation)
    }

    /// Delivery, including partial movement, permanently consumes this event.
    pub fn acknowledge_delivery(&mut self, generation: u64, tick: i64, delivered: bool) {
        if let Some(acquisition) = self
            .acquisition
            .as_mut()
            .filter(|a| a.generation == generation && a.pending == Some(tick))
        {
            acquisition.pending = None;
            acquisition.delivered |= delivered;
        }
    }

    /// A restored report never reached the original mapper. Discard its tape,
    /// but retain eligibility for a fresh response to this still-current event.
    pub fn abandon_delivery(&mut self, generation: u64, tick: i64) {
        if self
            .acquisition
            .is_some_and(|a| a.generation == generation && a.pending == Some(tick))
        {
            self.suspend();
            self.acknowledge_delivery(generation, tick, false);
        }
    }

    fn observe_acquisition(&mut self, targets: &[Option<Target>; 8]) {
        let Some(mut acquisition) = self.acquisition else {
            return;
        };
        let current = targets
            .iter()
            .flatten()
            .find(|t| valid_event(t) && acquisition.event.continues(t));
        let Some(current) = current else {
            // A roster gap or replacement cannot reopen the old consumed event.
            self.acquisition = None;
            return;
        };
        acquisition.event.frame = current.frame;
        self.acquisition = Some(acquisition);
    }
    pub fn observe_statuses<const N: usize>(&mut self, known: &[Option<(u32, i32)>; N]) {
        forget_ended(&mut self.tracks, known);
        if self.acquisition.is_some_and(|a| a.event.ended(known)) {
            self.acquisition = None;
        }
    }
    playback_accessors!(direct_up_b);

    pub fn committed(&self) -> bool {
        self.plan.is_some()
    }

    pub fn delivery_tick(&mut self, tick: i64) {
        if self.direct_up_b() {
            self.up_b.tick(tick);
        }
    }

    pub fn cancel(&mut self) {
        self.plan = None;
        self.target = None;
        self.up_b.disarm();
        self.acquisition = None;
        self.feedback = Feedback::Cancelled;
    }
    /// Preemption may reopen only the current, entirely undelivered event.
    /// Keep pending original-mapper receipts fenced even after discarding playback.
    pub fn suspend(&mut self) {
        let acquisition = self.acquisition;
        self.cancel();
        self.acquisition = acquisition.map(|mut a| {
            a.preempted = true;
            a
        });
    }
    /// Rebuild the per-slot event memory from this poll. A consumed event whose
    /// actor is missing stays consumed until a different status is observed.
    fn observe_events(&mut self, targets: &[Option<Target>; 8], tracked: impl Fn(&Target) -> bool) {
        let old = self.tracks;
        self.tracks = std::array::from_fn(|i| {
            // History has spare slots for actors missing from this bounded scan.
            let t = targets.get(i).copied().flatten().filter(|t| tracked(t) && valid_event(t))?;
            Some(Track::observe(&old, t.id, t.status, t.motion, t.frame, t.rate))
        });
        retain_missing(
            &mut self.tracks,
            old.into_iter().flatten(),
            targets.iter().flatten().map(|t| (t.id, t.status)),
            |p| p.used,
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/policy_reaction_rules.rs"]
mod tests;
