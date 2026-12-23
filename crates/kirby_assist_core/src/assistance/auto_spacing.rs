//! Intercept reachable targets first, otherwise scale movement on supported ground.
use crate::shared::observations::trajectory::Motion;
use crate::fighters::native_states::{self, situation, status};
use crate::shared::native_input::{self, MAPPER_A};
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub tilt_stick: bool,
    pub poke: u8,
    pub aerial: u8,
    pub fighter_kind: i32,
    pub engagement_range: f32,
    pub engagement_height: f32,
}
impl Config {
    pub(crate) const BASE: Self = Self {
        tilt_stick: true, poke: 0, aerial: 0, fighter_kind: -1,
        engagement_range: 20., engagement_height: 12.,
    };
}
impl Default for Config {
    fn default() -> Self { Self::BASE }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Output {
    pub controller: ControllerOutput,
    pub right_stick: [f32; 2],
    pub attack: bool,
    pub dashing: bool,
}

#[derive(Default)]
pub struct Spacing {
    tick: Option<i64>,
    output: Output,
    delivered_tick: Option<i64>,
    release_tick: Option<i64>,
    press_clock: Option<(i64, crate::shared::timing::NativeAttempt)>,
    aim: Option<(u32, i32, [f32; 2])>,
    stopped: bool,
    walk_caps: [f32; 2],
    planned_x: f32,
}

pub type Runtime = Spacing;

impl Spacing {
    pub const fn new() -> Self {
        Self {
            tick: None, delivered_tick: None, release_tick: None, press_clock: None,
            aim: None, stopped: false, walk_caps: [0.; 2], planned_x: 0.,
            output: Output {
                controller: ControllerOutput::NONE, right_stick: [0.; 2], attack: false, dashing: false,
            },
        }
    }
    pub fn output(&self) -> Output { self.output }
    pub fn evaluate(&mut self, tick: i64, config: Config, context: GameplayContext, target: Option<Opponent>) {
        // Held spacing reserves neutral too, but never buffers inputs through
        // native recovery, hitstop, capture or unavailable air transitions.
        let can_move = context.can_control && crate::manual_controls::turbo_movement_allowed(
            context.status, context.situation, context.stopped,
        ) || context.situation == situation::AIR && context.can_air_attack;
        if !self.update(tick, config, context, target) || !can_move || config.engagement_range <= 0. {
            self.suspend_for_manual();
            return;
        }
        self.planned_x = self.output.controller.stick.unwrap_or_default()[0];
        self.output.controller.stick.get_or_insert([0.; 2]);
        if context.situation != situation::GROUND || context.shield_threat || self.output.dashing
            || self.output.controller.owned & MAPPER_A != 0 { return; }
        let Some(limit) = walk_limit(context) else { return; };
        self.walk_caps = context.safe_ground.map(|safe| if safe { limit } else { 0. });
        if let Some(enemy) = target {
            let toward = side(context, enemy);
            if !valid_target(&enemy) || !prediction_known(context, enemy) || toward.abs() != 1. {
                self.walk_caps = [0.; 2];
            } else if in_retreat_range(config, context, enemy)
                || proximity_entry(context, enemy, context.input_delay + 1.,
                    [config.engagement_range, config.engagement_height]).is_some()
            {
                self.walk_caps[usize::from(toward > 0.)] = 0.;
            }
        }
    }

    /// Reapply the current physical axis on each poll, preserving automatic retreats.
    pub fn steer(&mut self, x: f32) {
        if self.walk_caps == [0.; 2] { return; }
        let limit = self.walk_caps[usize::from(x > 0.)];
        let axis =
            if x.is_finite() && x.abs() >= 0.2 && limit > 0. { x.clamp(-limit, limit) } else { self.planned_x };
        self.output.controller.stick = Some([axis, 0.]);
    }

    /// Discard proposals without forgetting a mapped attack's release obligation.
    pub fn suspend_for_manual(&mut self) {
        self.walk_caps = [0.; 2];
        self.output = Output::default();
        self.aim = None;
    }
    pub fn acknowledge(&mut self, tick: i64, mapped_buttons: u32) {
        let delivered = if self.output.attack {
            mapped_buttons & native_input::MAPPED_ATTACK != 0
        } else {
            mapped_buttons & native_input::MAPPED_ATTACK_HOLD_BITS == 0
        };
        if delivered {
            self.mapped(tick);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn mapped(&mut self, tick: i64) {
        if !self.stopped && self.tick == Some(tick) && self.output.controller.owned & MAPPER_A != 0 {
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
        context: GameplayContext,
        target: Option<Opponent>,
    ) -> Output {
        if held {
            self.update(tick, config, context, target);
        } else {
            self.reset();
        }
        self.output
    }

    // Advance the delivery clock even when this observation can't issue inputs.
    fn update(&mut self, tick: i64, config: Config, context: GameplayContext, target: Option<Opponent>) -> bool {
        if !context.gameplay {
            self.reset();
            return false;
        }
        self.walk_caps = [0.; 2];
        if self.tick.is_some_and(|previous| tick < previous) {
            self.reset();
        }
        if !valid_context(config, context) {
            // A missing pose invalidates aim, not the release owed for a mapped press.
            self.aim = None;
            self.output = Output::default();
            return false;
        }
        let repeated_poll = self.tick == Some(tick);
        self.tick = Some(tick);
        self.stopped = context.stopped;
        let target = target.filter(valid_target);
        let previous_attack = self.output.attack.then_some(self.aim).flatten();
        self.aim = None;
        self.output = Output::default();

        // A mapped release alone does not tell us whether the game has
        // processed the press. Duplicate controller polls cost no game time.
        let mut waiting = false;
        if let Some((press, clock)) = self.press_clock.as_mut() {
            if self.delivered_tick == Some(*press) {
                clock.advance_pause(context, target, 120);
                waiting = !clock.expired && clock.elapsed() < context.input_delay + 1.;
            }
            if !waiting && *press != tick {
                self.press_clock = None;
            }
        }
        if context.stopped || !input_available(config.fighter_kind, context.status, context.situation, context.reaction_remaining) {
            return false;
        }
        let releasing = self.delivered_tick.is_some_and(|press| {
            self.release_tick.is_none_or(|release| release <= press || tick <= release)
        });
        let attack = target.filter(|_| !waiting || repeated_poll).and_then(|enemy| {
            if releasing { return None; }
            if repeated_poll {
                let (id, situation, direction) = previous_attack?;
                return (enemy.id == id && context.situation == situation
                    && attack_contact(config, context, enemy, direction).is_some()).then_some(direction);
            }
            select_attack(config, context, enemy)
        });
        if previous_attack.is_some() && repeated_poll && attack.is_none() && !releasing {
            return true;
        }
        self.output = if let Some(direction) = attack {
            if !repeated_poll {
                let mut clock = crate::shared::timing::NativeAttempt::new();
                clock.advance_pause(context, target, 120);
                self.press_clock = Some((tick, clock));
            }
            self.aim = target.map(|enemy| (enemy.id, context.situation, direction));
            // Use the same tilt axis as the sequence timing resolver when
            // the C-stick is mapped to smash. Keep aerial direction independent.
            let left_tilt = context.situation == situation::GROUND && !config.tilt_stick;
            let mut controller = release_output().controller;
            controller.requested = MAPPER_A;
            if left_tilt {
                controller.owned |= native_input::MAPPER_LEFT_STICK_DIRECTIONS;
                controller.stick = Some(direction.map(|axis| axis * 0.6));
            } else if context.situation == situation::GROUND && context.walk_stick.is_some() {
                controller.stick = Some([0.; 2]);
            }
            Output {
                controller,
                right_stick: if left_tilt { [0.; 2] } else { direction },
                attack: true,
                dashing: false,
            }
        } else {
            let mut output = if releasing { release_output() } else { Output::default() };
            // Don't dash away between a poke and its release just because
            // the opponent is closing. A new threat still permits retreat.
            let movement = target.filter(|enemy| !(waiting || releasing) || !quiet_ground(context, *enemy));
            if let Some(stick) = movement.and_then(|enemy| adjust_spacing(config, context, enemy)) {
                output.dashing = walk_limit(context).is_some_and(|walk| stick[0].abs() > walk);
                output.controller.stick = Some(stick);
                output.controller.owned |= native_input::MAPPER_LEFT_STICK_HORIZONTAL;
            }
            output
        };
        true
    }
}

// Stay outside estimated enemy reach when possible. Against longer weapons
// keep a narrow tip window instead of making every neutral poke impossible.
fn tip(config: Config, context: GameplayContext) -> f32 {
    let minimum = config.engagement_range * 0.8;
    context.spacing_reach.map_or(minimum, |reach| {
        minimum.max((reach + 1.).min(config.engagement_range * 0.95))
    })
}

pub fn in_retreat_range(config: Config, context: GameplayContext, enemy: Opponent) -> bool {
    let reach = context.spacing_reach.unwrap_or(config.engagement_range);
    if !context.can_control || !crate::manual_controls::turbo_movement_allowed(context.status, context.situation, context.stopped)
        || !valid_target(&enemy)
    {
        return false;
    }
    // Measured contact from the selected fighter outranks estimated reach.
    context.shield_threat || reach.is_finite() && reach > 0.
        && proximity_entry(context, enemy, context.input_delay + 4.,
            [(reach + 1.).max(tip(config, context)), config.engagement_height]).is_some()
}

fn open_neutral(enemy: Opponent) -> bool {
    (crate::policies::reaction_rules::automatic_start_status(enemy.status)
        || native_states::jump_or_fall(enemy.status))
        && enemy.vulnerable && enemy.vulnerable_in == Some(0.)
        && enemy.attack_active == Some(false) && enemy.actionable_in == Some(0.)
}

fn quiet_ground(context: GameplayContext, enemy: Opponent) -> bool {
    enemy.situation == situation::GROUND && open_neutral(enemy) && !context.shield_threat
        && !matches!(enemy.status, status::GUARD_ON..=status::GUARD_DAMAGE)
}

// Return signed direction and whether a short, minimum-speed step is enough.
// The reader uses this same decision to gate native ground and walk queries.
pub fn walk_adjustment(config: Config, context: GameplayContext, enemy: Opponent) -> Option<(f32, bool)> {
    let toward = side(context, enemy);
    if toward.abs() != 1. { return None; }
    let gap = (enemy.position[0] - context.position[0]).abs();
    let range = config.engagement_range;
    let step = range * 0.1;
    if in_retreat_range(config, context, enemy) {
        if quiet_ground(context, enemy) && (enemy.velocity[0] - context.velocity[0]) * toward >= 0. {
            let distance = tip(config, context);
            let future = projected_offset(context, enemy, context.input_delay + 1.)?[0] * toward;
            if future >= distance { return None; }
            return Some((-toward, distance - gap <= step));
        }
        return Some((-toward, false));
    }
    // Correct a small overshoot, never chase a retreating or armed opponent.
    let reach = context.spacing_reach?;
    let forward = ready(context, [toward, 0.]);
    let low = toward * context.facing > 0. && ready(context, [0., -1.]);
    let can_poke = match config.poke {
        0 => forward || low,
        1 => forward,
        2 => low,
        _ => false,
    };
    if !can_poke || context.situation != situation::GROUND || !context.can_control || context.stopped
        || !matches!(context.status, status::WAIT | status::WALK | status::WALK_BRAKE | status::TURN)
        || !valid_target(&enemy) || !quiet_ground(context, enemy)
        || !(reach > 0. && reach + 1. < range)
        || !(gap > range && gap <= range + step * 2.)
        || enemy.velocity[0] * toward > 0.
    {
        return None;
    }
    let [x, y] = projected_offset(context, enemy, context.input_delay + 2.)?;
    let height = if config.poke == 2 || !forward {
        config.engagement_height.min(4.)
    } else {
        config.engagement_height
    };
    (x * toward > range && y.abs() <= height).then_some((toward, true))
}

fn walk_limit(context: GameplayContext) -> Option<f32> {
    context.walk_stick.filter(|v| v.is_finite() && *v > 0. && *v < 1.)
}

/// Interpolate within native walk limits before crossing the dash threshold.
/// Only a verified extended floor path may admit the faster axis.
pub fn retreat_axis(context: GameplayContext, enemy: Opponent, direction: f32, limits: (f32, f32)) -> Option<f32> {
    let (slow, walk) = limits;
    if !(slow > 0. && slow <= walk && walk < 1.) { return None; }
    let reach = context.spacing_reach?;
    if !context.can_control || context.stopped || context.situation != situation::GROUND
        || !(status::WAIT..=status::TURN_RUN_BRAKE).contains(&context.status)
        || direction.abs() != 1. || direction != -side(context, enemy)
        || !context.safe_ground[usize::from(direction > 0.)] || !valid_target(&enemy)
        || !reach.is_finite() || reach <= 0. || !(0.0..=12.).contains(&context.input_delay)
    {
        return None;
    }
    let approach = enemy.velocity[0] * direction;
    let closing = approach - context.velocity[0] * direction;
    if !closing.is_finite() || approach <= 0. || closing <= 0. { return None; }
    let pressure = closing * (4. + context.input_delay) / reach;
    if pressure < 0.4 {
        let gap = (enemy.position[0] - context.position[0]).abs();
        let intrusion = ((reach - gap) / reach).clamp(0., 1.);
        let pace = (pressure / 0.4).max(intrusion);
        return Some(direction * (slow + (walk - slow) * pace).min(walk));
    }
    let dash = ((walk * 127.).round() + 1.) / 127.;
    let strength = dash + (1. - dash) * ((pressure - 0.4) / 0.4).min(1.);
    Some(direction * strength.min(1.))
}

fn adjust_spacing(config: Config, context: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    let walk = walk_limit(context)?;
    let (direction, _) = walk_adjustment(config, context, enemy)?;
    if !context.safe_ground[usize::from(direction > 0.)] { return None; }
    let axis = context.retreat_stick.filter(|x| x.signum() == direction && (walk..=1.).contains(&x.abs()));
    Some([axis.unwrap_or(direction * walk), 0.])
}

fn release_output() -> Output {
    Output { controller: ControllerOutput {
        owned: MAPPER_A | native_input::MAPPER_RIGHT_STICK_DIRECTIONS,
        ..ControllerOutput::NONE
    }, ..Output::default() }
}

fn side(context: GameplayContext, enemy: Opponent) -> f32 {
    let gap = enemy.position[0] - context.position[0];
    if gap.abs() > 0.001 {
        gap.signum()
    } else if enemy.velocity[0] != context.velocity[0] {
        (enemy.velocity[0] - context.velocity[0]).signum()
    } else {
        context.facing.signum()
    }
}

fn recovery(enemy: Opponent) -> bool {
    matches!(enemy.status, status::ATTACK..=status::ATTACK_AIR
        | status::LANDING_ATTACK_AIR | status::DAMAGE..=status::DAMAGE_FALL
        | status::CATCH | status::CATCH_DASH | status::CATCH_TURN)
}

// Zero keeps automatic selection. Explicit moves never fall back to a
// different tilt or aerial when the chosen attack is unavailable.
fn fixed_aim(config: Config, context: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    if context.situation == situation::AIR {
        match config.aerial {
            1 => Some([side(context, enemy), 0.]),
            2 => Some([context.facing.signum(), 0.]),
            3 => Some([-context.facing.signum(), 0.]),
            4 => Some([0., 1.]),
            5 => Some([0., -1.]),
            _ => None,
        }
    } else {
        match config.poke {
            1 => Some([side(context, enemy), 0.]),
            2 => Some([0., -1.]),
            3 => Some([0., 1.]),
            _ => None,
        }
    }
}

fn select_attack(config: Config, context: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    if let Some(direction) = fixed_aim(config, context, enemy) {
        return attack_contact(config, context, enemy, direction).is_some().then_some(direction);
    }
    let [x, y] = [enemy.position[0] - context.position[0], enemy.position[1] - context.position[1]];
    let horizontal = [if x.abs() <= 0.001 { context.facing.signum() } else { x.signum() }, 0.];
    let vertical = [0., if y < 0. { -1. } else { 1. }];
    let (first, second) = if y.abs() > x.abs() { (vertical, horizontal) } else { (horizontal, vertical) };
    if recovery(enemy) && enemy.actionable_in.is_some_and(|frames| frames > 0.) {
        // Resolve each candidate at its own active spans. Prefer first contact,
        // then the shorter remaining commitment, then the natural aim axis.
        return [first, second, [-first[0], -first[1]], [-second[0], -second[1]]]
            .into_iter().filter_map(|direction| {
                let hit = attack_contact(config, context, enemy, direction)?;
                Some((direction, hit.in_frames, hit.commitment))
            }).min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2))).map(|best| best.0);
    }
    if context.situation == situation::GROUND && enemy.situation == situation::GROUND
        && y.abs() <= 1. && x * context.facing > 0.
    {
        let down = [0., -1.];
        let prefer_low = crate::fighters::kirby::prefers_low_spacing(config.fighter_kind);
        let timed = enemy.actionable_in.is_some_and(|frames| frames > 0.);
        if prefer_low || timed {
            if let Some(low) = attack_contact(config, context, enemy, down) {
                if timed && attack_contact(config, context, enemy, horizontal)
                    .is_some_and(|v| v.in_frames < low.in_frames
                        || !prefer_low && v.in_frames == low.in_frames)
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
        .find(|&direction| attack_contact(config, context, enemy, direction).is_some())
}

struct AttackContact {
    in_frames: f32,
    commitment: u16,
}

fn attack_contact(
    config: Config,
    context: GameplayContext,
    enemy: Opponent,
    direction: [f32; 2],
) -> Option<AttackContact> {
    use crate::policies::opening::Contact;
    use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    if !ready(context, direction) || config.engagement_range <= 0.
        || !context.input_delay.is_finite() || context.input_delay < 0.
        || fixed_aim(config, context, enemy).is_some_and(|aim| aim != direction)
        || enemy.attack_active != Some(false)
        || enemy.situation == situation::CLIFF
        || context.shield_threat
        || matches!(enemy.status, status::GUARD_ON..=status::GUARD_DAMAGE
            | status::ESCAPE..=status::ESCAPE_AIR_SLIDE)
    {
        return None;
    }
    let vulnerable_from =
        if enemy.vulnerable { enemy.vulnerable_in.unwrap_or(0.) } else { enemy.vulnerable_in? };
    if !vulnerable_from.is_finite() || vulnerable_from < 0. || !enemy.vulnerable && vulnerable_from == 0. {
        return None;
    }
    let player = Motion::timed_player(&context)?;
    let target = Motion::timed_target(&enemy)?;
    let wall_out = open_neutral(enemy);
    let mut bounds = attack_bounds(config, context.situation, direction);
    if context.situation == situation::GROUND && direction[1] < 0. {
        // A down tilt cannot turn behind us or cover an overhead target.
        if side(context, enemy) * context.facing < 0. { return None; }
        bounds[0][usize::from(context.facing < 0.)] = 0.;
        let low = config.engagement_height.min(4.);
        bounds[1] = [-low, low];
    }
    let eligible = |time: f32| {
        let contact = ContactEstimate::new(time, ContactConfidence::Estimated)?;
        let opportunity = crate::shared::observations::gameplay::PunishOpportunity::from_opponent(
            enemy, contact, context.input_delay,
        );
        if !wall_out && !opportunity.within_known_opening() {
            return None;
        }
        let offset = player.offset_to(target, contact.in_frames)?;
        inside_bounds(offset, bounds).then_some(contact)
    };
    let airborne = context.situation == situation::AIR;
    let name = if airborne {
        Contact::aerial_move(direction, context.facing)
    } else {
        Contact::first_tilt(config.fighter_kind, direction)
    };
    let data = crate::fighters::fighter_data::named_move(config.fighter_kind, name)?;
    let hit = data.active.iter().filter_map(|span| {
        // Inclusive integer active frames occupy [first, last + 1).
        let first = f32::from(span.first) + context.input_delay;
        let end = f32::from(span.last) + 1. + context.input_delay;
        let start = first.max(vulnerable_from);
        let stop = end.min(120.).min(if wall_out { end } else { enemy.actionable_in? });
        player.search(target, bounds, start, stop, |time| {
            if time >= end { return None; }
            eligible(time)
        })
    }).min_by(|a, b| a.in_frames.total_cmp(&b.in_frames))?;
    let end = if airborne { data.landing_lag.or(data.total) } else { data.total };
    Some(AttackContact { in_frames: hit.in_frames, commitment: end.unwrap_or(u16::MAX) })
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
    offset.into_iter().zip(bounds).all(|(value, [low, high])| (low..=high).contains(&value))
}

/// Earliest entry into both proximity axes for ranking wall-out targets.
/// This estimate uses the attack forecast's relative velocity and aerial gravity.
pub fn proximity_entry(context: GameplayContext, enemy: Opponent, horizon: f32, reach: [f32; 2]) -> Option<f32> {
    if !reach.iter().all(|v| v.is_finite() && *v >= 0.) || !horizon.is_finite() {
        return None;
    }
    let bounds = reach.map(|axis| [-axis, axis]);
    if !context.input_delay.is_finite() || context.input_delay < 0. { return None; }
    Motion::timed_player(&context)?.entry(Motion::timed_target(&enemy)?, bounds, 0., horizon.min(120.))
}

fn projected_offset(context: GameplayContext, enemy: Opponent, horizon: f32) -> Option<[f32; 2]> {
    if !context.input_delay.is_finite() || context.input_delay < 0. { return None; }
    Motion::contact_offset(&context, &enemy, horizon)
}

/// Late ordinary airborne damage may accept fresh inputs, not resume an old tape.
/// Capture and fighter-specific forced states remain unavailable.
pub fn input_available(kind: i32, status: i32, situation: i32, remaining: Option<f32>) -> bool {
    let recovery = native_states::airborne_damage_input(status, situation, remaining);
    if recovery {
        !native_states::fighter_noncombat(kind, status) && !native_states::captured_or_scripted(status)
    } else {
        !native_states::fighter_sequence_interrupted(kind, status)
    }
}

fn ready(context: GameplayContext, direction: [f32; 2]) -> bool {
    !context.stopped
        && context.status != status::JUMP_SQUAT
        && context.facing.is_finite()
        && context.facing.abs() >= 0.5
        && if context.situation == situation::AIR {
            context.can_air_attack
        } else if direction[1] < 0. {
            context.can_down_tilt
        } else if direction[1] > 0. {
            context.can_up_tilt.unwrap_or(context.can_tilt)
        } else {
            context.can_forward_tilt.unwrap_or(context.can_tilt)
        }
}

fn prediction_known(context: GameplayContext, enemy: Opponent) -> bool {
    Motion::timed_player(&context).is_some() && Motion::timed_target(&enemy).is_some()
}

fn valid_context(config: Config, context: GameplayContext) -> bool {
    context.gameplay && matches!(context.situation, situation::GROUND | situation::AIR)
        && [config.engagement_range, config.engagement_height, context.input_delay]
            .into_iter().all(|v| v.is_finite() && v >= 0.)
        && config.poke <= 3 && config.aerial <= 5
        && context.position.iter().chain(context.velocity.iter()).all(|v| v.is_finite())
}

fn valid_target(e: &Opponent) -> bool {
    crate::policies::reaction_rules::automatic_target_available(e.status)
        && matches!(e.situation, situation::GROUND | situation::AIR)
        && e.position.iter().chain(e.velocity.iter()).all(|v| v.is_finite())
        && e.motion.is_none_or(|motion| {
            motion.frame.is_finite() && motion.frame >= 0. && motion.rate.is_finite() && motion.rate >= 0.
        })
}

#[cfg(test)]
#[path = "../../tests/unit/policy_auto_spacing.rs"]
mod tests;
