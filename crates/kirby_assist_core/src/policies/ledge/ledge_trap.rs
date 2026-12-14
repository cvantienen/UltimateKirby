//! Shared ledge recognition and routing. The sole option catalog and every
//! fighter-specific input schedule live in startup-loaded sequences.txt.
//! No fighter recipe, move-start delay, hitbox window or retry engine lives here.
use crate::fighters::fighter_profiles::presets::PresetSlot;
pub use crate::shared::native_input::ASSIST_BUTTONS;
use crate::shared::native_input::MAPPER_L;
mod attempt {
    //! Read-only native-progress clock; no fighter timing, retries or wall-clock input scheduling.
    use super::{GameplayContext, Opponent};
    /// Type alias for the `Stamp` data used by this policy.
    type Stamp = (i32, u64, f32, f32);
    /// Runtime Smash data carried by `NativeAttempt`.
    #[derive(Default)]
    pub(crate) struct NativeAttempt {
        previous: Option<Stamp>,
        previous_enemy: Option<(u32, Stamp)>,
        enemy_was_fresh: bool,
        age: f32,
        pub expired: bool,
    }
    impl NativeAttempt {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                previous: None,
                previous_enemy: None,
                enemy_was_fresh: false,
                age: 0.,
                expired: false,
            }
        }

        /// Rebase a completed loop without discarding native actor stamps.
        pub fn consume(&mut self, frames: f32) {
            self.age -= frames;
        }
        pub fn elapsed(&self) -> f32 {
            self.age
        }
        /// Advances the pause.
        pub fn advance_pause(
            &mut self,
            ctx: GameplayContext,
            enemy: Option<Opponent>,
            timeout: u16,
        ) {
            if ctx.stopped {
                self.enemy_was_fresh = false;
                return;
            }
            if ctx.motion_kind == crate::shared::timing::NO_MOTION_KIND
                || !ctx.motion_frame.is_finite()
                || ctx.motion_frame < 0.0
                || !ctx.motion_rate.is_finite()
                || ctx.motion_rate < 0.0
            {
                self.expired = true;
                return;
            }
            let current = (
                ctx.status,
                ctx.motion_kind,
                ctx.motion_frame,
                ctx.motion_rate,
            );
            let own = progress(self.previous, current);
            let fresh = enemy
                .and_then(|e| {
                    e.motion
                        .map(|m| (e.id, (e.status, m.kind, m.frame, m.rate)))
                })
                .filter(|(_, m)| {
                    m.1 != 0 && m.2.is_finite() && m.2 >= 0.0 && m.3.is_finite() && m.3 > 0.0
                });
            let other = fresh
                .and_then(|(id, m)| {
                    self.previous_enemy
                        .filter(|(before, _)| *before == id)
                        .map(|(_, before)| progress(Some(before), m))
                })
                .unwrap_or(0.0);
            // Prefer our clock; never add the two actors' elapsed times. After a
            // missing opponent sample or hitstop, rebase instead of charging a gap.
            // Idle wait/shield/edge balancing may hold a pose at a positive rate;
            // only these known static states opt into opponent-clock fallback.
            let delta = if own > 0.0 {
                own
            } else if super::needs_opponent_clock(ctx.status, ctx.motion_rate)
                && self.enemy_was_fresh
            {
                other
            } else {
                0.0
            };
            self.previous = Some(current);
            if let Some(stamp) = fresh {
                self.previous_enemy = Some(stamp);
            }
            self.enemy_was_fresh = fresh.is_some();
            if !delta.is_finite() || !(0.0..=8.0).contains(&delta) {
                self.expired = true;
                return;
            }
            // Motion frames are f32; tiny division error must not turn an exact
            // one-frame wait into two. This is precision normalization, not delay.
            let nearest = delta.round();
            let delta = if (delta - nearest).abs() < 0.001 {
                nearest
            } else {
                delta
            };
            self.age += delta;
            let nearest = self.age.round();
            if (self.age - nearest).abs() < 0.001 {
                self.age = nearest;
            }
            self.expired |= self.age > f32::from(timeout);
        }
    }
    fn progress(previous: Option<Stamp>, current: Stamp) -> f32 {
        let Some(p) = previous else {
            return 0.0;
        };
        if p.3 == 0.0 && current.3 == 0.0 {
            return 0.0;
        }
        if p.0 != current.0 || p.1 != current.1 {
            return 1.0;
        }
        if current.2 < p.2 {
            return 1.0;
        } // One observed animation wrap.
        if current.2 == p.2 {
            return 0.0;
        }
        // Locomotion and special phases can change rate within one motion.
        // Dividing a new-rate update by the old rate can invent a missed frame.
        // Normalize only an exact single update; real gaps still abort.
        let advance = current.2 - p.2;
        if ((1..=8).contains(&current.0)
            || current.0 >= crate::fighters::native_states::status::SPECIAL_N)
            && !super::sequence_interrupted(current.0)
            && p.3 > 0.0
            && current.3 > 0.0
            && (p.3 - current.3).abs() > 0.0001
            && (advance - current.3).abs() <= 0.001 * current.3.max(1.0)
        {
            return 1.0;
        }
        let rate = if p.3 > 0.0 {
            p.3
        } else if current.3 > 0.0 {
            current.3
        } else {
            return 0.0;
        };
        (current.2 - p.2) / rate
    }

    #[cfg(test)]
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/unit/policy_ledge_trap_attempt.rs"
    ));
}
pub(crate) use attempt::NativeAttempt;
#[path = "ledge_trap/file_timeline.rs"]
mod file_timeline;
pub use file_timeline::Timeline as InputTimeline;
#[path = "ledge_trap/identity.rs"]
mod identity;
mod visits {
    //! Match-owned ledge memory, independent of temporary input owners and L releases.
    //! Only already-observed opponents are inspected; no roster/geometry queries.
    use super::{
        finite2, finite_opponent, is_hanging, is_ledge_option, AssistSettings, ControllerOutput,
        GameplayContext, LedgeTrap, Opponent,
    };
    use crate::policies::ledge_position::LedgeSpot;

    /// Runtime Smash data carried by `Visit`.
    #[derive(Clone, Copy)]
    struct Visit {
        /// battle-object ID.
        id: u32,
        last_status: i32,
        armed: bool,
        handled: bool,
    }
    /// Runtime Smash data carried by `LedgeVisits`.
    #[derive(Default)]
    pub struct LedgeVisits {
        owner: Option<(u32, i32)>,
        visits: [Option<Visit>; 8],
        replace: usize,
        ledge: Option<LedgeSpot>,
        visit_epoch: u64,
    }
    /// Runtime Smash data carried by `Observation`.
    #[derive(Clone, Copy)]
    struct Observation {
        new_visit: bool,
        allowed: bool,
    }
    impl LedgeVisits {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                owner: None,
                visits: [None; 8],
                replace: 0,
                ledge: None,
                visit_epoch: 0,
            }
        }
        /// Sets the owner.
        pub fn set_owner(&mut self, id: u32, kind: i32) {
            if self.owner != Some((id, kind)) {
                *self = Self::default();
                self.owner = Some((id, kind));
            }
        }
        /// Visits the epoch.
        pub fn visit_epoch(&self) -> u64 {
            self.visit_epoch
        }
        pub fn walking_ledge(&self) -> Option<LedgeSpot> {
            self.ledge
        }
        /// Records the time of the latest fighter observation.
        fn observe(&mut self, e: Opponent, own: [f32; 2]) -> Observation {
            let index = self
                .visits
                .iter()
                .position(|v| v.is_some_and(|v| v.id == e.id))
                .or_else(|| self.visits.iter().position(Option::is_none))
                .unwrap_or_else(|| {
                    let i = self.replace;
                    self.replace = (i + 1) % 8;
                    i
                });
            let old = self.visits[index].filter(|v| v.id == e.id);
            // A real new cliff state can also reveal a visit whose hang was missed.
            // A standing fighter's sticky previous_status is never a new visit.
            let new_visit = is_hanging(e.status) && old.is_none_or(|v| !is_hanging(v.last_status))
                || is_ledge_option(e.status)
                    && old.is_none_or(|v| {
                        !is_hanging(v.last_status) && !is_ledge_option(v.last_status)
                    });
            let mut visit = old.unwrap_or(Visit {
                id: e.id,
                last_status: e.status,
                armed: false,
                handled: false,
            });
            if new_visit {
                visit.armed = true;
                visit.handled = false;
                self.visit_epoch = self.visit_epoch.wrapping_add(1);
                // Keep the last real grabbed edge until a fresh cliff anchor is
                // available; a clock-only regrab observation supplies no new edge.
            } else if old.is_none()
                && is_hanging(e.previous_status)
                && e.situation == crate::fighters::native_states::situation::AIR
            {
                visit.armed = true; // First observation of an actual ledge release/drop.
            }
            if is_hanging(e.status) {
                if let Some(edge) = e.cliff_position.filter(|p| finite2(*p)) {
                    let previous = self
                        .ledge
                        .filter(|s| {
                            (s.edge[0] - edge[0]).abs() <= 2.0 && (s.edge[1] - edge[1]).abs() <= 2.0
                        })
                        .map(|s| s.inward);
                    let dx = own[0] - edge[0];
                    let inward = previous
                        .or_else(|| (dx.is_finite() && dx.abs() > 0.001).then_some(dx.signum()));
                    if let Some(inward) = inward {
                        self.ledge = Some(LedgeSpot { edge, inward });
                    }
                }
            }
            visit.last_status = e.status;
            let allowed = visit.armed && !visit.handled;
            self.visits[index] = Some(visit);
            Observation { new_visit, allowed }
        }
        fn claim(&mut self, id: u32) {
            if let Some(v) = self.visits.iter_mut().flatten().find(|v| v.id == id) {
                v.handled = true;
            }
        }
    }

    /// Preserve one response per visit even when this engine is recreated.
    /// Explicit editor previews remain independently repeatable.
    impl LedgeTrap {
        /// Samples the with visits.
        pub fn sample_with_visits(
            &mut self,
            visits: &mut LedgeVisits,
            settings: AssistSettings,
            tick: i64,
            ctx: GameplayContext,
            enemy: Option<Opponent>,
        ) -> ControllerOutput {
            if self.preview.is_some() {
                return self.sample(settings, tick, ctx, enemy);
            }
            let observed = enemy
                .filter(finite_opponent)
                .map(|e| (e, visits.observe(e, ctx.position)));
            if settings.enabled && ctx.held && ctx.gameplay {
                if let Some((e, visit)) = observed {
                    // A fresh grab or a landing ends a drop response, including a
                    // long shield hold. Other committed responses keep their inputs.
                    let drop_ended = self.file_timeline.is_some()
                        && self.slot
                            == Some(crate::fighters::fighter_profiles::presets::PresetSlot::Drop)
                        && self.target == Some(e.id)
                        && (visit.new_visit
                            || (e.situation == crate::fighters::native_states::situation::GROUND
                                && !is_ledge_option(e.status)));
                    if drop_ended
                        || (self.file_timeline.is_none()
                            && (visit.new_visit || self.complete && visit.allowed))
                    {
                        *self = Self { ..Self::default() };
                    }
                    let continuing = self.file_timeline.is_some() && self.target == Some(e.id);
                    if !continuing && !visit.allowed {
                        self.visit_consumed = true;
                        self.last_output = ControllerOutput::default();
                        return self.last_output;
                    }
                }
            }
            let out = self.sample(settings, tick, ctx, enemy);
            if let Some((e, _)) = observed {
                if self.target == Some(e.id) && self.slot.is_some() {
                    visits.claim(e.id);
                }
            }
            out
        }
    }

    #[cfg(test)]
    mod tests {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/unit/policy_ledge_trap_visits.rs"
        ));
    }

    #[cfg(test)]
    mod preview_tests {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/unit/policy_ledge_trap_previews.rs"
        ));
    }
}
use crate::config::settings::AssistSettings;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;
pub use identity::ResponseImplementation;
pub use visits::LedgeVisits;

/// `DPAD_DOWN` is a configuration value used by the Smash runtime.
pub const DPAD_DOWN: u32 = crate::shared::native_input::MAPPER_DPAD_DOWN;
/// `LEDGE_TRIGGER` is a configuration value used by the Smash runtime.
pub const LEDGE_TRIGGER: u32 = MAPPER_L;
/// `CLIFF_CATCH_MOVE` is a configuration value used by the Smash runtime.
pub const CLIFF_CATCH_MOVE: i32 = crate::fighters::native_states::status::CLIFF_CATCH_MOVE;
/// `CLIFF_WAIT` is a configuration value used by the Smash runtime.
pub const CLIFF_WAIT: i32 = crate::fighters::native_states::status::CLIFF_WAIT;
/// `CLIFF_ATTACK` is a configuration value used by the Smash runtime.
pub const CLIFF_ATTACK: i32 = crate::fighters::native_states::status::CLIFF_ATTACK;
/// `CLIFF_CLIMB` is a configuration value used by the Smash runtime.
pub const CLIFF_CLIMB: i32 = crate::fighters::native_states::status::CLIFF_CLIMB;
/// `CLIFF_ESCAPE` is a configuration value used by the Smash runtime.
pub const CLIFF_ESCAPE: i32 = crate::fighters::native_states::status::CLIFF_ESCAPE;
/// `CLIFF_JUMP1` is a configuration value used by the Smash runtime.
pub const CLIFF_JUMP1: i32 = crate::fighters::native_states::status::CLIFF_JUMP1;
/// `CLIFF_JUMP3` is a configuration value used by the Smash runtime.
pub const CLIFF_JUMP3: i32 = crate::fighters::native_states::status::CLIFF_JUMP3;
/// Idle wait, held shield and edge balancing can hold a pose at a positive rate.
/// Keep a read-only clock sample of the locked opponent in those states too.
pub fn needs_opponent_clock(status: i32, motion_rate: f32) -> bool {
    motion_rate == 0.0
        || matches!(
            status,
            crate::fighters::native_states::status::WAIT
                | crate::fighters::native_states::GUARD_ON
                | crate::fighters::native_states::GUARD
                | crate::fighters::native_states::status::OTTOTTO
                | crate::fighters::native_states::status::OTTOTTO_WAIT
        )
}
/// Exclusive literal-sequence ownership; pause/menu remain available.
pub const SEQUENCE_BUTTONS: u32 = ASSIST_BUTTONS
    | crate::shared::native_input::MAPPER_DPAD_BUTTONS
    | crate::manual_controls::LEFT_STICK_DIRECTIONS;
/// Native incapacitation ends an input tape. Keep ordinary get-up, attack,
/// shield, dodge and special recovery distinct from knockdown/damage.
/// Verified against pinned skyline-smash d2ca90d9, src/lua_const.rs:
/// CAPTURE_PULLED..DAMAGE_FALL, DOWN..DOWN_WAIT_CONTINUE, DOWN_DAMAGE/REFLECT_LR
/// and DAMAGE_FLY_REFLECT_JUMP_BOARD. THROW (0x40) is our attack, THROWN (0x46) is the victim.
pub use crate::fighters::native_states::sequence_interrupted;
/// Checks whether hanging.
fn is_hanging(status: i32) -> bool {
    (CLIFF_CATCH_MOVE..=CLIFF_WAIT).contains(&status)
}
/// Any native ledge state: the hang plus every option taken from it.
fn is_ledge_status(status: i32) -> bool {
    is_hanging(status) || is_ledge_option(status)
}
/// A get-up, roll, ledge attack or ledge jump.
fn is_ledge_option(status: i32) -> bool {
    option_slot(status).is_some()
}
/// Both axes of a copied native position/velocity are usable.
pub(crate) fn finite2(p: [f32; 2]) -> bool {
    p[0].is_finite() && p[1].is_finite()
}
/// Checks whether finite opponent.
fn finite_opponent(e: &Opponent) -> bool {
    finite2(e.position) && finite2(e.velocity)
}
/// Our own native sample is finite with a real left/right facing.
fn usable_context(ctx: GameplayContext) -> bool {
    finite2(ctx.position)
        && finite2(ctx.velocity)
        && ctx.facing.is_finite()
        && ctx.facing.abs() >= 0.5
}
/// The ledge option slot whose input recipe answers this native status.
fn option_slot(status: i32) -> Option<PresetSlot> {
    match status {
        CLIFF_CLIMB => Some(PresetSlot::Neutral),
        CLIFF_ESCAPE => Some(PresetSlot::Roll),
        CLIFF_ATTACK => Some(PresetSlot::Attack),
        CLIFF_JUMP1..=CLIFF_JUMP3 => Some(PresetSlot::Jump),
        _ => None,
    }
}
/// The response slot for a nonhanging opponent: a ledge option it is taking
/// (or just took, as its sticky previous status shows), or a drop from the hang.
fn response_slot(enemy: Opponent, from_hang: bool) -> Option<PresetSlot> {
    // A fresh grab can still carry the previous visit's option status.
    if is_hanging(enemy.status) {
        return None;
    }
    option_slot(enemy.status)
        .or_else(|| option_slot(enemy.previous_status))
        .or_else(|| {
            (enemy.situation == crate::fighters::native_states::situation::AIR
                && from_hang
                && !is_hanging(enemy.status)
                && !matches!(
                    enemy.status,
                    crate::fighters::native_states::THROW
                        ..=crate::fighters::native_states::status::DAMAGE_FALL
                            | crate::fighters::native_states::status::DEAD
                            | crate::fighters::native_states::status::REBIRTH
                ))
            .then_some(PresetSlot::Drop)
        })
}

/// Acquisition can use the actual cliff anchor instead of a hanging fighter's
/// much lower root. Tracked opponents get a separate, bounded follow-up box.
pub fn in_tracking_range(
    settings: AssistSettings,
    position: [f32; 2],
    enemy: Opponent,
    tracked: bool,
) -> bool {
    if settings.distance_agnostic {
        return finite2(position) && finite2(enemy.position);
    }
    let reference = if !tracked && is_hanging(enemy.status) {
        enemy.cliff_position.unwrap_or(enemy.position)
    } else {
        enemy.position
    };
    let dx = reference[0] - position[0];
    let dy = reference[1] - position[1];
    let limits = if tracked {
        [settings.follow_range, settings.follow_vertical_range]
    } else {
        [settings.horizontal_range, settings.vertical_range]
    };
    dx.is_finite() && dy.is_finite() && dx.abs() <= limits[0] && dy.abs() <= limits[1]
}

/// Owns optional ledge playback and its current proposal; visit and positioning state remain independent.
#[derive(Default)]
pub struct Runtime {
    policy: Option<LedgeTrap>,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: None,
            output: ControllerOutput::NONE,
        }
    }
    pub fn policy(&self) -> Option<&LedgeTrap> {
        self.policy.as_ref()
    }
    pub fn acquire_policy(&mut self) -> &mut LedgeTrap {
        self.policy.get_or_insert_with(Default::default)
    }
    pub fn output(&self) -> ControllerOutput {
        self.output
    }
    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }
    pub fn discard_policy(&mut self) {
        self.policy = None;
    }
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    pub fn evaluate(&mut self, sample: impl FnOnce(&mut LedgeTrap) -> ControllerOutput) {
        self.output = sample(self.policy.get_or_insert_with(Default::default));
    }
    pub fn override_positioning(&mut self, output: ControllerOutput) {
        if output.owned != 0 {
            self.output = output;
        }
    }
    pub fn preview(&mut self, slot: PresetSlot) {
        let mut policy = LedgeTrap::default();
        policy.request_preview(slot);
        self.policy = Some(policy);
    }
}

/// Runtime Smash data carried by `LedgeTrap`.
#[derive(Default)]
pub struct LedgeTrap {
    /// selected opponent/projectile target.
    target: Option<u32>,
    preview: Option<PresetSlot>,
    slot: Option<PresetSlot>,
    anchor: Option<[f32; 2]>,
    inward: f32,
    last_status: i32,
    observed_velocity: [f32; 2],
    file_timeline: Option<file_timeline::Timeline>,
    complete: bool,
    completion_reason: Option<&'static str>,
    visit_consumed: bool,
    last_output: ControllerOutput,
    last_tick: Option<i64>,
}
impl LedgeTrap {
    /// Arm a one-shot input preview; never synthesize opponent status or game state.
    pub fn request_preview(&mut self, slot: PresetSlot) {
        *self = Self {
            preview: Some(slot),
            ..Self::default()
        };
    }
    pub fn preview_active(&self) -> bool {
        self.preview.is_some() && !self.complete
    }
    pub fn manual_after_response(&self) -> bool {
        self.complete
    }
    pub fn file_timeline_active(&self) -> bool {
        self.file_timeline.is_some()
    }
    pub fn file_needs_ground(&self) -> bool {
        self.file_timeline
            .as_ref()
            .is_some_and(|t| t.needs_ground())
    }
    pub fn file_inputs_only(&self) -> bool {
        self.file_timeline.as_ref().is_some_and(|t| t.inputs_only())
    }
    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    fn engaged(&self) -> bool {
        self.preview.is_some() || self.target.is_some() || self.file_timeline.is_some()
    }
    /// Determines whether response observation.
    pub fn needs_response_observation(&self) -> bool {
        !self.complete && self.engaged()
    }
    pub fn observation_target(&self) -> Option<u32> {
        self.target.filter(|_| self.needs_response_observation())
    }
    pub fn reserves_response(&self, enemy: Option<Opponent>) -> bool {
        !self.visit_consumed
            && !self.complete
            && (self.engaged()
                || enemy
                    .is_some_and(|e| is_ledge_status(e.status) || is_hanging(e.previous_status)))
    }
    pub fn committed_input_pending(&self) -> bool {
        self.file_timeline_active()
    }
    /// The selected walking step owns this analog input, not a movement/physics override.
    pub fn requested_walk_stick(&self) -> Option<[f32; 2]> {
        self.file_timeline
            .as_ref()
            .filter(|t| t.walking())
            .and(self.last_output.stick)
    }
    pub fn requests_attack_hold(&self) -> bool {
        self.file_timeline.as_ref().is_some_and(|t| t.attack_hold())
    }
    pub fn requested_right_stick(&self) -> Option<[f32; 2]> {
        self.file_timeline.as_ref().map(|t| t.right_stick())
    }
    pub fn owns_jump_state(&self, status: i32) -> bool {
        self.file_timeline_active() && !sequence_interrupted(status)
    }
    pub fn prepare_stance(&mut self, anchor: [f32; 2], inward: f32) {
        if finite2(anchor) && inward.is_finite() {
            self.anchor = Some(anchor);
            self.inward = inward.signum();
        }
    }
    pub fn owns_roll_navigation(&self) -> bool {
        self.file_timeline_active() && self.slot == Some(PresetSlot::Roll)
    }
    pub fn observed_target_velocity(&self) -> [f32; 2] {
        self.observed_velocity
    }
    pub fn action_name(&self) -> &'static str {
        if self.visit_consumed {
            "await_new_ledge_visit"
        } else if self.complete {
            match self.completion_reason {
                Some("completed") | None => "file_complete",
                Some(reason) => reason,
            }
        } else if self.file_timeline.is_some() {
            "file_timeline"
        } else if self.target.is_some() {
            "watch_ledge"
        } else {
            "unarmed"
        }
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        settings: AssistSettings,
        tick: i64,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        if !settings.enabled
            || !ctx.held
            || !ctx.gameplay
            || self.last_tick.is_some_and(|last| tick < last)
        {
            *self = Self { ..Self::default() };
            return ControllerOutput::default();
        }
        self.last_tick = Some(tick);
        if self.complete {
            return ControllerOutput::default();
        }
        if !usable_context(ctx) {
            return self.end_visit();
        }
        if self.file_timeline.is_some() {
            return self.continue_timeline(settings, ctx, enemy);
        }
        if let Some(slot) = self.preview {
            return self.sample_preview(settings, ctx, enemy, slot);
        }
        let Some(enemy) = enemy.filter(finite_opponent) else {
            self.target = None;
            return ControllerOutput::default();
        };
        if !in_tracking_range(settings, ctx.position, enemy, self.target == Some(enemy.id)) {
            self.target = None;
            return ControllerOutput::default();
        }
        let hang = is_hanging(enemy.status);
        let from_hang = self.target == Some(enemy.id) && is_hanging(self.last_status)
            || is_hanging(enemy.previous_status);
        let slot = response_slot(enemy, from_hang);
        if hang || slot.is_some() {
            self.target = Some(enemy.id);
            self.observed_velocity = enemy.velocity;
            if let Some(anchor) = enemy.cliff_position.filter(|p| finite2(*p)) {
                self.anchor = Some(anchor);
                if (ctx.position[0] - anchor[0]).abs() > 0.5 {
                    self.inward = (ctx.position[0] - anchor[0]).signum();
                }
            }
        }
        self.last_status = enemy.status;
        let Some(slot) = slot else {
            return ControllerOutput::default();
        };
        self.slot = Some(slot);
        self.start_timeline(settings, ctx, slot, enemy)
    }
    /// Editor preview: answer the one observed opponent with the chosen slot,
    /// whatever its native status.
    fn sample_preview(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
        slot: PresetSlot,
    ) -> ControllerOutput {
        let Some(enemy) = enemy.filter(finite_opponent) else {
            return self.end_visit();
        };
        self.target = Some(enemy.id);
        self.slot = Some(slot);
        self.anchor = enemy.cliff_position.filter(|p| finite2(*p));
        if let Some(anchor) = self.anchor {
            self.inward = (ctx.position[0] - anchor[0]).signum();
        }
        self.start_timeline(settings, ctx, slot, enemy)
    }
    /// Starts the timeline.
    fn start_timeline(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        slot: PresetSlot,
        enemy: Opponent,
    ) -> ControllerOutput {
        // No file recipe means no response. There is no compiled fighter fallback.
        // An explicitly empty row is a completed no-response choice; it must
        // not reserve other input helpers for the rest of this visit.
        let Some(sequence) = settings.sequence_overrides[slot as usize] else {
            self.completion_reason = Some("missing_sequence");
            return self.end_visit();
        };
        let timeline = file_timeline::Timeline::new(sequence, enemy);
        self.file_timeline = Some(timeline);
        self.continue_timeline(settings, ctx, Some(enemy))
    }
    /// Complete this visit without a response (or after an unusable observation).
    fn end_visit(&mut self) -> ControllerOutput {
        self.file_timeline = None;
        self.complete = true;
        self.last_output = ControllerOutput::default();
        self.last_output
    }
    fn continue_timeline(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        let timeline = self.file_timeline.as_mut().expect("active timeline");
        let out = timeline.sample(settings, ctx, enemy, self.anchor, self.inward);
        if timeline.finished() {
            self.completion_reason = timeline.completion_reason();
            self.file_timeline = None;
            self.complete = true;
        }
        self.last_output = out;
        out
    }
}
#[cfg(test)]
#[path = "../../../tests/unit/ledge_trap.rs"]
mod tests;
