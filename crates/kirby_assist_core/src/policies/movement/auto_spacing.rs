//! Held, input-only spacing. Distances are root-based estimates, not hitbox edits.
use crate::fighters::native_states::situation;
use crate::fighters::native_states::status;
use crate::shared::native_input::GAMEPLAY_BUTTONS;
use crate::shared::native_input::MAPPER_A;
use crate::shared::native_input::SEQUENCE_JUMP_BUTTONS;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub minimum_distance: f32,
    /// Selects verified startup data; missing or ambiguous moves remain position-only.
    pub fighter_kind: i32,
    pub engagement_range: f32,
    pub engagement_height: f32,
    /// Approach caps are independent of post-attack retreat strength.
    pub ground_approach_stick: f32,
    pub air_approach_stick: f32,
    /// Horizontal automatic-retreat stick caps; attack selection remains uncapped.
    pub ground_retreat_stick: f32,
    pub air_retreat_stick: f32,
    pub ground_speed: f32,
    pub air_speed: f32,
    pub escape_frames: f32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            minimum_distance: 15.,
            fighter_kind: -1,
            engagement_range: 20.,
            engagement_height: 12.,
            ground_approach_stick: 0.49,
            air_approach_stick: 1.,
            ground_retreat_stick: 1.,
            air_retreat_stick: 1.,
            ground_speed: 0.49,
            air_speed: 1.,
            escape_frames: 4.,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Output {
    pub controller: ControllerOutput,
    pub right_stick: [f32; 2],
    pub attack: bool,
    /// Native incoming contact or unsafe swept ground support, never root distance.
    pub emergency_retreat: bool,
}

#[derive(Default)]
pub struct Spacing {
    tick: Option<i64>,
    output: Output,
    delivered_tick: Option<i64>,
    release_tick: Option<i64>,
    aim: Option<(u32, i32, [f32; 2])>,
    retreating: bool,
    output_retreat: bool,
    stopped: bool,
    air_retreating: bool,
}

/// Owns spacing's current proposal and policy history across runtime handoffs.
#[derive(Default)]
pub struct Runtime {
    policy: Option<Spacing>,
    output: Output,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: None,
            output: Output {
                controller: ControllerOutput::NONE,
                right_stick: [0.; 2],
                attack: false,
                emergency_retreat: false,
            },
        }
    }

    pub fn output(&self) -> Output {
        self.output
    }

    pub fn evaluate(
        &mut self,
        tick: i64,
        config: Config,
        context: GameplayContext,
        target: Option<Opponent>,
    ) {
        self.output = self
            .policy
            .get_or_insert_with(Default::default)
            .sample(tick, true, config, context, target);
    }

    /// Native geometry/floor evidence may override ordinary manual takeover.
    pub fn evaluate_emergency(
        &mut self,
        tick: i64,
        config: Config,
        context: GameplayContext,
        target: Option<Opponent>,
        incoming_contact: bool,
    ) {
        self.evaluate(tick, config, context, target);
        if let Some(output) = emergency_output(config, context, target, incoming_contact,
            self.output.controller.stick.unwrap_or([0.; 2])) {
            self.output = output;
            if let Some(policy) = self.policy.as_mut() {
                policy.output = output;
                policy.output_retreat = true;
            }
        }
    }

    /// Physical intent only yields to observed contact or its unsafe floor direction.
    pub fn evaluate_manual(
        &mut self,
        tick: i64,
        config: Config,
        context: GameplayContext,
        target: Option<Opponent>,
        incoming_contact: bool,
        physical_stick: [f32; 2],
    ) {
        self.output = emergency_output(config, context, target, incoming_contact, physical_stick)
            .unwrap_or_default();
        if self.output.emergency_retreat {
            let policy = self.policy.get_or_insert_with(Default::default);
            policy.tick = Some(tick);
            policy.output = self.output;
            policy.output_retreat = true;
            policy.stopped = context.stopped;
        }
    }

    /// Clears proposals without forgetting a delivered attack's release obligation.
    pub fn suspend_for_manual(&mut self) {
        self.output = Output::default();
    }

    /// A grab-dodge handoff clears input while retaining attack/release history.
    pub fn suspend_for_dodge(&mut self) {
        self.output = Output::default();
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn acknowledge(&mut self, tick: i64, mapped_buttons: u32) {
        if !self.output.attack || mapped_buttons & crate::shared::native_input::MAPPED_ATTACK != 0 {
            if let Some(policy) = self.policy.as_mut() {
                policy.mapped(tick);
            }
        }
    }
}

pub fn manual_walk(stick: [f32; 2], cap: f32) -> [f32; 2] {
    let cap = if cap.is_finite() {
        cap.clamp(0., 1.)
    } else {
        0.
    };
    [
        if stick[0].is_finite() {
            stick[0].clamp(-cap, cap)
        } else {
            0.
        },
        stick[1],
    ]
}

impl Spacing {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn mapped(&mut self, tick: i64) {
        if !self.stopped && self.tick == Some(tick) && self.output.controller.owned & MAPPER_A != 0
        {
            if self.output.attack {
                self.delivered_tick = Some(tick);
                self.retreating = true;
            } else {
                self.release_tick = Some(tick);
            }
        }
    }

    pub fn sample(
        &mut self,
        tick: i64,
        held: bool,
        config: Config,
        c: GameplayContext,
        target: Option<Opponent>,
    ) -> Output {
        if !held || !valid_context(config, c) {
            self.reset();
            return Output::default();
        }
        if self.tick.is_some_and(|previous| tick < previous) {
            self.reset();
        }
        if self.tick == Some(tick) {
            let attack_owned = self.output.controller.owned & MAPPER_A != 0 && !self.output_retreat;
            let attack_ready = self.aim.is_some_and(|(id, situation, direction)| {
                situation == c.situation
                    && ready(c, direction)
                    && target.filter(valid_target).is_some_and(|enemy| {
                        enemy.id == id
                            && attack_safe(config, c, enemy)
                            && attack_in_range(config, c, enemy, direction)
                    })
            });
            let retreat_ready = target.filter(valid_target).is_some_and(|enemy| {
                let dx = enemy.position[0] - c.position[0];
                let side = if dx < 0. { -1. } else { 1. };
                (self.retreating && !c.can_control
                    || c.can_control
                        && (retreat_needed(config, c, enemy, self.retreating || self.air_retreating)
                            || !self.retreating && config.engagement_range > 0.
                                && approach_safe(config, c, enemy)
                                && self.output.controller.stick.is_some_and(|stick| stick[0] * side > 0.))
                        && (c.situation == situation::AIR || c.safe_ground[usize::from(
                            self.output.controller.stick.is_some_and(|stick| stick[0] > 0.))]))
                    && self
                        .output
                        .controller
                        .stick
                        .is_none_or(|stick| stick[0] == 0.
                            || stick[0].signum() == if self.retreating
                                || retreat_needed(config, c, enemy, self.air_retreating) { -side } else { side })
            });
            if attack_owned && !attack_ready || !attack_owned && (c.stopped || !retreat_ready) {
                self.output = Output::default();
            } else if !attack_owned && self.output.controller.owned != 0 {
                if let Some(enemy) = target.filter(valid_target) {
                    let side = if enemy.position[0] < c.position[0] {
                        -1.
                    } else {
                        1.
                    };
                    let toward = !self.retreating
                        && !retreat_needed(config, c, enemy, self.air_retreating)
                        && approach_safe(config, c, enemy);
                    let strength = movement_strength(config, c.situation == situation::AIR, toward);
                    let movement = if c.can_control {
                        side * strength * if toward { 1. } else { -1. }
                    } else { 0. };
                    let supported = c.situation == situation::AIR || movement == 0.
                        || c.safe_ground[usize::from(movement > 0.)];
                    self.output.controller.stick = Some([if supported { movement } else { 0. }, 0.]);
                }
            }
            self.stopped = c.stopped;
            return self.output;
        }
        self.tick = Some(tick);
        self.stopped = c.stopped;
        self.output_retreat = false;
        let Some(enemy) = target.filter(valid_target) else {
            self.aim = None;
            self.output = Output::default();
            return self.output;
        };
        let dx = enemy.position[0] - c.position[0];
        let dy = enemy.position[1] - c.position[1];
        let side = if dx < 0. { -1. } else { 1. };
        let airborne = c.situation == situation::AIR;
        // Snap to one attack axis. A zero-distance target still gets a
        // directional attack rather than silently falling back to jab/nair.
        let direction = if dy.abs() > dx.abs() {
            [0., dy.signum()]
        } else {
            [
                if dx.abs() > 0.001 {
                    side
                } else {
                    c.facing.signum()
                },
                0.,
            ]
        };
        let direction = attack_offset(config, c, enemy, direction).map_or(direction, |[x, y]| {
            if y.abs() > x.abs() {
                [0., if y < 0. { -1. } else { 1. }]
            } else {
                [if x < 0. { -1. } else { 1. }, 0.]
            }
        });
        let direction = select_direction(config, c, enemy, direction);
        let aim = (enemy.id, c.situation, direction);
        self.aim = Some(aim);
        let attack_range = attack_in_range(config, c, enemy, direction);
        let released = self.delivered_tick.map_or(true, |press| {
            self.release_tick
                .is_some_and(|release| release > press && tick > release)
        });
        if self.retreating
            && !c.stopped
            && c.can_control
            && released
            && (dx.abs() >= retreat_distance(config, true)
                || attack_safe(config, c, enemy) && attack_range && ready(c, direction))
        {
            self.retreating = false;
        }
        if !airborne || !retreat_needed(config, c, enemy, true) {
            self.air_retreating = false;
        } else if retreat_needed(config, c, enemy, false) {
            self.air_retreating = true;
        }
        let mut out = Output::default();
        if !self.retreating && attack_safe(config, c, enemy) && attack_range && ready(c, direction)
        {
            out.controller.owned = GAMEPLAY_BUTTONS & !SEQUENCE_JUMP_BUTTONS
                | crate::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                | crate::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS;
            let safe = airborne || c.safe_ground[usize::from(side < 0.)];
            out.controller.stick = Some([if !released && c.can_control && safe {
                -side * if airborne { config.air_retreat_stick } else { config.ground_retreat_stick }
            } else { 0. }, 0.]);
            if released {
                out.attack = true;
                out.controller.requested = MAPPER_A;
                out.right_stick = direction;
            }
        } else {
            if !c.stopped
                && (self.retreating
                    || c.can_control
                        && (self.air_retreating || retreat_needed(config, c, enemy, false)
                            || config.engagement_range > 0. && !attack_range))
            {
                self.output_retreat = true;
                let strength = if airborne {
                    config.air_retreat_stick
                } else {
                    config.ground_retreat_stick
                };
                out.controller.owned = crate::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                    | MAPPER_A
                    | crate::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS;
                let safe = airborne || c.safe_ground[usize::from(side < 0.)];
                let movement = if !c.can_control {
                    0.
                } else if self.retreating
                    || retreat_needed(config, c, enemy, self.air_retreating) {
                    if safe { -side * strength } else { 0. }
                } else if !self.retreating && config.engagement_range > 0. && !attack_range
                    && approach_safe(config, c, enemy)
                    && (airborne || c.safe_ground[usize::from(side > 0.)]) {
                    side * movement_strength(config, airborne, true)
                } else {
                    0.
                };
                out.controller.stick = Some([movement, 0.]);
            }
        }
        self.output = out;
        out
    }
}

fn movement_strength(config: Config, airborne: bool, toward: bool) -> f32 {
    match (airborne, toward) {
        (false, true) => config.ground_approach_stick,
        (true, true) => config.air_approach_stick,
        (false, false) => config.ground_retreat_stick,
        (true, false) => config.air_retreat_stick,
    }
}

fn emergency_output(
    config: Config,
    c: GameplayContext,
    target: Option<Opponent>,
    incoming_contact: bool,
    intended_stick: [f32; 2],
) -> Option<Output> {
    if !valid_context(config, c) || c.stopped || !c.can_control {
        return None;
    }
    let ground = c.situation == situation::GROUND;
    let moving = if intended_stick[0].abs() > 0.2 { intended_stick[0] } else { c.velocity[0] };
    let unsafe_floor = ground && moving.abs() > 0.2
        && !c.safe_ground[usize::from(moving > 0.)];
    if !incoming_contact && !unsafe_floor {
        return None;
    }
    let away = target.filter(valid_target).map(|enemy| {
        if enemy.position[0] < c.position[0] { 1. } else { -1. }
    });
    let direction = if unsafe_floor {
        match c.safe_ground {
            [true, false] => -1.,
            [false, true] => 1.,
            _ => 0.,
        }
    } else {
        away?
    };
    let direction = if ground && direction != 0.
        && !c.safe_ground[usize::from(direction > 0.)]
    {
        if c.safe_ground[usize::from(direction < 0.)] { -direction } else { 0. }
    } else {
        direction
    };
    Some(Output {
        controller: ControllerOutput {
            owned: crate::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                | MAPPER_A | crate::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS,
            stick: Some([direction * movement_strength(config, !ground, false), 0.]),
            ..ControllerOutput::NONE
        },
        emergency_retreat: true,
        ..Output::default()
    })
}

fn attack_safe(_config: Config, _c: GameplayContext, enemy: Opponent) -> bool {
    !matches!(enemy.status, status::GUARD_ON..=status::GUARD_DAMAGE
        | status::ESCAPE..=status::ESCAPE_AIR_SLIDE)
}

fn approach_safe(config: Config, c: GameplayContext, enemy: Opponent) -> bool {
    if c.situation != situation::GROUND {
        return true;
    }
    let dx = enemy.position[0] - c.position[0];
    let side = if dx < 0. { -1. } else { 1. };
    let intended_speed = config.ground_speed * config.ground_approach_stick;
    let closing = (intended_speed - side * enemy.velocity[0])
        .max(side * (c.velocity[0] - enemy.velocity[0])).max(0.);
    let horizon = config.escape_frames + c.input_delay;
    dx.abs() > config.minimum_distance
        && dx.abs() - closing * horizon > config.minimum_distance
}

fn retreat_needed(config: Config, c: GameplayContext, enemy: Opponent, after_attack: bool) -> bool {
    let dx = enemy.position[0] - c.position[0];
    let side = if dx < 0.0 { -1.0 } else { 1.0 };
    let closing = (side * (c.velocity[0] - enemy.velocity[0])).max(0.0);
    let horizon = config.escape_frames + c.input_delay;
    let projected_gap = dx.abs() - closing * horizon;
    let vertical_gap = enemy.position[1] - c.position[1];
    let vertical_end = vertical_gap + (enemy.velocity[1] - c.velocity[1]) * horizon;
    let closest_height = if vertical_gap * vertical_end <= 0.0 {
        0.0
    } else {
        vertical_gap.abs().min(vertical_end.abs())
    };
    let near_height = closest_height <= config.engagement_height;
    near_height
        && (dx.abs() < retreat_distance(config, after_attack)
            || closing > 0.0 && projected_gap < retreat_distance(config, after_attack))

}

fn select_direction(
    config: Config,
    c: GameplayContext,
    enemy: Opponent,
    preferred: [f32; 2],
) -> [f32; 2] {
    if ready(c, preferred) && attack_in_range(config, c, enemy, preferred) {
        return preferred;
    }
    let dx = enemy.position[0] - c.position[0];
    let dy = enemy.position[1] - c.position[1];
    let horizontal = [if dx < 0.0 { -1.0 } else { 1.0 }, 0.0];
    let vertical = [0.0, if dy < 0.0 { -1.0 } else { 1.0 }];
    for candidate in [horizontal, vertical] {
        if ready(c, candidate) && attack_in_range(config, c, enemy, candidate) {
            return candidate;
        }
    }
    preferred
}

/// Aggressive interception may beat an estimated warning; this never proves a trade is safe.
pub fn can_intercept(config: Config, c: GameplayContext, enemy: Opponent) -> bool {
    let dx = enemy.position[0] - c.position[0];
    let dy = enemy.position[1] - c.position[1];
    let preferred = if dy.abs() > dx.abs() {
        [0.0, if dy < 0.0 { -1.0 } else { 1.0 }]
    } else {
        [if dx < 0.0 { -1.0 } else { 1.0 }, 0.0]
    };
    let direction = select_direction(config, c, enemy, preferred);
    valid_context(config, c)
        && valid_target(&enemy)
        && attack_safe(config, c, enemy)
        && ready(c, direction)
        && attack_in_range(config, c, enemy, direction)
}

fn retreat_distance(config: Config, after_attack: bool) -> f32 {
    if after_attack {
        // Clear the inclusive attack boundary before rearming, even when the
        // configured minimum gap is smaller than the attack range.
        config.minimum_distance.max(config.engagement_range) + 2.0
    } else {
        config.minimum_distance.max(config.engagement_range)
    }
}

fn attack_in_range(config: Config, c: GameplayContext, enemy: Opponent, direction: [f32; 2]) -> bool {
    config.engagement_range > 0. && attack_contact(config, c, enemy, direction).is_some()
}

fn offset_in_range(config: Config, c: GameplayContext, direction: [f32; 2], offset: [f32; 2], known_move: bool) -> bool {
    let vertical_move = (direction[1] > 0. || c.situation == situation::AIR && direction[1] < 0.) && known_move;
    let (horizontal, vertical) = if vertical_move { (config.engagement_height, config.engagement_range) }
        else { (config.engagement_range, config.engagement_height) };
    offset[0].abs() <= horizontal && offset[1].abs() <= vertical
        && (direction[0] == 0. || offset[0] * direction[0] >= 0.)
        && (direction[1] == 0. || offset[1] * direction[1] >= 0.)
}

fn move_name(c: GameplayContext, direction: [f32; 2]) -> &'static str {
    if c.situation == situation::AIR {
        if direction[1] < 0. {
            "Down Air"
        } else if direction[1] > 0. {
            "Up Air"
        } else if direction[0] * c.facing < 0. {
            "Back Air"
        } else {
            "Forward Air"
        }
    } else if direction[1] < 0. {
        "Down Tilt"
    } else if direction[1] > 0. {
        "Up Tilt"
    } else {
        "Forward Tilt"
    }
}

fn attack_contact(
    config: Config,
    c: GameplayContext,
    enemy: Opponent,
    direction: [f32; 2],
) -> Option<crate::shared::observations::gameplay::ContactEstimate> {
    use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    let data =
        crate::fighters::fighter_data::named_move(config.fighter_kind, move_name(c, direction));
    if (enemy.motion.is_some() || enemy.attack_active.is_some())
        && !enemy.vulnerable && enemy.vulnerable_in.is_none() { return None; }
    let eligible = |time: f32| {
        let contact = ContactEstimate::new(time, ContactConfidence::Estimated)?;
        if !contact.within_vulnerability_window(enemy.vulnerable_in, None) { return None; }
        if enemy.attack_active == Some(true) && (data.is_none() || enemy.actionable_in.is_none()
            || !contact.within_vulnerability_window(None, enemy.actionable_in)) { return None; }
        let offset = if data.is_some() { projected_offset(c, enemy, contact.in_frames)? }
            else { [enemy.position[0] - c.position[0], enemy.position[1] - c.position[1]] };
        offset_in_range(config, c, direction, offset, data.is_some()).then_some(contact)
    };
    match data {
        Some(data) if !data.active.is_empty() => data.active.iter().filter_map(|span| {
            // Inclusive integer active frames occupy [first, last + 1).
            let first = f32::from(span.first) + c.input_delay;
            let end = f32::from(span.last) + 1. + c.input_delay;
            let start = first.max(enemy.vulnerable_in.unwrap_or(0.));
            let stop = end.min(120.).min(if enemy.attack_active == Some(true) {
                enemy.actionable_in?
            } else { 120. });
            continuous_range_contact(config, c, enemy, direction, start, stop, |time| {
                if time < first || time >= end { return None; }
                eligible(time)
            })
        }).min_by(|a, b| a.in_frames.total_cmp(&b.in_frames)),
        _ => eligible(c.input_delay),
    }
}

/// Partition the forecast at terminal-speed changes and configured range crossings.
/// Within each partition membership is constant; these are not native hitboxes.
fn continuous_range_contact(
    config: Config, c: GameplayContext, enemy: Opponent, direction: [f32; 2],
    start: f32, stop: f32,
    eligible: impl Fn(f32) -> Option<crate::shared::observations::gameplay::ContactEstimate>,
) -> Option<crate::shared::observations::gameplay::ContactEstimate> {
    if !start.is_finite() || !stop.is_finite() || start < 0. || start > stop
        || !direction.iter().all(|v| v.is_finite())
        || ![config.engagement_range, config.engagement_height].iter().all(|v| v.is_finite() && *v >= 0.) {
        return None;
    }
    projected_offset(c, enemy, start)?;
    let physics = |situation, air: Option<crate::shared::observations::gameplay::AirPhysics>| {
        (situation == situation::AIR).then_some(air).flatten()
            .and_then(|a| crate::shared::observations::gameplay::AirPhysics::new(a.gravity, a.terminal_speed))
    };
    let own_air = physics(c.situation, c.air_physics);
    let target_air = physics(enemy.situation, enemy.air_physics);
    let terminal_time = |v: f32, air: crate::shared::observations::gameplay::AirPhysics| {
        ((f64::from(v) + f64::from(air.terminal_speed).max(-f64::from(v))) / f64::from(air.gravity)).max(0.)
    };
    let mut phases = [f64::from(start), f64::from(stop), 0., 0.];
    let mut phase_count = 2;
    for (v, air) in [(c.velocity[1], own_air), (enemy.velocity[1], target_air)] {
        if let Some(air) = air {
            let time = terminal_time(v, air);
            if time > f64::from(start) && time < f64::from(stop) {
                phases[phase_count] = time;
                phase_count += 1;
            }
        }
    }
    phases[..phase_count].sort_unstable_by(f64::total_cmp);
    let vertical = direction[1] > 0. || c.situation == situation::AIR && direction[1] < 0.;
    let reach = if vertical { [config.engagement_height, config.engagement_range] }
        else { [config.engagement_range, config.engagement_height] };
    let bounds: [[f64; 2]; 2] = std::array::from_fn(|axis| {
        [if direction[axis] > 0. { 0. } else { -f64::from(reach[axis]) },
         if direction[axis] < 0. { 0. } else { f64::from(reach[axis]) }]
    });
    let displacement = |v: f32, air: Option<crate::shared::observations::gameplay::AirPhysics>, time: f64| {
        let v = f64::from(v);
        match air {
            Some(air) if time >= terminal_time(v as f32, air) => {
                let terminal = f64::from(air.terminal_speed).max(-v);
                let t = terminal_time(v as f32, air);
                [v * t - 0.5 * f64::from(air.gravity) * t * t + terminal * t, -terminal, 0.]
            }
            Some(air) => [0., v, -0.5 * f64::from(air.gravity)],
            None => [0., v, 0.],
        }
    };
    for phase in phases[..phase_count].windows(2) {
        let middle = (phase[0] + phase[1]) * 0.5;
        let own = displacement(c.velocity[1], own_air, middle);
        let target = displacement(enemy.velocity[1], target_air, middle);
        let curves = [
            [f64::from(enemy.position[0]) - f64::from(c.position[0]),
             f64::from(enemy.velocity[0]) - f64::from(c.velocity[0]), 0.],
            [f64::from(enemy.position[1]) - f64::from(c.position[1]) + target[0] - own[0],
             target[1] - own[1], target[2] - own[2]],
        ];
        // Two endpoints plus at most two roots for each of four slab boundaries.
        let mut cuts = [0.; 10];
        cuts[..2].copy_from_slice(phase);
        let mut count = 2;
        for axis in 0..2 {
            for bound in bounds[axis] {
                let [constant, linear, quadratic] = curves[axis];
                let constant = constant - bound;
                let mut roots = [f64::NAN; 2];
                if quadratic == 0. {
                    if linear != 0. { roots[0] = -constant / linear; }
                } else {
                    let discriminant = linear * linear - 4. * quadratic * constant;
                    if discriminant >= 0. {
                        let q = -0.5 * (linear + discriminant.sqrt().copysign(linear));
                        if q == 0. { roots[0] = -linear / (2. * quadratic); }
                        else { roots = [q / quadratic, constant / q]; }
                    }
                }
                for root in roots {
                    if root.is_finite() && root > phase[0] && root < phase[1] {
                        cuts[count] = root;
                        count += 1;
                    }
                }
            }
        }
        cuts[..count].sort_unstable_by(f64::total_cmp);
        for interval in cuts[..count].windows(2) {
            // Round entry inward. A midpoint is a fallback for f32 projection
            // cancellation at a boundary, not a sub-frame sampling grid.
            let mut entry = interval[0] as f32;
            if f64::from(entry) < interval[0] { entry = entry.next_up(); }
            for time in [entry, ((interval[0] + interval[1]) * 0.5) as f32] {
                if f64::from(time) >= interval[0] && f64::from(time) <= interval[1] {
                    if let Some(contact) = eligible(time) { return Some(contact); }
                }
            }
        }
    }
    eligible(stop)
}

fn attack_offset(
    config: Config,
    c: GameplayContext,
    enemy: Opponent,
    direction: [f32; 2],
) -> Option<[f32; 2]> {
    let current = [
        enemy.position[0] - c.position[0],
        enemy.position[1] - c.position[1],
    ];
    let Some(startup) =
        crate::fighters::fighter_data::named_move(config.fighter_kind, move_name(c, direction))
            .and_then(|data| data.active.iter().map(|span| span.first).min())
    else {
        return Some(current);
    };
    projected_offset(c, enemy, f32::from(startup) + c.input_delay)
}

fn projected_offset(c: GameplayContext, enemy: Opponent, horizon: f32) -> Option<[f32; 2]> {
    if !c.input_delay.is_finite() || c.input_delay < 0. || !horizon.is_finite() || !(0.0..=240.).contains(&horizon)
        || !c.velocity.iter().chain(enemy.velocity.iter()).all(|v| v.is_finite()) { return None; }
    let current = [enemy.position[0] - c.position[0], enemy.position[1] - c.position[1]];
    let displacement =
        |velocity: [f32; 2], air: Option<crate::shared::observations::gameplay::AirPhysics>| {
            let y = if let Some(air) = air.and_then(|a| {
                crate::shared::observations::gameplay::AirPhysics::new(a.gravity, a.terminal_speed)
            }) {
                let terminal = air.terminal_speed.max(-velocity[1]);
                let accelerating = horizon.min(((velocity[1] + terminal) / air.gravity).max(0.0));
                velocity[1] * accelerating
                    - 0.5 * air.gravity * accelerating * accelerating
                    - terminal * (horizon - accelerating)
            } else {
                velocity[1] * horizon
            };
            [velocity[0] * horizon, y]
        };
    let own = displacement(
        c.velocity,
        (c.situation == situation::AIR)
            .then_some(c.air_physics)
            .flatten(),
    );
    let target = displacement(
        enemy.velocity,
        (enemy.situation == situation::AIR)
            .then_some(enemy.air_physics)
            .flatten(),
    );
    let projected = [
        current[0] + target[0] - own[0],
        current[1] + target[1] - own[1],
    ];
    projected.iter().all(|v| v.is_finite()).then_some(projected)
}

/// Late ordinary airborne damage may accept fresh inputs, not resume an old tape.
/// Capture and fighter-specific forced states remain unavailable.
pub fn input_available(kind: i32, status: i32, situation: i32, remaining: Option<f32>) -> bool {
    let recovery = crate::fighters::native_states::airborne_damage_input(status, situation, remaining);
    if recovery {
        !crate::fighters::native_states::fighter_noncombat(kind, status)
            && !crate::fighters::native_states::captured_or_scripted(status)
    } else {
        !crate::fighters::native_states::fighter_sequence_interrupted(kind, status)
    }
}

fn ready(c: GameplayContext, direction: [f32; 2]) -> bool {
    !c.stopped
        && c.status != status::JUMP_SQUAT
        && c.facing.is_finite()
        && c.facing.abs() >= 0.5
        && if c.situation == situation::AIR {
            c.can_air_attack
        } else if direction[1] < 0. {
            c.can_down_tilt
        } else if direction[1] > 0. {
            c.can_up_tilt.unwrap_or(c.can_tilt)
        } else {
            c.can_forward_tilt.unwrap_or(c.can_tilt)
        }
}

/// A root-distance forecast is only a retreat heuristic. The live adapter also
/// checks incoming hitbox geometry against the proposed escape velocity.
pub fn escape_velocity(config: Config, c: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    if !valid_context(config, c) || !valid_target(&enemy) || c.stopped || !c.can_control {
        return None;
    }
    let dx = enemy.position[0] - c.position[0];
    let side = if dx < 0. { -1. } else { 1. };
    let airborne = c.situation == situation::AIR;
    if !airborne && !c.safe_ground[usize::from(side < 0.)] {
        return None;
    }
    let strength = if airborne {
        config.air_retreat_stick
    } else {
        config.ground_retreat_stick
    };
    let speed = if airborne {
        config.air_speed
    } else {
        config.ground_speed
    } * strength;
    let horizon = config.escape_frames + c.input_delay;
    // Include turnaround/input latency before assuming full retreat speed.
    let mut initial_gap = dx.abs() + (side * (enemy.velocity[0] - c.velocity[0])).min(0.) * horizon;
    let toward_speed = (side * c.velocity[0]).max(0.0);
    if !airborne && toward_speed > 0.0 {
        let brake = c.ground_brake.filter(|brake| brake.is_finite() && *brake > 0.0)?;
        let turnaround = toward_speed / brake;
        // Ground momentum must stop before a retreat-speed forecast is credible.
        initial_gap -= 0.5 * toward_speed * turnaround
            + (-side * enemy.velocity[0]).max(0.0) * turnaround;
    }
    let escape = -side * speed;
    let separating = side * (enemy.velocity[0] - escape);
    (speed > 0. && initial_gap > config.minimum_distance && separating > 0.)
        .then_some([escape, c.velocity[1]])
}

fn valid_context(config: Config, c: GameplayContext) -> bool {
    c.gameplay
        && matches!(c.situation, situation::GROUND | situation::AIR)
        && [
            config.minimum_distance,
            config.engagement_range,
            config.engagement_height,
            config.ground_speed,
            config.air_speed,
            config.escape_frames,
            c.input_delay,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
        && [config.ground_retreat_stick, config.air_retreat_stick,
            config.ground_approach_stick, config.air_approach_stick]
            .into_iter()
            .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
        && c.position
            .iter()
            .chain(c.velocity.iter())
            .all(|v| v.is_finite())
}

fn valid_target(e: &Opponent) -> bool {
    e.position
        .iter()
        .chain(e.velocity.iter())
        .all(|v| v.is_finite())
}

#[cfg(test)]
#[path = "../../../tests/unit/policy_auto_spacing.rs"]
mod tests;
