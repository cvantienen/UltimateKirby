//! Bounded, input-only roll reaction rules. No native queries or file access.
use crate::config::settings::AssistSettings;
use crate::policies::ledge_trap::InputTimeline;
use crate::shared::observations::gameplay::ObservedOpponent as Target;
use crate::sequence_config::Action;
use crate::sequence_config::Sequence;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;
/// Checks whether starts direct up b.
pub fn starts_direct_up_b(sequence: &Sequence) -> bool {
    automatic_watch::starts_up_b(sequence)
}
#[path = "reaction_rules/automatic_watch.rs"]
mod automatic_watch;
mod scope {
    //! Cheap admission/observation gates. No scans, native writes or recovery waits.

    /// Controllable grounded movement, ordinary landing, or native ready shield.
    /// A cancel flag alone never admits a new punish during an attack or dodge.
    pub fn automatic_start_status(status: i32) -> bool {
        matches!(
            status,
            crate::fighters::native_states::status::WAIT..=crate::fighters::native_states::status::TURN_RUN_BRAKE
                | crate::fighters::native_states::status::SQUAT..=crate::fighters::native_states::status::LANDING_LIGHT
                | crate::fighters::native_states::GUARD_ON
                | crate::fighters::native_states::GUARD
                | crate::fighters::native_states::status::OTTOTTO
                | crate::fighters::native_states::status::OTTOTTO_WAIT
        )
    }
    /// Checks whether automatic start allowed.
    pub fn automatic_start_allowed(
        status: i32,
        situation: i32,
        stopped: bool,
        linked: bool,
    ) -> bool {
        situation == crate::fighters::native_states::situation::GROUND
            && !stopped
            && !linked
            && automatic_start_status(status)
    }
    /// Grab attempts may be defended/punished. Pull/hold/pummel/throw and victims
    /// already in capture are not ordinary automatic-punish targets.
    pub fn automatic_target_available(status: i32) -> bool {
        status >= crate::fighters::native_states::status::WAIT
            && !crate::fighters::native_states::captured_or_scripted(status)
            && !matches!(status,crate::fighters::native_states::status::CATCH_PULL|crate::fighters::native_states::status::CATCH_DASH_PULL|crate::fighters::native_states::status::CATCH_WAIT..=crate::fighters::native_states::status::THROW|crate::fighters::native_states::status::CLIFF_CATCH_MOVE..=crate::fighters::native_states::status::CLIFF_JUMP3|crate::fighters::native_states::status::DEAD|crate::fighters::native_states::status::REBIRTH)
    }
    /// An existing authored sequence may keep reading its locked target through
    /// ledge invulnerability; it cannot acquire or retarget an attack there.
    pub fn automatic_follow_target_available(status: i32) -> bool {
        automatic_target_available(status)
            || (crate::fighters::native_states::status::CLIFF_CATCH_MOVE
                ..=crate::fighters::native_states::status::CLIFF_JUMP3)
                .contains(&status)
    }
    /// Checks whether automatic up b status.
    pub fn automatic_up_b_status(kind: i32, status: i32, _previous: i32) -> bool {
        crate::fighters::native_states::up_special_status(kind, status)
    }

    /// Passive receipt observation is grounded and cannot admit an attack. A dodge
    /// cancel receipt belongs only to the already assisted own spot dodge.
    pub fn automatic_up_b_receipt_status(
        status: i32,
        situation: i32,
        assisted_dodge: bool,
    ) -> bool {
        situation == crate::fighters::native_states::situation::GROUND
            && (automatic_start_status(status)
                || matches!(
                    status,
                    // Guard states: off means the character is not actively guarding.
                    // Guard damage indicates the character has been hit while guarding.
                    crate::fighters::native_states::GUARD_OFF | crate::fighters::native_states::GUARD_DAMAGE
                )
                // Check for assisted dodge condition.
                || assisted_dodge && status == crate::fighters::native_states::ESCAPE)
    }

    /// Runtime Smash data carried by `AutomaticObservationScope`.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct AutomaticObservationScope {
        pub acquire: bool,
        pub follow: bool,
    }
    impl AutomaticObservationScope {
        /// Constructs a new value with the type’s initial state.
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
            Self {
                acquire: automatic_start_allowed(status, situation, stopped, false),
                follow: assisted_dodge
                    && situation == crate::fighters::native_states::situation::GROUND
                    && status == crate::fighters::native_states::ESCAPE
                    || committed_sequence
                        && automatic_target_available(status)
                        && !crate::shared::controller::action_owner::native_grab_active(status)
                        && !crate::policies::ledge_trap::sequence_interrupted(status)
                        && !matches!(
                            status,
                            crate::fighters::native_states::ESCAPE..=crate::fighters::native_states::ESCAPE_AIR_SLIDE
                                | crate::fighters::native_states::status::PASSIVE..=crate::fighters::native_states::status::PASSIVE_CEIL
                                | crate::fighters::native_states::status::DOWN_STAND..=crate::fighters::native_states::status::DOWN_STAND_ATTACK
                        ),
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
        /// Observes the targets.
        pub fn observe_targets(self) -> bool {
            self.acquire || self.follow
        }
    }

    /// Checks whether automatic fighter target available.
    pub fn automatic_fighter_target_available(kind: i32, status: i32) -> bool {
        automatic_target_available(status)
            && !crate::fighters::native_states::fighter_noncombat(kind, status)
    }

    #[cfg(test)]
    mod tests {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/unit/policy_reaction_scope.rs"
        ));
    }
}
pub use automatic_watch::{sample_optional_simple, simple_readiness, SimpleStart};
pub use automatic_watch::event as simple_event_for_status;
pub use scope::{
    automatic_fighter_target_available, automatic_follow_target_available, automatic_start_allowed,
    automatic_start_status, automatic_target_available, automatic_up_b_receipt_status,
    automatic_up_b_status, AutomaticObservationScope,
};
/// An automatic reaction tape: gaps inside delivered holds are safe, but missed
/// boundaries abort without replaying or retiming authored inputs.
pub(crate) fn automatic_plan(sequence: Sequence, enemy: Opponent) -> InputTimeline {
    let mut plan = InputTimeline::new(sequence, enemy);
    plan.guard_automatic_ground_actions();
    plan
}
/// Per-actor memory of a native event that may already have been answered.
pub(crate) trait Tracked: Copy {
    /// Returns the native identifier of the observed object.
    fn id(&self) -> u32;
    fn status(&self) -> i32;
}
/// Positive status evidence that an actor left its remembered event.
pub(crate) fn forget_ended<T: Tracked, const N: usize>(
    tracks: &mut [Option<T>],
    known: &[Option<(u32, i32)>; N],
) {
    for track in tracks {
        if track.is_some_and(|t| {
            known
                .iter()
                .flatten()
                .any(|(id, status)| *id == t.id() && *status != t.status())
        }) {
            *track = None;
        }
    }
}
/// Missing samples are not evidence of a new event: keep selected memories of
/// actors absent from this poll in spare slots until a different status is seen.
pub(crate) fn retain_missing<T: Tracked>(
    tracks: &mut [Option<T>],
    old: impl IntoIterator<Item = T>,
    observed: impl Iterator<Item = (u32, i32)> + Clone,
    keep: impl Fn(&T) -> bool,
) {
    for previous in old.into_iter().filter(|p| keep(p)) {
        if tracks.iter().flatten().any(|t| t.id() == previous.id())
            || observed
                .clone()
                .any(|(id, status)| id == previous.id() && status != previous.status())
        {
            continue;
        }
        if let Some(empty) = tracks.iter_mut().find(|t| t.is_none()) {
            *empty = Some(previous);
        }
    }
}
/// Sets the upper bound for rules per mode.
/// Holds the MAX RULES PER MODE value.
pub const MAX_RULES_PER_MODE: usize = 8;
/// Sets the upper bound for rules.
/// Holds the MAX RULES value.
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
/// Runtime Smash data carried by `Candidate`.
#[derive(Clone, Copy)]
pub struct Candidate {
    pub slot: usize,
    pub index: usize,
    pub sequence: Sequence,
}
/// Runtime Smash data carried by `Resolved`.
pub struct Resolved {
    pub rules: Vec<Option<Candidate>>,
    pub len: usize,
    simple: Option<Box<[Option<Sequence>; 6]>>,
    simple_starts: [Option<SimpleStart>; 3],
    automatic_ground: [Option<(f32, f32)>; 6],
    automatic_up_special: u8,
}
impl Default for Resolved {
    /// Returns the default value for this type.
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
        self.simple
            .as_ref()
            .and_then(|s| s.get(index))
            .and_then(Option::as_ref)
    }
    /// Checks whether simple events.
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
        self.rules
            .try_reserve(1)
            .map_err(|_| "Not enough memory for assist rules")?;
        self.rules.push(Some(c));
        self.len += 1;
        Ok(())
    }
}
/// Available `Feedback` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feedback {
    #[default]
    /// `Watching` option in the `Feedback` Smash policy state.
    Watching,
    /// `State` option in the `Feedback` Smash policy state.
    State,
    /// `Range` option in the `Feedback` Smash policy state.
    Range,
    /// `Height` option in the `Feedback` Smash policy state.
    Height,
    /// `Side` option in the `Feedback` Smash policy state.
    Side,
    /// `Crossing` option in the `Feedback` Smash policy state.
    Crossing,
    /// `Invulnerable` option in the `Feedback` Smash policy state.
    Invulnerable,
    /// `Matched` option in the `Feedback` Smash policy state.
    Matched(
        /// Carries the index of the matched rule in `Feedback`.
        u8,
    ),
    /// `Cancelled` option in the `Feedback` Smash policy state.
    Cancelled,
    /// `MissingTarget` option in the `Feedback` Smash policy state.
    MissingTarget,
    /// `Finished` option in the `Feedback` Smash policy state.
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
/// Runtime Smash data carried by `Track`.
#[derive(Clone, Copy)]
struct Track {
    /// battle-object ID.
    id: u32,
    /// native fighter status.
    status: i32,
    /// native animation/motion ID.
    motion: u64,
    /// current native animation frame.
    frame: f32,
    used: bool,
}
impl Track {
    fn continues(&self, target: &Target) -> bool {
        crate::shared::timing::same_motion_event(
            (self.id, self.status, self.motion, self.frame),
            (target.id, target.status, target.motion, target.frame),
        )
    }
}
impl Tracked for Track {
    /// Returns the native identifier of the observed object.
    fn id(&self) -> u32 {
        self.id
    }
    fn status(&self) -> i32 {
        self.status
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
        Self {
            engine: None,
            output: ControllerOutput::NONE,
        }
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
            engine.attempted_up_special(tick, target);
            if delivered {
                engine.mapped_up_special(tick, target);
            }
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

/// Runtime Smash data carried by `Engine`.
#[derive(Default)]
pub struct Engine {
    tracks: [Option<Track>; crate::shared::observations::battle_objects::FIGHTER_CAPACITY],
    plan: Option<InputTimeline>,
    /// selected opponent/projectile target.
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
        if let Some(acquisition) = self.acquisition.as_mut().filter(|a| {
            a.generation == generation && a.pending == Some(tick)
        }) {
            acquisition.pending = None;
            acquisition.delivered |= delivered;
        }
    }

    /// A restored report never reached the original mapper. Discard its tape,
    /// but retain eligibility for a fresh response to this still-current event.
    pub fn abandon_delivery(&mut self, generation: u64, tick: i64) {
        if self.acquisition.is_some_and(|a| a.generation == generation && a.pending == Some(tick)) {
            self.suspend();
            self.acknowledge_delivery(generation, tick, false);
        }
    }

    fn observe_acquisition(&mut self, targets: &[Option<Target>; 8]) {
        let Some(mut acquisition) = self.acquisition else { return; };
        let current = targets.iter().flatten().find(|t| acquisition.event.continues(t)
            && t.rate.is_finite() && t.rate >= 0.
            && t.position.iter().all(|v| v.is_finite()));
        let Some(current) = current else {
            // A roster gap or replacement cannot reopen the old consumed event.
            self.acquisition = None;
            return;
        };
        acquisition.event.frame = current.frame;
        self.acquisition = Some(acquisition);
    }
    /// Observes the statuses.
    pub fn observe_statuses<const N: usize>(&mut self, known: &[Option<(u32, i32)>; N]) {
        forget_ended(&mut self.tracks, known);
        if self.acquisition.is_some_and(|a| known.iter().flatten()
            .any(|(id, status)| *id == a.event.id && *status != a.event.status)) {
            self.acquisition = None;
        }
    }
    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Checks whether an input owner has committed the action.
    pub fn committed(&self) -> bool {
        self.plan.is_some()
    }
    pub fn direct_up_b(&self) -> bool {
        self.up_b.armed() && self.plan.is_some()
    }
    pub fn up_b_delivery_started(&self) -> bool {
        self.direct_up_b() && self.up_b.started()
    }
    pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
        if self.direct_up_b() && self.target == Some(target) {
            self.up_b.attempted(tick);
        }
    }
    pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
        if self.direct_up_b() && self.target == Some(target) {
            self.up_b.mapped(tick);
        }
    }
    pub fn up_b_receipt_pending(&self) -> bool {
        self.direct_up_b() && self.up_b.receipt_pending()
    }
    pub fn awaiting_up_b(&self) -> bool {
        self.direct_up_b() && self.up_b.awaiting()
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        if self.direct_up_b() {
            self.up_b.tick(tick);
        }
    }
    /// Determines whether ground.
    pub fn needs_ground(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::needs_ground)
    }
    pub fn right_stick(&self) -> Option<[f32; 2]> {
        self.plan.as_ref().map(InputTimeline::right_stick)
    }
    pub fn walking(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::walking)
    }
    pub fn attack_hold(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::attack_hold)
    }
    /// Cancels the pending operation and clears its state.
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
        self.acquisition = acquisition.map(|mut a| { a.preempted = true; a });
    }
    /// Rebuild the per-slot event memory from this poll. A consumed event whose
    /// actor is missing stays consumed until a different status is observed.
    fn observe_events(
        &mut self,
        targets: &[Option<Target>; 8],
        tracked: impl Fn(&Target) -> bool,
    ) {
        let old = self.tracks;
        self.tracks = std::array::from_fn(|i| {
            let t = targets.get(i).copied().flatten().filter(|t| {
                tracked(t)
                    && t.frame.is_finite()
                    && t.frame >= 0.
                    && t.rate.is_finite()
                    && t.rate >= 0.
                    && t.position.iter().all(|v| v.is_finite())
            })?;
            let prev = old.iter().flatten().find(|p| p.continues(&t));
            Some(Track {
                id: t.id,
                status: t.status,
                motion: t.motion,
                frame: t.frame,
                used: prev.is_some_and(|p| p.used),
            })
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
