//! Input-only, bounded DI heuristic. No guaranteed KO/combo escape prediction.
//! Uses launch direction/speed, not guessed percentages or hardcoded stage edges.
//! DI/LSI reference: rubendal/SSBU-Calculator, js/formulas.js (DI and LSI).
use super::{is_new_hit, stick_engaged, LAUNCH_DI_FRAMES, MAX_DAMAGE_STOP_DI_FRAMES};
#[path = "auto_di/trajectory.rs"]
mod trajectory;
pub use trajectory::{choose_trajectory, BlastZone, Trajectory};
/// Available `Mode` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// `Adaptive` option in the `Mode` Smash policy state.
    Adaptive,
    #[default]
    /// `Survival` option in the `Mode` Smash policy state.
    Survival,
    /// `Escape` option in the `Mode` Smash policy state.
    Escape,
}
/// Runtime Smash data carried by `Settings`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Stores whether `Settings` is enabled.
    pub enabled: bool,
    pub mode: Mode,
    /// Legacy adaptive threshold, retained for existing config compatibility.
    pub survival_speed: f32,
}
impl Default for Settings {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            enabled: true,
            mode: Mode::Survival,
            survival_speed: 3.0,
        }
    }
}
/// Runtime Smash data carried by `Context`.
#[derive(Clone, Copy, Debug)]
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
    /// `TrajectorySurvival` option in the `Reason` Smash policy state.
    TrajectorySurvival,
    /// `SideSurvival` option in the `Reason` Smash policy state.
    SideSurvival,
    /// `VerticalSurvival` option in the `Reason` Smash policy state.
    VerticalSurvival,
    /// `ComboEscape` option in the `Reason` Smash policy state.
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
/// Runtime Smash data carried by `Decision`.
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
/// Gets choose if it is available.
pub fn choose(settings: Settings, c: Context) -> Option<Decision> {
    if !usable(settings, c.launch) || !c.outward.is_finite() {
        return None;
    }
    let speed = c.launch[0].hypot(c.launch[1]);
    let away = if c.outward.abs() > 0.5 {
        c.outward.signum()
    } else {
        0.0
    };
    // Launch speed alone cannot tell whether separating from an attacker is
    // safe near a blast zone. Legacy Adaptive now uses survival behavior too;
    // aggressive separation requires the explicit Escape setting.
    let escape = settings.mode == Mode::Escape;
    if escape && away == 0.0 {
        return None;
    }
    // For nearly vertical launches either horizontal direction may be equally
    // good. Without an attacker direction, abstain rather than guess a side.
    if !escape && c.launch[0].abs() < 0.01 && away == 0.0 {
        return None;
    }
    /// `D` is a configuration value used by the Smash runtime.
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    /// `STICKS` is a configuration value used by the Smash runtime.
    const STICKS: [[f32; 2]; 9] = [
        [0.0, 0.0],
        [-1.0, 0.0],
        [1.0, 0.0],
        [0.0, -1.0],
        [0.0, 1.0],
        [-D, -D],
        [D, -D],
        [-D, D],
        [D, D],
    ];
    let side = c.launch[0].abs() >= c.launch[1].abs();
    let axis = usize::from(!side);
    let mut best = [0.0; 2];
    let mut best_score = f32::NEG_INFINITY;
    for stick in STICKS {
        let result = predicted_launch(c.launch, stick);
        // Survival must not trade angle for a higher launch speed from LSI.
        if !escape
            && (result[0].hypot(result[1]) > speed + 0.00001
                || result[axis].abs() > c.launch[axis].abs() + 0.00001)
        {
            continue;
        }
        // Escape DI favors horizontal separation, not increasing upward speed.
        let score = if escape {
            result[0] * away - (result[1] - c.launch[1]).max(0.0) * 0.1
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

/// Runtime Smash data carried by `AutoDi`.
#[derive(Default)]
pub struct AutoDi {
    last: Option<(u32, u64)>,
    key: Option<([f32; 2], f32, Settings)>,
    decision: Option<Decision>,
    manual: bool,
    stage_key: Option<([f32; 2], f32, Settings, Trajectory)>,
    stage_decision: Option<Decision>,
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
    pub fn sample_exclusive(&mut self, settings: Settings, c: Context) -> Option<[f32; 2]> {
        self.manual = false;
        self.sample(settings, c, [0.; 2])
    }
    fn cached_trajectory_decision(
        &mut self,
        settings: Settings,
        c: Context,
        trajectory: Trajectory,
    ) -> Option<Decision> {
        let key = (c.launch, c.outward, settings, trajectory);
        if self.stage_key != Some(key) {
            self.stage_decision = choose_trajectory(settings, c, trajectory);
            self.stage_key = Some(key);
        }
        self.stage_decision
    }

    /// Re-evaluate when the observed launch or trajectory changes; repeated
    /// observations with identical facts reuse the decision through release.
    pub fn sample_exclusive_with_trajectory(
        &mut self,
        settings: Settings,
        c: Context,
        trajectory: Option<Trajectory>,
    ) -> Option<[f32; 2]> {
        self.sample_exclusive(settings, c);
        if !crate::config::AUTO_DAMAGE_STICK_ENABLED
            || !settings.enabled
            || !c.damage_stop
            || c.remaining > LAUNCH_DI_FRAMES
        {
            return None;
        }
        let Some(trajectory) = trajectory.filter(|t| t.valid()) else {
            *self = Self::default();
            return None;
        };
        self.decision = self.cached_trajectory_decision(settings, c, trajectory);
        self.decision.map(|d| d.stick)
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        settings: Settings,
        c: Context,
        physical: [f32; 2],
    ) -> Option<[f32; 2]> {
        if !crate::config::AUTO_DAMAGE_STICK_ENABLED
            || !settings.enabled
            || !c.damage_stop
            || c.remaining > MAX_DAMAGE_STOP_DI_FRAMES
            || !physical.iter().all(|v| v.is_finite())
        {
            *self = Self::default();
            return None;
        }
        if is_new_hit(self.last, c.object, c.remaining) {
            *self = Self::default();
        }
        // A direction already held when the hit connects is still the player's
        // input. Never require a release/re-flick before handing DI back.
        self.manual |= stick_engaged(physical);
        self.last = Some((c.object, c.remaining));
        if self.manual {
            return None;
        }
        let key = (c.launch, c.outward, settings);
        if self.key != Some(key) {
            self.decision = choose(settings, c);
            self.key = Some(key);
        }
        // Earlier hitstop belongs to SDI. Hold through the zero-count native
        // damage-stop release observation too: dropping the stick there can
        // erase DI immediately before native damage-vector correction.
        if c.remaining <= LAUNCH_DI_FRAMES {
            self.decision.map(|d| d.stick)
        } else {
            None
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/auto_di.rs"]
mod tests;
