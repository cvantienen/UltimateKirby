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
    pub air_retreat_stick: f32,
    pub escape_frames: f32,
}
impl Config {
    pub(crate) const BASE: Self = Self {
        minimum_distance: 15.,
        fighter_kind: -1,
        engagement_range: 20.,
        engagement_height: 12.,
        air_retreat_stick: 1.,
        escape_frames: 4.,
    };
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

#[derive(Default)]
pub struct Spacing {
    tick: Option<i64>,
    output: Output,
    delivered_tick: Option<i64>,
    release_tick: Option<i64>,
    aim: Option<(u32, i32, [f32; 2])>,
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
            policy.aim = None;
            policy.stopped = context.stopped;
        }
    }

    /// Clears proposals without forgetting a delivered attack's release obligation.
    pub fn suspend_for_manual(&mut self) {
        self.output = Output::default();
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

        if c.stopped {
            return self.output;
        }
        let airborne = c.situation == situation::AIR;
        let target = target.filter(valid_target);
        self.air_retreating = airborne && target.is_some_and(|enemy| {
            retreat_needed(config, c, enemy, self.air_retreating)
        });
        let releasing = self.delivered_tick.is_some_and(|press| {
            self.release_tick.is_none_or(|release| release <= press || tick <= release)
        });
        let attack = target.and_then(|enemy| {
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
        } else if releasing || drift.is_some() {
            quiet_output(drift.unwrap_or([0.; 2]), false)
        } else {
            Output::default()
        };
        self.output
    }
}

const LEFT_AXES: u32 = crate::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS;
const AIM_AXES: u32 = LEFT_AXES | crate::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS;

fn quiet_output(stick: [f32; 2], emergency: bool) -> Output {
    Output {
        controller: ControllerOutput {
            owned: AIM_AXES | MAPPER_A,
            stick: Some(stick),
            ..ControllerOutput::NONE
        },
        emergency_retreat: emergency,
        ..Output::default()
    }
}

fn air_drift(config: Config, c: GameplayContext, enemy: Opponent) -> [f32; 2] {
    let gap = enemy.position[0] - c.position[0];
    let side = if gap.abs() > 0.001 {
        gap.signum()
    } else if enemy.velocity[0] != c.velocity[0] {
        (enemy.velocity[0] - c.velocity[0]).signum()
    } else {
        c.facing.signum()
    };
    [-side * config.air_retreat_stick, 0.]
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
        .map(|enemy| quiet_output(air_drift(config, c, enemy), true))
}

fn retreat_needed(config: Config, c: GameplayContext, enemy: Opponent, already_drifting: bool) -> bool {
    let exit_padding = if already_drifting { 2. } else { 0. };
    let range = (config.minimum_distance.max(config.engagement_range) + exit_padding)
        .next_down().max(0.);
    proximity_entry(c, enemy, config.escape_frames + c.input_delay, [range, config.engagement_height])
        .is_some()
}

type AttackContact = crate::shared::observations::gameplay::ContactEstimate;

fn select_attack(
    config: Config,
    c: GameplayContext,
    enemy: Opponent,
    accept: impl Fn(AttackContact) -> bool,
) -> Option<[f32; 2]> {
    let [x, y] = [enemy.position[0] - c.position[0], enemy.position[1] - c.position[1]];
    let horizontal = [if x.abs() <= 0.001 { c.facing.signum() } else { x.signum() }, 0.];
    let vertical = [0., if y < 0. { -1. } else { 1. }];
    let (first, second) = if y.abs() > x.abs() { (vertical, horizontal) } else { (horizontal, vertical) };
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
        || enemy.attack_active == Some(true)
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
    let bounds = attack_bounds(config, c.situation, direction);
    let eligible = |time: f32| {
        let contact = ContactEstimate::new(time, ContactConfidence::Estimated)?;
        let opportunity = crate::shared::observations::gameplay::PunishOpportunity::from_opponent(
            enemy, contact, c.input_delay,
        );
        if !wall_out && !opportunity.within_known_opening() {
            return None;
        }
        let offset = projected_offset(c, enemy, contact.in_frames)?;
        inside_bounds(offset, bounds).then_some(contact)
    };
    let data = crate::fighters::fighter_data::named_move(config.fighter_kind, move_name(c, direction))?;
    data.active.iter().filter_map(|span| {
        // Inclusive integer active frames occupy [first, last + 1).
        let first = f32::from(span.first) + c.input_delay;
        let end = f32::from(span.last) + 1. + c.input_delay;
        let start = first.max(vulnerable_from);
        let stop = end.min(120.).min(if wall_out { end } else { enemy.actionable_in? });
        continuous_range_contact(c, enemy, bounds, start, stop, |time| {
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
    continuous_range_contact(c, enemy, bounds, 0., horizon.min(120.), |time| {
        inside_bounds(projected_offset(c, enemy, time)?, bounds).then_some(time)
    })
}

/// Partition the forecast at terminal-speed changes and configured range crossings.
/// Within each partition membership is constant; these are not native hitboxes.
fn continuous_range_contact<T>(
    c: GameplayContext, enemy: Opponent, bounds: [[f32; 2]; 2],
    start: f32, stop: f32,
    eligible: impl Fn(f32) -> Option<T>,
) -> Option<T> {
    if !start.is_finite() || !stop.is_finite() || start < 0. || start > stop
        || !bounds.iter().all(|[low, high]| low.is_finite() && high.is_finite() && low <= high) {
        return None;
    }
    projected_offset(c, enemy, start)?;
    if let Some(contact) = eligible(start) {
        return Some(contact);
    }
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
                let constant = constant - f64::from(bound);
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

fn projected_offset(c: GameplayContext, enemy: Opponent, horizon: f32) -> Option<[f32; 2]> {
    if !c.input_delay.is_finite() || c.input_delay < 0. || !horizon.is_finite() || !(0.0..=240.).contains(&horizon)
        || !c.velocity.iter().chain(enemy.velocity.iter()).all(|v| v.is_finite()) { return None; }
    let current = [enemy.position[0] - c.position[0], enemy.position[1] - c.position[1]];
    let displacement =
        |velocity: [f32; 2], air: Option<crate::shared::observations::gameplay::AirPhysics>| {
            let y = if let Some(air) = air.and_then(|a| {
                crate::shared::observations::gameplay::AirPhysics::new(a.gravity, a.terminal_speed)
            }) {
                air.vertical_offset(velocity[1], horizon)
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

fn valid_context(config: Config, c: GameplayContext) -> bool {
    c.gameplay
        && matches!(c.situation, situation::GROUND | situation::AIR)
        && [
            config.minimum_distance,
            config.engagement_range,
            config.engagement_height,
            config.escape_frames,
            c.input_delay,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
        && (0. ..=1.).contains(&config.air_retreat_stick)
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
