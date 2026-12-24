//! Input-only, bounded DI heuristic. No guaranteed KO/combo escape prediction.
//! Uses launch direction/speed, not guessed percentages or hardcoded stage edges.
//! DI/LSI reference: rubendal/SSBU-Calculator, js/formulas.js (DI and LSI).
use super::{is_new_hit, stick_engaged, LAUNCH_DI_FRAMES, MAX_DAMAGE_STOP_DI_FRAMES};
mod trajectory {
    //! Bounded, collision-free survival forecast. This scores controller inputs;
    //! stage collision, recovery options and the game's KO decision remain native.
    use super::{predicted_launch, Context, Decision, Mode, Reason, Settings};

    #[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    pub struct BlastZone {
        pub left: f32,
        pub right: f32,
        pub bottom: f32,
        pub top: f32,
    }
    impl BlastZone {
        pub fn contains(self, p: [f32; 2]) -> bool {
            [self.left, self.right, self.bottom, self.top, p[0], p[1]].iter().all(|v| v.is_finite())
                && self.left < p[0]
                && p[0] < self.right
                && self.bottom < p[1]
                && p[1] < self.top
        }
        /// Read the actual death rectangle through GroundUtility::check_dead_area.
        /// Pinned native result enum: NONE=-1, UP=0, DOWN=1, LEFT=2, RIGHT=3.
        /// Each axis is bracketed independently from a verified interior point.
        /// Unknown/nonrectangular results fail closed instead of inventing a stage.
        pub fn observe(p: [f32; 2], mut query: impl FnMut([f32; 2]) -> i32) -> Option<Self> {
            if !p.iter().all(|v| v.is_finite() && v.abs() < 8192.) || query(p) != -1 {
                return None;
            }
            let mut edges = [0.; 4];
            for (slot, (axis, sign, outside)) in
                [(0, -1., 2), (0, 1., 3), (1, -1., 1), (1, 1., 0)].into_iter().enumerate()
            {
                let at = |distance: f32| {
                    let mut point = p;
                    point[axis] += sign * distance;
                    point
                };
                let (mut low, mut high) = (0., 64.);
                loop {
                    match query(at(high)) {
                        -1 if high < 8192. => {
                            low = high;
                            high *= 2.;
                        }
                        result if result == outside => break,
                        _ => return None,
                    }
                }
                while high - low > 0.25 {
                    let mid = (low + high) * 0.5;
                    match query(at(mid)) {
                        -1 => low = mid,
                        result if result == outside => high = mid,
                        _ => return None,
                    }
                }
                // Use the interior side of the bracket (at most 0.25 units inset).
                edges[slot] = at(low)[axis];
            }
            let bounds = Self { left: edges[0], right: edges[1], bottom: edges[2], top: edges[3] };
            bounds.contains(p).then_some(bounds)
        }
        pub fn margin(self, p: [f32; 2]) -> f32 {
            (p[0] - self.left).min(self.right - p[0]).min(p[1] - self.bottom).min(self.top - p[1])
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    pub struct Trajectory {
        /// world-space position.
        pub position: [f32; 2],
        pub blast: BlastZone,
        pub hitstun: f32,
        pub gravity: f32,
        pub fall_speed: f32,
    }
    impl Trajectory {
        pub fn valid(self) -> bool {
            self.blast.contains(self.position)
                && (1.0..=240.0).contains(&self.hitstun)
                && (0.001..=1.0).contains(&self.gravity)
                && (0.1..=10.0).contains(&self.fall_speed)
        }
        /// Larger is safer. Surviving the forecast outranks delaying a predicted KO;
        /// among survivors prefer clearance throughout flight, including corners.
        /// Uses Ultimate's 0.051 launch-speed decay and native fighter gravity.
        pub fn score(self, launch: [f32; 2]) -> f32 {
            let initial_speed = launch[0].hypot(launch[1]);
            if !self.valid()
                || !launch.iter().all(|v| v.is_finite())
                || !initial_speed.is_finite()
                || initial_speed < 0.00001
            {
                return f32::NEG_INFINITY;
            }
            let direction = [launch[0] / initial_speed, launch[1] / initial_speed];
            let mut p = self.position;
            let mut fall = 0.0_f32;
            let mut margin = f32::INFINITY;
            let frames = self.hitstun.ceil() as usize;
            for frame in 0..frames {
                let speed = (initial_speed - 0.051 * frame as f32).max(0.);
                let velocity = [direction[0] * speed, direction[1] * speed];
                let previous = p;
                p[0] += velocity[0];
                p[1] += velocity[1] - fall;
                fall = (fall + self.gravity).min(self.fall_speed);
                // Upper blast crossings need sufficient remaining vertical launch
                // speed; do not treat merely drifting above it as an immediate KO.
                let upward = velocity[1] >= 2.4;
                let clearances = |q: [f32; 2]| {
                    [
                        q[0] - self.blast.left,
                        self.blast.right - q[0],
                        q[1] - self.blast.bottom,
                        if upward { self.blast.top - q[1] } else { f32::INFINITY },
                    ]
                };
                let after = clearances(p);
                let clearance = after.into_iter().fold(f32::INFINITY, f32::min);
                margin = margin.min(clearance);
                if clearance <= 0. {
                    let fraction = clearances(previous)
                        .into_iter()
                        .zip(after)
                        .filter(|(before, after)| *after <= 0. && before.is_finite())
                        .fold(1.0_f32, |fraction, (before, after)| {
                            fraction.min((before / (before - after)).clamp(0., 1.))
                        });
                    return frame as f32 + fraction;
                }
            }
            1000. + margin.clamp(0., 1000.)
        }
    }

    /// Select a launch direction using the observed blast-zone clearance.
    pub fn choose_trajectory(settings: Settings, context: Context, trajectory: Trajectory) -> Option<Decision> {
        if !trajectory.valid() {
            return None;
        }
        if settings.mode == Mode::Escape {
            let escape = super::choose(settings, context)?;
            let projected = trajectory.score(predicted_launch(context.launch, escape.stick));
            // Never select separation into a predicted KO or spend the last
            // eight units of clearance when neutral has more room.
            if projected >= trajectory.score(context.launch).min(1008.) && projected >= 1000. {
                return Some(escape);
            }
        }
        if !super::usable(settings, context.launch) {
            return None;
        }
        let mut best = [0.; 2];
        let mut score = trajectory.score(context.launch);
        let toward_center = |v: [f32; 2]| {
            let b = trajectory.blast;
            v[0] * ((b.left + b.right) * 0.5 - trajectory.position[0]) / (b.right - b.left)
                + v[1] * ((b.bottom + b.top) * 0.5 - trajectory.position[1]) / (b.top - b.bottom)
        };
        let mut tie = toward_center(context.launch);
        // Include neutral, full circle, and exact perpendicular directions rather
        // than quantizing survival choices to eight controller directions.
        let perpendicular = context.launch[0].atan2(-context.launch[1]);
        for i in 0..66 {
            let angle = if i < 64 {
                i as f32 * std::f32::consts::TAU / 64.
            } else {
                perpendicular + (i - 64) as f32 * std::f32::consts::PI
            };
            let (y, x) = angle.sin_cos();
            let stick = [x, y];
            let result = predicted_launch(context.launch, stick);
            let candidate = trajectory.score(result);
            let candidate_tie = toward_center(result);
            if candidate > score + 0.0001
                || (candidate - score).abs() <= 0.0001 && candidate_tie > tie + 0.0001
            {
                score = candidate;
                best = stick;
                tie = candidate_tie;
            }
        }
        Some(Decision { stick: best, reason: Reason::TrajectorySurvival })
    }
}
pub use trajectory::{choose_trajectory, BlastZone, Trajectory};
/// Available `Mode` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Adaptive,
    #[default]
    Survival,
    Escape,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub enabled: bool,
    pub mode: Mode,
    /// Legacy adaptive threshold, retained for existing config compatibility.
    pub survival_speed: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self { enabled: true, mode: Mode::Survival, survival_speed: 3.0 }
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Context {
    pub object: u32,
    pub damage_stop: bool,
    pub remaining: u64,
    /// Native reserved damage velocity, before applying launch DI.
    pub launch: [f32; 2],
    /// Away from attributed attacker/sole opponent; zero means unknown.
    pub outward: f32,
}
/// Available `Reason` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    TrajectorySurvival,
    SideSurvival,
    VerticalSurvival,
    ComboEscape,
}
impl Reason {
    /// Returns the display label for the value.
    pub fn label(self) -> &'static str {
        match self {
            Self::TrajectorySurvival => "maximize predicted blast-zone clearance",
            Self::SideSurvival => "reduce sideways launch (survival heuristic)",
            Self::VerticalSurvival => "flatten vertical launch (survival heuristic)",
            Self::ComboEscape => "increase separation from the attributed attacker",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decision {
    pub stick: [f32; 2],
    pub reason: Reason,
}

// A small analytic approximation, not a trajectory/collision simulator. Do not
// infer blast-zone safety, recovery ability, throws or guaranteed true combos.
/// Gets the predicted launch result.
pub fn predicted_launch(v: [f32; 2], s: [f32; 2]) -> [f32; 2] {
    let speed = v[0].hypot(v[1]);
    if !v.iter().chain(s.iter()).all(|v| v.is_finite()) || speed < 0.00001 {
        return v;
    }
    let s = s.map(|v| {
        // Match the live signed-byte packet and Ultimate's DI sensitivity.
        let raw = crate::shared::native_input::mapped_stick_axis(v) as f32;
        if raw.abs() < 24. {
            0.
        } else {
            (raw / 120.).clamp(-1., 1.)
        }
    });
    let mut angle = v[1].atan2(v[0]);
    if v[1].abs().atan2(v[0].abs()) >= 0.17 {
        angle += 0.17 * ((s[1] * v[0] - s[0] * v[1]) / speed).clamp(-1., 1.);
    }
    let degrees = angle.to_degrees().rem_euclid(360.0);
    let vertical = degrees > 65.0 && degrees < 115.0 || degrees > 245.0 && degrees < 295.0;
    let lsi = if vertical {
        1.0
    } else if s[1] >= 0.0 {
        1.0 + 0.095 * s[1]
    } else {
        1.0 + 0.08 * s[1]
    };
    let (sin, cos) = angle.sin_cos();
    [speed * cos * lsi, speed * sin * lsi]
}
/// Settings and launch vector that either DI heuristic may act on.
fn usable(settings: Settings, launch: [f32; 2]) -> bool {
    settings.enabled
        && launch.iter().all(|v| v.is_finite())
        && (0.05..=30.0).contains(&launch[0].hypot(launch[1]))
        && settings.survival_speed.is_finite()
        && (0.1..=30.0).contains(&settings.survival_speed)
}
/// Choose a direction from launch and attacker information alone.
pub fn choose(settings: Settings, context: Context) -> Option<Decision> {
    if !usable(settings, context.launch) || !context.outward.is_finite() {
        return None;
    }
    let speed = context.launch[0].hypot(context.launch[1]);
    let away = if context.outward.abs() > 0.5 { context.outward.signum() } else { 0.0 };
    // Launch speed alone cannot tell whether separating from an attacker is
    // safe near a blast zone. Legacy Adaptive now uses survival behavior too;
    // aggressive separation requires the explicit Escape setting.
    let escape = settings.mode == Mode::Escape;
    if escape && away == 0.0 {
        return None;
    }
    // For nearly vertical launches either horizontal direction may be equally
    // good. Without an attacker direction, abstain rather than guess a side.
    if !escape && context.launch[0].abs() < 0.01 && away == 0.0 {
        return None;
    }
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const STICKS: [[f32; 2]; 9] =
        [[0.0, 0.0], [-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0], [-D, -D], [D, -D], [-D, D], [D, D]];
    let side = context.launch[0].abs() >= context.launch[1].abs();
    let axis = usize::from(!side);
    let mut best = [0.0; 2];
    let mut best_score = f32::NEG_INFINITY;
    for stick in STICKS {
        let result = predicted_launch(context.launch, stick);
        // Survival must not trade angle for a higher launch speed from LSI.
        if !escape
            && (result[0].hypot(result[1]) > speed + 0.00001
                || result[axis].abs() > context.launch[axis].abs() + 0.00001)
        {
            continue;
        }
        // Escape DI favors horizontal separation, not increasing upward speed.
        let score = if escape {
            result[0] * away - (result[1] - context.launch[1]).max(0.0) * 0.1
        } else if side {
            -result[0].abs()
        } else {
            -result[1].abs()
        };
        let score = score + stick[0] * away * 0.0001;
        if score > best_score {
            best_score = score;
            best = stick;
        }
    }
    Some(Decision {
        stick: best,
        reason: if escape {
            Reason::ComboEscape
        } else if side {
            Reason::SideSurvival
        } else {
            Reason::VerticalSurvival
        },
    })
}

#[derive(Clone, Copy, PartialEq)]
struct LaunchKey {
    launch: [f32; 2],
    outward: f32,
    settings: Settings,
}

impl LaunchKey {
    fn new(context: Context, settings: Settings) -> Self {
        Self { launch: context.launch, outward: context.outward, settings }
    }
}

#[derive(Default)]
pub struct AutoDi {
    last: Option<(u32, u64)>,
    fallback_key: Option<LaunchKey>,
    decision: Option<Decision>,
    manual: bool,
    trajectory_cache: Option<(LaunchKey, Trajectory, Option<Decision>)>,
}
impl AutoDi {
    pub fn manual_override(&self) -> bool {
        self.manual
    }
    pub fn decision(&self) -> Option<Decision> {
        self.decision
    }
    /// An automated damage response owns its stick through the launch phase.
    /// Physical intent is handled by the shared owner, never by a second veto.
    pub fn sample_exclusive(&mut self, settings: Settings, context: Context) -> Option<[f32; 2]> {
        self.manual = false;
        self.sample(settings, context, [0.; 2])
    }
    fn cached_trajectory_decision(
        &mut self,
        settings: Settings,
        context: Context,
        trajectory: Trajectory,
    ) -> Option<Decision> {
        let key = LaunchKey::new(context, settings);
        if let Some((cached_key, stage, decision)) = self.trajectory_cache {
            if key == cached_key && trajectory == stage {
                return decision;
            }
        }
        let decision = choose_trajectory(settings, context, trajectory);
        self.trajectory_cache = Some((key, trajectory, decision));
        decision
    }

    fn observe_hit(&mut self, context: Context) {
        if is_new_hit(self.last, context.object, context.remaining) {
            *self = Self::default();
        }
        self.last = Some((context.object, context.remaining));
    }

    /// Re-evaluate when the observed launch or trajectory changes; repeated
    /// observations with identical facts reuse the decision through release.
    pub fn sample_exclusive_with_trajectory(
        &mut self,
        settings: Settings,
        context: Context,
        trajectory: Option<Trajectory>,
    ) -> Option<[f32; 2]> {
        self.sample_launch(settings, context, trajectory, 0.)
    }

    /// Use the same hitstop boundary as SDI. Skip the fallback direction
    /// search when the live response requires a validated trajectory.
    pub fn sample_launch(
        &mut self,
        settings: Settings,
        context: Context,
        trajectory: Option<Trajectory>,
        input_delay: f32,
    ) -> Option<[f32; 2]> {
        if !settings.enabled || !context.damage_stop
            || super::launch_di_window(input_delay).is_none_or(|window| context.remaining > window)
        {
            *self = Self::default();
            return None;
        }
        let Some(trajectory) = trajectory.filter(|t| t.valid()) else {
            *self = Self::default();
            return None;
        };
        self.observe_hit(context);
        self.manual = false;
        self.fallback_key = None;
        self.decision = self.cached_trajectory_decision(settings, context, trajectory);
        self.decision.map(|d| d.stick)
    }
    pub fn sample(&mut self, settings: Settings, context: Context, physical: [f32; 2]) -> Option<[f32; 2]> {
        if !settings.enabled
            || !context.damage_stop
            || context.remaining > MAX_DAMAGE_STOP_DI_FRAMES
            || !physical.iter().all(|v| v.is_finite())
        {
            *self = Self::default();
            return None;
        }
        self.observe_hit(context);
        // A direction already held when the hit connects is still the player's
        // input. Never require a release/re-flick before handing DI back.
        self.manual |= stick_engaged(physical);
        if self.manual {
            return None;
        }
        let key = LaunchKey::new(context, settings);
        if self.fallback_key != Some(key) {
            self.decision = choose(settings, context);
            self.fallback_key = Some(key);
        }
        // Earlier hitstop belongs to SDI. Hold through the zero-count native
        // damage-stop release observation too: dropping the stick there can
        // erase DI immediately before native damage-vector correction.
        if context.remaining <= LAUNCH_DI_FRAMES {
            self.decision.map(|d| d.stick)
        } else {
            None
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/auto_di.rs"]
mod tests;
