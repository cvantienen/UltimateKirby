//! Held, input-only spacing. Distances are root-based estimates, not hitbox edits.
use crate::shared::observations::trajectory::Motion;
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
    /// Scaled opponent estimate from this observation, independent of the user's minimum.
    pub threat_reach: Option<f32>,
    pub margin: f32,
    pub pressure: f32,
    pub approach: f32,
    pub poke: u8,
    pub aerial: u8,
    /// Smallest native walk input and extra floor clearance for a dash away.
    pub walk_min: f32,
    pub dash_safe: bool,
    pub bait_interval: f32,
    pub adaptive: bool,
    pub corner_pressure: bool,
    /// Floor ends beyond the target. Never used as permission to step.
    pub cornered: bool,
    /// Selects verified startup data; missing or ambiguous moves remain position-only.
    pub fighter_kind: i32,
    pub engagement_range: f32,
    pub engagement_height: f32,
    pub air_retreat_stick: f32,
    pub escape_frames: f32,
}
impl Config {
    pub(crate) const BASE: Self = Self {
        minimum_distance: 15.,
        threat_reach: None,
        margin: 1.,
        pressure: 0.8,
        approach: 0.49,
        poke: 0,
        aerial: 0,
        walk_min: 0.,
        dash_safe: false,
        bait_interval: 0.,
        adaptive: true,
        corner_pressure: true,
        cornered: false,
        fighter_kind: -1,
        engagement_range: 20.,
        engagement_height: 12.,
        air_retreat_stick: 1.,
        escape_frames: 4.,
    };

    fn guard_distance(self) -> f32 {
        self.minimum_distance.max(self.threat_reach.map_or(0., |reach| reach + self.margin))
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::BASE
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Output {
    pub controller: ControllerOutput,
    pub right_stick: [f32; 2],
    pub attack: bool,
    /// Immediate defensive drift in air or a neutral ground input at an unsafe edge.
    pub emergency_retreat: bool,
}

// Track decisions, never the number of controller callbacks spent in a pose.
#[derive(Default)]
struct Pressure {
    target: Option<u32>,
    previous: Option<i32>,
    choices: [u8; 4],
    holding: bool,
    bait_tick: Option<i64>,
    clock: crate::policies::ledge_trap::NativeAttempt,
}

impl Pressure {
    fn observe(&mut self, tick: i64, cfg: &mut Config, c: GameplayContext, enemy: Opponent) -> bool {
        if self.target != Some(enemy.id) {
            *self = Self { target: Some(enemy.id), ..Self::default() };
        }
        let choice = match enemy.status {
            status::GUARD_ON | status::GUARD => 1,
            status::ESCAPE..=status::ESCAPE_AIR_SLIDE => 2,
            status::ATTACK..=status::CATCH_TURN | status::DASH | status::RUN => 3,
            _ => 0,
        };
        if self.previous != Some(enemy.status) {
            self.bait_tick = None;
            let changed = !matches!((self.previous, enemy.status),
                (Some(status::GUARD_ON), status::GUARD) | (Some(status::DASH), status::RUN));
            if choice != 0 && changed {
                self.choices.rotate_right(1);
                self.choices[0] = choice;
            }
            self.previous = Some(enemy.status);
        }
        let repeated = |value| cfg.adaptive && self.choices.iter().filter(|&&v| v == value).count() >= 2;
        if repeated(3) {
            cfg.margin += 1.;
        }
        if repeated(1) && cfg.pressure > 0. {
            cfg.pressure = (cfg.pressure + 0.15).min(1.);
        }
        let passive = enemy.status == status::WAIT && enemy.attack_active == Some(false)
            && enemy.actionable_in == Some(0.) && enemy.vulnerable
            && enemy.situation == situation::GROUND && c.situation == situation::GROUND
            && c.can_control && !c.shield_threat && !cfg.cornered && cfg.pressure > 0.
            && cfg.bait_interval > 0. && c.safe_ground == [true; 2]
            && (0. ..=2.).contains(&((enemy.position[0] - c.position[0]).abs() - cfg.guard_distance()));
        if !passive || cfg.engagement_range <= 0. {
            self.clock = Default::default();
            return false;
        }
        if let Some(previous) = self.bait_tick { return previous == tick; }
        self.clock.advance_pause(c, Some(enemy), 240);
        if self.clock.expired {
            self.clock = Default::default();
            return false;
        }
        let interval = cfg.bait_interval.max(8.) * if repeated(2) { 0.75 } else { 1. };
        // An explicitly enabled bait is one step per idle spell, never a cycle.
        if self.clock.elapsed() < interval { return false; }
        self.bait_tick = Some(tick);
        self.clock = Default::default();
        true
    }
}

#[derive(Default)]
pub struct Spacing {
    tick: Option<i64>,
    output: Output,
    delivered_tick: Option<i64>,
    release_tick: Option<i64>,
    press_clock: Option<(i64, crate::policies::ledge_trap::NativeAttempt)>,
    aim: Option<(u32, i32, [f32; 2])>,
    stopped: bool,
    air_retreating: bool,
    pressure: Pressure,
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
        self.evaluate(tick, config, GameplayContext {
            shield_threat: incoming_contact || context.shield_threat,
            ..context
        }, target);
        if let Some(output) = emergency_output(config, context, target, incoming_contact,
            self.output.controller.stick.unwrap_or([0.; 2])) {
            self.output = output;
            if let Some(policy) = self.policy.as_mut() {
                policy.output = output;
                policy.aim = None;
            }
        }
    }

    /// Limit inward walking or drift while leaving safe manual movement alone.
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
            .or_else(|| {
                let enemy = target.filter(valid_target)?;
                if !valid_context(config, context) || context.stopped || !context.can_control
                    || !physical_stick.iter().all(|v| v.is_finite())
                    || physical_stick[0] * side(context, enemy) <= 0.2
                {
                    return None;
                }
                let x = if context.situation == situation::AIR {
                    if !retreat_needed(config, context, enemy, false) { return None; }
                    air_drift(config, context, enemy)[0]
                } else {
                    let gap = forecast_gap(config, context, enemy)?;
                    if gap > config.guard_distance() + 2. && !incoming_contact { return None; }
                    retreat_step(config, context, enemy, gap)
                };
                Some(movement([x, physical_stick[1]]))
            })
            .unwrap_or_default();
        if self.output.emergency_retreat {
            let policy = self.policy.get_or_insert_with(Default::default);
            policy.tick = Some(tick);
            policy.output = self.output;
            policy.aim = None;
            policy.stopped = context.stopped;
        }
    }

    /// Clears proposals without forgetting a delivered attack's release obligation.
    pub fn suspend_for_manual(&mut self) {
        self.output = Output::default();
        if let Some(policy) = self.policy.as_mut() {
            policy.aim = None;
            policy.output = Output::default();
            policy.pressure.clock = Default::default();
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn acknowledge(&mut self, tick: i64, mapped_buttons: u32) {
        let delivered = if self.output.attack {
            mapped_buttons & crate::shared::native_input::MAPPED_ATTACK != 0
        } else {
            mapped_buttons & crate::shared::native_input::MAPPED_ATTACK_HOLD_BITS == 0
        };
        if delivered {
            if let Some(policy) = self.policy.as_mut() {
                policy.mapped(tick);
            }
        }
    }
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
        let repeated_poll = self.tick == Some(tick);
        self.tick = Some(tick);
        self.stopped = c.stopped;
        let previous_attack = self.output.attack.then_some(self.aim).flatten();
        self.aim = None;
        self.output = Output::default();

        // A mapped release alone does not tell us whether the game has
        // processed the press. Duplicate controller polls cost no game time.
        let mut waiting = false;
        if let Some((press, clock)) = self.press_clock.as_mut() {
            if self.delivered_tick == Some(*press) {
                clock.advance_pause(c, None, 120);
                waiting = !clock.expired && clock.elapsed() < c.input_delay + 1.;
            }
            if !waiting && *press != tick {
                self.press_clock = None;
            }
        }
        if c.stopped {
            return self.output;
        }
        let airborne = c.situation == situation::AIR;
        let target = target.filter(valid_target);
        let mut config = config;
        let bait = if let Some(enemy) = target {
            self.pressure.observe(tick, &mut config, c, enemy)
        } else {
            self.pressure = Pressure::default();
            false
        };
        self.air_retreating = airborne && target.is_some_and(|enemy| {
            retreat_needed(config, c, enemy, self.air_retreating)
        });
        let releasing = self.delivered_tick.is_some_and(|press| {
            self.release_tick.is_none_or(|release| release <= press || tick <= release)
        });
        let attack = target.filter(|_| !bait && (!waiting || repeated_poll)).and_then(|enemy| {
            // A neutral poke cannot outrank an imminent crossing. A measured
            // recovery window still permits a punish from the current position.
            if !airborne && c.can_control && enemy.actionable_in == Some(0.)
                && forecast_gap(config, c, enemy).is_some_and(|gap| gap < config.guard_distance())
            {
                // An overhead target can be intercepted without stepping in.
                let up = [0., 1.];
                if enemy.situation != situation::AIR || enemy.position[1] <= c.position[1]
                    || releasing || repeated_poll && previous_attack != Some((enemy.id, c.situation, up))
                {
                    return None;
                }
                return attack_contact(config, c, enemy, up).map(|_| up);
            }
            if repeated_poll {
                let (id, situation, direction) = previous_attack?;
                return (enemy.id == id && c.situation == situation
                    && ready(c, direction) && attack_contact(config, c, enemy, direction).is_some())
                    .then_some(direction);
            }
            if releasing {
                return None;
            }
            select_attack(config, c, enemy, |_| true)
        });
        if previous_attack.is_some() && repeated_poll && attack.is_none() && !releasing {
            return self.output;
        }
        let drift = target.filter(|_| airborne && c.can_control).and_then(|enemy| {
            (attack.is_some() || releasing || self.air_retreating)
                .then(|| air_drift(config, c, enemy))
        });
        self.output = if let Some(direction) = attack {
            if !repeated_poll && crate::shared::timing::clock_known(c.motion_kind, c.motion_frame, c.motion_rate) {
                let mut clock = crate::policies::ledge_trap::NativeAttempt::new();
                clock.advance_pause(c, None, 120);
                self.press_clock = Some((tick, clock));
            }
            self.aim = target.map(|enemy| (enemy.id, c.situation, direction));
            Output {
                controller: ControllerOutput {
                    requested: MAPPER_A,
                    owned: GAMEPLAY_BUTTONS & !SEQUENCE_JUMP_BUTTONS | AIM_AXES,
                    stick: Some(drift.unwrap_or([0.; 2])),
                    ..ControllerOutput::NONE
                },
                right_stick: direction,
                attack: true,
                ..Output::default()
            }
        } else {
            let step = drift.or_else(|| target.and_then(|enemy| {
                if bait && c.walk_stick.is_some() {
                    Some([retreat_step(config, c, enemy, config.guard_distance()), 0.])
                } else {
                    ground_step(config, c, enemy, &mut self.pressure)
                }
            }));
            if releasing {
                release_output(step.unwrap_or([0.; 2]))
            } else {
                step.map(movement).unwrap_or_default()
            }
        };
        self.output
    }
}

const LEFT_AXES: u32 = crate::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS;
const AIM_AXES: u32 = LEFT_AXES | crate::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS;

fn release_output(stick: [f32; 2]) -> Output {
    Output {
        controller: ControllerOutput {
            owned: AIM_AXES | MAPPER_A,
            stick: Some(stick),
            ..ControllerOutput::NONE
        },
        ..Output::default()
    }
}

// Movement never owns attack, shield or the C-stick.
fn movement(stick: [f32; 2]) -> Output {
    Output {
        controller: ControllerOutput {
            owned: LEFT_AXES,
            stick: Some(stick),
            ..ControllerOutput::NONE
        },
        ..Output::default()
    }
}

fn side(c: GameplayContext, enemy: Opponent) -> f32 {
    let gap = enemy.position[0] - c.position[0];
    if gap.abs() > 0.001 {
        gap.signum()
    } else if enemy.velocity[0] != c.velocity[0] {
        (enemy.velocity[0] - c.velocity[0]).signum()
    } else {
        c.facing.signum()
    }
}

fn air_drift(config: Config, c: GameplayContext, enemy: Opponent) -> [f32; 2] {
    [-side(c, enemy) * config.air_retreat_stick, 0.]
}

/// Project inward travel only. A fast crossing must never look like a safe
/// separation on the far side. Allow for momentum after input delivery.
fn forecast_gap(config: Config, c: GameplayContext, enemy: Opponent) -> Option<f32> {
    let brake = c.ground_brake.filter(|v| v.is_finite() && *v > 0.)?;
    let direction = side(c, enemy);
    let inward = (direction * c.velocity[0]).max(0.);
    let closing = (-direction * enemy.velocity[0]).max(0.);
    let horizon = config.escape_frames + c.input_delay;
    let stop = inward * c.input_delay + inward * inward / (2. * brake);
    Some((enemy.position[0] - c.position[0]).abs() - closing * horizon
        - stop.max(inward * horizon))
}

// Reserve a full flick for a large predicted intrusion by a rushing opponent.
// The live reader checks the longer escape path only for these candidates.
pub fn dash_retreat(config: Config, c: GameplayContext, enemy: Opponent) -> Option<f32> {
    let away = -side(c, enemy);
    (c.can_control && !c.stopped && !c.shield_threat
        && c.situation == situation::GROUND && enemy.situation == situation::GROUND
        && matches!(c.status, status::WAIT | status::WALK)
        && c.safe_ground[usize::from(away > 0.)] && c.walk_stick.is_some()
        && enemy.velocity[0] * away >= 1.5
        && forecast_gap(config, c, enemy)? <= config.guard_distance() - 4.)
        .then_some(away)
}

fn walk_strength(config: Config, limit: f32, error: f32) -> f32 {
    if limit < config.walk_min { return 0.; }
    let slow = config.walk_min.max(limit * 0.4);
    slow + (limit - slow) * (error / 4.).clamp(0., 1.)
}

fn retreat_step(config: Config, c: GameplayContext, enemy: Opponent, gap: f32) -> f32 {
    let away = -side(c, enemy);
    if !c.safe_ground[usize::from(away > 0.)] { return 0.; }
    if config.dash_safe && dash_retreat(config, c, enemy).is_some() { return away; }
    let limit = c.walk_stick.filter(|v| (0. ..=1.).contains(v)).unwrap_or(0.);
    let inward = (enemy.velocity[0] - c.velocity[0]) * away;
    let error = (config.guard_distance() - gap).max(inward * 4.);
    away * walk_strength(config, limit, error)
}

fn recovery(enemy: Opponent) -> bool {
    matches!(enemy.status, status::ATTACK..=status::ATTACK_AIR
        | status::LANDING_ATTACK_AIR | status::DAMAGE..=status::DAMAGE_FALL
        | status::CATCH | status::CATCH_DASH | status::CATCH_TURN)
}

fn ground_step(
    config: Config, c: GameplayContext, enemy: Opponent, pressure: &mut Pressure,
) -> Option<[f32; 2]> {
    if c.situation != situation::GROUND || !c.can_control
        || enemy.situation == situation::CLIFF
        || matches!(enemy.status, status::ESCAPE..=status::ESCAPE_AIR_SLIDE)
    {
        return None;
    }
    let limit = c.walk_stick.filter(|v| (0. ..=1.).contains(v) && *v > 0.)?;
    let gap = forecast_gap(config, c, enemy)?;
    let direction = side(c, enemy);
    let horizon = config.escape_frames + c.input_delay;
    let height = config.engagement_height;
    let distance = (enemy.position[0] - c.position[0]).abs();
    if proximity_entry(c, enemy, horizon, [distance + 1., height]).is_none() {
        return None;
    }
    let floor = config.guard_distance();
    let inward = c.velocity[0] * direction;
    // An active guard owns the controller before spacing is sampled. When
    // guard is unavailable, only back off a known strike inside the gap.
    if c.shield_threat && (enemy.attack_active != Some(true) || gap >= floor) {
        return None;
    }
    if gap < floor {
        pressure.holding = true;
        // The approach forecast assumes continued motion. If simply letting
        // go will stop us outside reach, avoid a needless turn or dash back.
        let closing = (-enemy.velocity[0] * direction).max(0.);
        let stop = inward * c.input_delay + inward * inward / (2. * c.ground_brake?);
        if inward > 0. && distance - closing * horizon - stop >= floor {
            return None;
        }
        return Some([retreat_step(config, c, enemy, gap), 0.]);
    }
    // Never chase a predicted landing, run through a turn, or reverse an
    // outward slide. Reacquire a walk only from a controllable ground pose.
    if !matches!(c.status, status::WAIT | status::WALK)
        || enemy.situation != situation::GROUND || inward < 0.
    {
        pressure.holding = true;
        return None;
    }
    let opening = enemy.attack_active == Some(false) && enemy.vulnerable
        && enemy.vulnerable_in == Some(0.)
        && enemy.actionable_in.is_some_and(|frames| frames.is_finite() && frames > horizon + 1.)
        && recovery(enemy);
    // Stop near reach, then require real separation before walking back in.
    // Apply both thresholds to the same forecast, including input delay.
    let band = if opening || config.cornered { 1. }
        else { 1. + (1. - config.pressure) * 4. };
    if gap <= floor + band {
        pressure.holding = true;
        return None;
    }
    if pressure.holding && gap <= floor + band + 2. { return None; }
    if config.pressure == 0.
        || config.approach == 0. || config.engagement_range == 0.
        || !c.safe_ground[usize::from(direction > 0.)]
        || enemy.attack_active != Some(false)
        || !enemy.vulnerable || enemy.vulnerable_in != Some(0.)
        || !enemy.actionable_in.is_some_and(|frames| frames.is_finite() && frames >= 0.)
        || !opening && !matches!(enemy.status, status::WAIT..=status::TURN_RUN_BRAKE
            | status::SQUAT..=status::SQUAT_RV | status::GUARD_ON | status::GUARD)
    {
        return None;
    }
    pressure.holding = false;
    let strength = walk_strength(config, limit.min(config.approach), gap - floor - band);
    (strength > 0.).then_some([direction * strength, 0.])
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
    if c.situation == situation::GROUND {
        let moving = if intended_stick[0].abs() > 0.2 { intended_stick[0] } else { c.velocity[0] };
        let unsafe_floor = moving.abs() > 0.2 && !c.safe_ground[usize::from(moving > 0.)];
        // Neutral is the only automatic ground response to an unsafe edge.
        // Shield can handle incoming strikes through its separate policy.
        return unsafe_floor.then(|| Output {
            controller: ControllerOutput {
                owned: LEFT_AXES,
                stick: Some([0.; 2]),
                ..ControllerOutput::NONE
            },
            emergency_retreat: true,
            ..Output::default()
        });
    }
    target.filter(|enemy| incoming_contact && valid_target(enemy))
        .map(|enemy| Output {
            emergency_retreat: true,
            ..movement([air_drift(config, c, enemy)[0], intended_stick[1]])
        })
}

fn retreat_needed(config: Config, c: GameplayContext, enemy: Opponent, already_drifting: bool) -> bool {
    let exit_padding = if already_drifting { 2. } else { 0. };
    let reach = config.threat_reach.map_or(config.engagement_range, |v| v + config.margin);
    let range = (config.minimum_distance.max(reach) + exit_padding)
        .next_down().max(0.);
    proximity_entry(c, enemy, config.escape_frames + c.input_delay, [range, config.engagement_height])
        .is_some()
}

type AttackContact = crate::shared::observations::gameplay::ContactEstimate;

// Zero keeps automatic selection. Explicit moves never fall back to a
// different tilt or aerial when the chosen attack is unavailable.
fn fixed_aim(config: Config, c: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    if c.situation == situation::AIR {
        match config.aerial {
            1 => Some([side(c, enemy), 0.]),
            2 => Some([c.facing.signum(), 0.]),
            3 => Some([-c.facing.signum(), 0.]),
            4 => Some([0., 1.]),
            5 => Some([0., -1.]),
            _ => None,
        }
    } else {
        match config.poke {
            1 => Some([side(c, enemy), 0.]),
            2 => Some([0., -1.]),
            3 => Some([0., 1.]),
            _ => None,
        }
    }
}

fn select_attack(
    config: Config,
    c: GameplayContext,
    enemy: Opponent,
    accept: impl Fn(AttackContact) -> bool,
) -> Option<[f32; 2]> {
    if let Some(direction) = fixed_aim(config, c, enemy) {
        return attack_contact(config, c, enemy, direction).is_some_and(accept).then_some(direction);
    }
    let [x, y] = [enemy.position[0] - c.position[0], enemy.position[1] - c.position[1]];
    let horizontal = [if x.abs() <= 0.001 { c.facing.signum() } else { x.signum() }, 0.];
    let vertical = [0., if y < 0. { -1. } else { 1. }];
    let (first, second) = if y.abs() > x.abs() { (vertical, horizontal) } else { (horizontal, vertical) };
    if recovery(enemy) && enemy.actionable_in.is_some_and(|frames| frames > 0.) {
        // Resolve each candidate at its own active spans. Prefer first contact,
        // then the shorter remaining commitment, then the natural aim axis.
        return [first, second, [-first[0], -first[1]], [-second[0], -second[1]]]
            .into_iter().filter_map(|direction| {
                let hit = attack_contact(config, c, enemy, direction)?;
                if !accept(hit) { return None; }
                let data = crate::fighters::fighter_data::named_move(
                    config.fighter_kind, move_name(c, direction))?;
                let end = if c.situation == situation::AIR {
                    data.landing_lag.or(data.total)
                } else {
                    data.total
                };
                Some((direction, hit.in_frames, end.unwrap_or(u16::MAX)))
            }).min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2))).map(|best| best.0);
    }
    if c.situation == situation::GROUND && enemy.situation == situation::GROUND
        && y.abs() <= 1. && x * c.facing > 0.
    {
        let down = [0., -1.];
        let prefer_low = config.fighter_kind == crate::fighters::fighter_kinds::KIRBY;
        let timed = enemy.actionable_in.is_some_and(|frames| frames > 0.);
        if prefer_low || timed {
            if let Some(low) = attack_contact(config, c, enemy, down).filter(|v| accept(*v)) {
                if timed && attack_contact(config, c, enemy, horizontal)
                    .is_some_and(|v| accept(v) && (v.in_frames < low.in_frames
                        || !prefer_low && v.in_frames == low.in_frames))
                {
                    return Some(horizontal);
                }
                return Some(down);
            }
        }
    }
    // Prefer the axis toward the opponent. Check the opposite side as a
    // fallback when their trajectory takes them through the fighter.
    [first, [-first[0], -first[1]], second, [-second[0], -second[1]]]
        .into_iter()
        .find(|&direction| attack_contact(config, c, enemy, direction).is_some_and(&accept))
}

/// Neutral wall-out attacks do not prove a guaranteed punish.
pub fn can_intercept(config: Config, c: GameplayContext, enemy: Opponent) -> bool {
    valid_context(config, c) && valid_target(&enemy) && enemy.attack_active != Some(true)
        && select_attack(config, c, enemy, |contact| {
            crate::shared::observations::gameplay::PunishOpportunity::from_opponent(
                enemy, contact, c.input_delay,
            ).within_known_opening()
        }).is_some()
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
    if !ready(c, direction) || config.engagement_range <= 0.
        || fixed_aim(config, c, enemy).is_some_and(|aim| aim != direction)
        || config.threat_reach.is_some() && !recovery(enemy)
            && !crate::policies::reaction_rules::automatic_start_status(enemy.status)
            && !crate::fighters::native_states::jump_or_fall(enemy.status)
        || enemy.attack_active != Some(false)
        || enemy.situation == situation::CLIFF
        || c.shield_threat
        || matches!(enemy.status, status::GUARD_ON..=status::GUARD_DAMAGE
            | status::ESCAPE..=status::ESCAPE_AIR_SLIDE)
    {
        return None;
    }
    let vulnerable_from = if enemy.vulnerable {
        enemy.vulnerable_in.unwrap_or(0.)
    } else {
        enemy.vulnerable_in?
    };
    if !vulnerable_from.is_finite() || vulnerable_from < 0.
        || !enemy.vulnerable && vulnerable_from == 0.
    {
        return None;
    }
    let neutral = crate::policies::reaction_rules::automatic_start_status(enemy.status)
        || crate::fighters::native_states::jump_or_fall(enemy.status);
    let wall_out = neutral && enemy.vulnerable_in == Some(0.)
        && enemy.attack_active == Some(false)
        && enemy.actionable_in == Some(0.);
    if wall_out && config.pressure == 0. { return None; }
    // A grounded neutral poke is an intercept. Standing in range, walking
    // toward a stationary target or watching them retreat isn't a whiff.
    let ground_wall = wall_out && c.situation == situation::GROUND
        && enemy.situation == situation::GROUND;
    if ground_wall && (enemy.velocity[0] * side(c, enemy) >= 0.
        || forecast_gap(config, c, enemy)? < config.guard_distance())
    {
        return None;
    }
    let mut bounds = attack_bounds(config, c.situation, direction);
    if c.situation == situation::GROUND && config.poke == 2 {
        // A down tilt cannot turn behind us or cover an overhead target.
        if side(c, enemy) * c.facing < 0. { return None; }
        bounds[0][usize::from(c.facing < 0.)] = 0.;
        let low = config.engagement_height.min(4.);
        bounds[1] = [-low, low];
    }
    let eligible = |time: f32| {
        let contact = ContactEstimate::new(time, ContactConfidence::Estimated)?;
        let opportunity = crate::shared::observations::gameplay::PunishOpportunity::from_opponent(
            enemy, contact, c.input_delay,
        );
        if !wall_out && !opportunity.within_known_opening() {
            return None;
        }
        let offset = projected_offset(c, enemy, contact.in_frames)?;
        if ground_wall && offset[0] * side(c, enemy) < config.guard_distance() {
            return None;
        }
        inside_bounds(offset, bounds).then_some(contact)
    };
    let data = crate::fighters::fighter_data::named_move(config.fighter_kind, move_name(c, direction))?;
    data.active.iter().filter_map(|span| {
        // Inclusive integer active frames occupy [first, last + 1).
        let first = f32::from(span.first) + c.input_delay;
        let end = f32::from(span.last) + 1. + c.input_delay;
        let start = first.max(vulnerable_from);
        let stop = end.min(120.).min(if wall_out { end } else { enemy.actionable_in? });
        Motion::player(&c).search(Motion::target(&enemy), bounds, start, stop, |time| {
            if time >= end { return None; }
            eligible(time)
        })
    }).min_by(|a, b| a.in_frames.total_cmp(&b.in_frames))
}

fn attack_bounds(config: Config, situation: i32, direction: [f32; 2]) -> [[f32; 2]; 2] {
    let vertical = direction[1] > 0. || situation == situation::AIR && direction[1] < 0.;
    let reach = if vertical {
        [config.engagement_height, config.engagement_range]
    } else {
        [config.engagement_range, config.engagement_height]
    };
    std::array::from_fn(|axis| {
        [if direction[axis] > 0. { 0. } else { -reach[axis] },
         if direction[axis] < 0. { 0. } else { reach[axis] }]
    })
}

fn inside_bounds(offset: [f32; 2], bounds: [[f32; 2]; 2]) -> bool {
    offset.into_iter().zip(bounds)
        .all(|(value, [low, high])| (low..=high).contains(&value))
}

/// Earliest entry into both proximity axes in the same moment. Ranking and
/// retreat share the attack forecast's relative velocity and aerial gravity.
pub fn proximity_entry(c: GameplayContext, enemy: Opponent, horizon: f32, reach: [f32; 2]) -> Option<f32> {
    if !reach.iter().all(|v| v.is_finite() && *v >= 0.) || !horizon.is_finite() {
        return None;
    }
    let bounds = reach.map(|axis| [-axis, axis]);
    if !c.input_delay.is_finite() || c.input_delay < 0. { return None; }
    Motion::player(&c).entry(Motion::target(&enemy), bounds, 0., horizon.min(120.))
}

fn projected_offset(c: GameplayContext, enemy: Opponent, horizon: f32) -> Option<[f32; 2]> {
    if !c.input_delay.is_finite() || c.input_delay < 0. { return None; }
    Motion::player(&c).offset_to(Motion::target(&enemy), horizon)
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

fn valid_context(config: Config, c: GameplayContext) -> bool {
    c.gameplay
        && matches!(c.situation, situation::GROUND | situation::AIR)
        && [
            config.minimum_distance,
            config.margin,
            config.bait_interval,
            config.engagement_range,
            config.engagement_height,
            config.escape_frames,
            c.input_delay,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
        && config.threat_reach.is_none_or(|reach| reach.is_finite() && reach >= 0.)
        && config.poke <= 3 && config.aerial <= 5
        && [config.walk_min, config.air_retreat_stick, config.approach, config.pressure]
            .into_iter().all(|v| (0. ..=1.).contains(&v))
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
        && e.motion.is_none_or(|motion| motion.frame.is_finite() && motion.frame >= 0.)
}

#[cfg(test)]
#[path = "../../../tests/unit/policy_auto_spacing.rs"]
mod tests;
