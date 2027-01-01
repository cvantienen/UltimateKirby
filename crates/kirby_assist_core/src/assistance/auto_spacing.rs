//! Walk within supported ground, use native move timing, and prefer measured attack volumes.
use crate::shared::observations::trajectory::{braking_distance, Motion};
use crate::fighters::fighter_data;
use crate::fighters::native_states::{self, situation, status};
use crate::shared::native_input::{self, MAPPER_A};
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Config {
    pub tilt_stick: bool,
    pub poke: u8,
    pub aerial: u8,
    pub fighter_kind: i32,
}
impl Config {
    pub(crate) const BASE: Self = Self {
        tilt_stick: true, poke: 0, aerial: 0, fighter_kind: -1,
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
}

// The current catalog has active windows, but no tilt or aerial geometry.
// Bounds must be specific to the fighter, move and oriented attack.
pub type Coverage = fn(i32, &str, [f32; 2], f32) -> Option<[[f32; 2]; 2]>;

/// One sampled, root-relative damage volume. Never mirror a pose or borrow another variant.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Strike {
    pub motion: u64,
    pub slot: u8,
    pub frame: u16,
    pub facing: f32,
    pub scale: f32,
    pub situation: i32,
    pub mask: u16,
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub radius: f32,
}

#[derive(Default)]
pub struct Spacing {
    coverage: Option<Coverage>,
    source: Option<(u64, u32, i32)>,
    strikes: Vec<Strike>,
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
            source: None, strikes: Vec::new(),
            coverage: None, tick: None, delivered_tick: None, release_tick: None, press_clock: None,
            aim: None, stopped: false, walk_caps: [0.; 2], planned_x: 0.,
            output: Output {
                controller: ControllerOutput::NONE, right_stick: [0.; 2], attack: false,
            },
        }
    }
    /// Supply a verified, move-specific resolver. Missing entries never inherit another move's bounds.
    pub fn with_coverage(coverage: Coverage) -> Self {
        Self { coverage: Some(coverage), ..Self::new() }
    }

    pub fn observe(&mut self, generation: u64, object: u32, kind: i32, strikes: &[Option<Strike>; 8]) {
        let source = (generation, object, kind);
        if self.source != Some(source) {
            if self.source.is_some() { self.reset(); }
            self.source = Some(source);
            self.strikes.clear();
        }
        // One complete read replaces the entire pose, including slots which disappeared.
        let mut batch = strikes.iter().flatten();
        let Some(first) = batch.next() else { return };
        let same_pose = |s: &Strike| s.motion == first.motion && s.frame == first.frame
            && s.facing == first.facing && s.situation == first.situation && s.scale == first.scale;
        if !batch.all(same_pose) { return; }
        self.strikes.retain(|old| !same_pose(old));
        if self.strikes.len() + strikes.iter().flatten().count() <= 256 {
            self.strikes.extend(strikes.iter().flatten().copied());
        }
    }

    pub fn output(&self) -> Output { self.output }
    pub fn evaluate(&mut self, tick: i64, config: Config, context: GameplayContext, target: Option<Opponent>) {
        // Held spacing reserves neutral too, but never buffers inputs through
        // native recovery, hitstop, capture or unavailable air transitions.
        let can_move = context.can_control && crate::manual_controls::turbo_movement_allowed(
            context.status, context.situation, context.stopped,
        ) || context.situation == situation::AIR && context.can_air_attack;
        if !self.update(tick, config, context, target) || (!can_move && !self.output.attack) {
            self.suspend_for_manual();
            return;
        }
        self.planned_x = self.output.controller.stick.unwrap_or_default()[0];
        self.output.controller.stick.get_or_insert([0.; 2]);
        if context.situation != situation::GROUND || context.shield_threat
            || self.output.controller.owned & MAPPER_A != 0 { return; }
        let Some(limit) = walk_limit(context) else { return; };
        self.walk_caps = context.safe_ground.map(|safe| if safe { limit } else { 0. });
        if let Some(enemy) = target {
            let toward = side(context, enemy);
            if !valid_target(&enemy) || !prediction_known(context, enemy) || toward.abs() != 1.
                || self.planned_x * toward < 0. {
                self.walk_caps = [0.; 2];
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

    /// Another assist can release our mapped poke while spacing is suspended.
    /// Only a later report with every attack bit up satisfies that obligation.
    pub fn observe_release(&mut self, tick: i64, mapped_buttons: u32) {
        if mapped_buttons & native_input::MAPPED_ATTACK_HOLD_BITS == 0
            && self.delivered_tick.is_some_and(|press| tick > press
                && self.release_tick.is_none_or(|release| release <= press))
        {
            self.release_tick = Some(tick);
        }
    }

    pub fn reset(&mut self) {
        *self = Self { coverage: self.coverage, source: self.source,
            strikes: std::mem::take(&mut self.strikes), ..Self::default() };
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
                    && attack_contact(self, config, context, enemy, direction).is_some()).then_some(direction);
            }
            select_attack(self, config, context, enemy)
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
            }
        } else {
            let mut output = if releasing { release_output() } else { Output::default() };
            // Keep the press/release pair neutral unless a new attack threatens us.
            let movement = target.filter(|enemy| !(waiting || releasing) || context.shield_threat
                || threatening(*enemy));
            if let Some(stick) = movement.and_then(|enemy| adjust_spacing(config, context, enemy)) {
                output.controller.stick = Some(stick);
                output.controller.owned |= native_input::MAPPER_LEFT_STICK_HORIZONTAL;
            }
            output
        };
        true
    }
}

fn neutral_motion(enemy: Opponent) -> bool {
    crate::assistance::reaction_rules::automatic_start_status(enemy.status)
        || native_states::jump_or_fall(enemy.status)
}

fn quiet_ground(context: GameplayContext, enemy: Opponent) -> bool {
    enemy.situation == situation::GROUND && neutral_motion(enemy) && enemy.vulnerable
        && enemy.attack_active != Some(true) && !context.shield_threat
        && !matches!(enemy.status, status::GUARD_ON..=status::GUARD_DAMAGE)
}

fn walk_limit(context: GameplayContext) -> Option<f32> {
    context.walk_stick.filter(|v| v.is_finite() && *v > 0. && *v < 1.)
}

// Project both measured hurtboxes, retaining posture offsets from the roots.
// This is a proximity estimate, never a substitute for a measured miss.
fn body_gap(context: GameplayContext, enemy: Opponent, time: f32) -> Option<[f32; 3]> {
    let own = context.spacing_self?;
    let (id, body, depth) = context.spacing_body?;
    if id != enemy.id { return None; }
    Motion::timed_player(&context)?.body_gap(own, depth, Motion::timed_target(&enemy)?, body, time)
}

fn attack_or_grab(status: i32) -> bool {
    matches!(status, status::ATTACK..=status::ATTACK_AIR | status::CATCH | status::CATCH_DASH | status::CATCH_TURN)
}

fn threatening(enemy: Opponent) -> bool {
    enemy.attack_active == Some(true) || attack_or_grab(enemy.status)
        && (enemy.attack_active.is_none() || !enemy.actionable_in.is_some_and(|t| t.is_finite() && t > 0.))
}

// Reserve delivery and startup before spending any recovery frames on walking.
fn can_step_in(config: Config, context: GameplayContext, enemy: Opponent, gap: f32) -> bool {
    let Some(end) = enemy.actionable_in else { return false };
    let speed = fighter_data::fighter(config.fighter_kind)
        .and_then(|f| f.numeric_stat("walkspeed.walkspeed")).filter(|v| v.is_finite() && *v > 0.);
    ["Forward Tilt", "Down Tilt", "Up Tilt"].into_iter().enumerate().any(|(i, name)| {
        if config.poke != 0 && config.poke as usize != i + 1 { return false; }
        let Some(data) = fighter_data::first_tilt(config.fighter_kind, name) else { return false };
        let Some(first) = data.active.iter().map(|span| span.first).min() else { return false };
        let time = end - context.input_delay - f32::from(first);
        let drift = enemy.velocity[0] * side(context, enemy);
        time > 1. && speed.is_none_or(|walk| gap + drift * (end - context.input_delay - 1.) <= walk * time)
    })
}

fn adjust_spacing(config: Config, context: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    let walk = walk_limit(context)?;
    let toward = side(context, enemy);
    if !context.can_control || context.situation != situation::GROUND || toward.abs() != 1.
        || !crate::manual_controls::turbo_movement_allowed(context.status, context.situation, context.stopped)
    { return None; }
    let step = |direction: f32, axis| {
        context.safe_ground[usize::from(direction > 0.)].then_some([direction * axis, 0.])
    };
    if context.shield_threat { return step(-toward, walk); }

    let [dx, gap, overlap] = body_gap(context, enemy, context.input_delay + 1.)?;
    if overlap <= 0. { return None; }
    let own = context.spacing_self?;
    let (_, body, _) = context.spacing_body?;
    let width = own.dimensions[0];
    let precision = |distance: f32| match context.walk_stick_min {
        Some(min) if min > 0. && min <= walk => (walk * distance / (2. * width)).clamp(min, walk),
        _ => walk,
    };
    let closing = -enemy.velocity[0] * toward;
    let crossing = dx * toward <= 0.;
    // Before a measured threat reaches us, leave room for a swing or rush.
    // Stop backing up once the projected gap is clear.
    if threatening(enemy) {
        let buffer = width.max(body.dimensions[0]) + closing.max(0.);
        if crossing || closing > 0. && gap <= buffer { return step(-toward, walk); }
        return if gap <= buffer { step(-toward, precision(buffer - gap)) } else { None };
    }
    if enemy.situation != situation::GROUND || !enemy.vulnerable
        || overlap < own.dimensions[1].min(body.dimensions[1]) * 0.5 { return None; }
    if quiet_ground(context, enemy) {
        if closing > 0. && (crossing || gap <= width) { return step(-toward, walk); }
        // Leave room to stop when the selected tilt transition is closed.
        let can_poke = fixed_aim(config, context, enemy).map_or(
            context.can_forward_tilt || context.can_up_tilt || context.can_down_tilt,
            |aim| ready(context, aim),
        );
        if !can_poke && gap <= width { return None; }
        if closing > 0. && gap <= width + closing * (context.input_delay + 1.) { return None; }
    } else if !attack_or_grab(enemy.status) || !can_step_in(config, context, enemy, gap - width) {
        return None;
    }
    // A short walk also turns us back toward a target after a retreat.
    if crossing || gap <= 0. && context.facing == toward { return None; }
    step(toward, precision(gap))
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

fn select_attack(spacing: &Spacing, config: Config, context: GameplayContext, enemy: Opponent) -> Option<[f32; 2]> {
    if let Some(direction) = fixed_aim(config, context, enemy) {
        return attack_contact(spacing, config, context, enemy, direction).is_some().then_some(direction);
    }
    let [x, y] = [enemy.position[0] - context.position[0], enemy.position[1] - context.position[1]];
    let horizontal = [if x.abs() <= 0.001 { context.facing.signum() } else { x.signum() }, 0.];
    let vertical = [0., if y < 0. { -1. } else { 1. }];
    let (first, second) = if y.abs() > x.abs() { (vertical, horizontal) } else { (horizontal, vertical) };
    // Race the approach or recovery clock with the earliest contact.
    // Prefer natural aim under ordinary pressure.
    let mut candidates = [first, [-first[0], -first[1]], second, [-second[0], -second[1]]]
        .into_iter().filter_map(|direction| {
            let hit = attack_contact(spacing, config, context, enemy, direction)?;
            Some((direction, hit))
        });
    if enemy.actionable_in.is_some_and(|frames| frames > 0.)
        || context.spacing_self.is_some() && enemy.velocity[0] * horizontal[0] < 0. {
        candidates.min_by(|(_, a), (_, b)| {
            a.in_frames.total_cmp(&b.in_frames).then(a.commitment.cmp(&b.commitment))
        }).map(|(direction, _)| direction)
    } else {
        candidates.next().map(|(direction, _)| direction)
    }
}

struct AttackContact {
    in_frames: f32,
    commitment: u16,
}

fn attack_contact(
    spacing: &Spacing,
    config: Config,
    context: GameplayContext,
    enemy: Opponent,
    direction: [f32; 2],
) -> Option<AttackContact> {
    use crate::assistance::opening::Contact;
    use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    if !ready(context, direction)
        || !context.input_delay.is_finite() || context.input_delay < 0.
        || fixed_aim(config, context, enemy).is_some_and(|aim| aim != direction)
        || matches!(enemy.status, status::DAMAGE..=status::DAMAGE_FALL) && enemy.actionable_in.is_none()
        || enemy.attack_active.is_none() && !neutral_motion(enemy)
        // The reader withholds recovery between swings of the same attack.
        || threatening(enemy)
        || enemy.situation == situation::CLIFF
        || context.shield_threat
        || matches!(enemy.status, status::GUARD_ON..=status::GUARD_DAMAGE
            | status::ESCAPE..=status::ESCAPE_AIR_SLIDE)
    {
        return None;
    }
    let vulnerable_from = enemy.vulnerable_in.or_else(|| enemy.vulnerable.then_some(0.))?;
    if !vulnerable_from.is_finite() || vulnerable_from < 0. || !enemy.vulnerable && vulnerable_from == 0. {
        return None;
    }
    let target = Motion::timed_target(&enemy)?;
    // A whiff punish must actually intersect during startup-adjusted active
    // frames. A target in range now may have drifted away by then.
    let deadline = enemy.actionable_in.filter(|_| attack_or_grab(enemy.status));
    let use_current = deadline.is_none() && (context.spacing_self.is_none()
        || enemy.velocity[0] == 0.
        || enemy.actionable_in.is_none() && enemy.velocity[0] * side(context, enemy) > 0.);
    let eligible_contact = |time: f32| {
        ContactEstimate::new(time, ContactConfidence::Estimated)
            .filter(|_| time >= vulnerable_from && deadline.is_none_or(|end| time < end))
    };
    let airborne = context.situation == situation::AIR;
    let data = if airborne {
        fighter_data::named_move(config.fighter_kind, Contact::aerial_move(direction, context.facing))
    } else {
        fighter_data::first_tilt(config.fighter_kind, Contact::ground_moves(direction).0)
    }?;
    // A tilt ends the walk. Approximate travel at activation using the
    // observed brake after delivery, instead of walking through startup.
    let mut context = context;
    if let Some(brake) = context.ground_brake.filter(|b| !airborne && b.is_finite() && *b > 0.) {
        let startup = f32::from(data.active.iter().map(|s| s.first).min()?);
        let vx = context.velocity[0];
        context.velocity[0] = (vx * context.input_delay + braking_distance(vx, brake, startup))
            / (context.input_delay + startup);
    }
    let player = Motion::timed_player(&context)?;
    let name = data.name.as_str();
    let commitment = (if airborne { data.landing_lag } else { data.total }).unwrap_or(u16::MAX);
    let Some(coverage) = spacing.coverage else {
        use crate::shared::observations::projectile_geometry::Hitbox;
        let (id, body, depth) = context.spacing_body?;
        let scale = context.grab_scale?;
        if id != enemy.id || context.facing.abs() != 1.
            || !(0.01..=10.).contains(&scale)
        { return None; }
        let mask = match enemy.situation {
            situation::AIR => situation::ATTACK_AIR_MASK,
            situation::GROUND => situation::ATTACK_GROUND_MASK,
            _ => return None,
        };
        let facing = if !airborne && direction[0] != 0. { direction[0] } else { context.facing };
        let contact = |frame: u16, start, end, radius| {
            if !data.active.iter().any(|s| (s.first..=s.last).contains(&frame)) { return None; }
            let first = f32::from(frame) + context.input_delay;
            let start_time = first.max(vulnerable_from);
            let duration = first + 1. - start_time;
            if duration <= 0. { return None; }
            eligible_contact(start_time)?;
            let hit = Hitbox { start, end, radius, velocity: [0.; 2] };
            let time = if use_current && player.strike_contact(depth, target, body, hit, 0., 0.).is_some() {
                start_time
            } else {
                player.strike_contact(depth, target, body, hit, start_time, duration)?
            };
            eligible_contact(time)?;
            Some(AttackContact { in_frames: time, commitment })
        };
        let matching = spacing.strikes.iter().filter(|s| {
            spacing.source.is_some_and(|(_, _, kind)| kind == config.fighter_kind)
                && s.situation == context.situation && scale == s.scale
                && s.facing == facing && data.motions.contains(&s.motion)
        });
        let live = matching.clone().filter(|s| s.mask & mask != 0)
            .filter_map(|s| contact(s.frame, s.start, s.end, s.radius));
        // A learned frame replaces older reference data even when it misses.
        let reference = fighter_data::ground_spheres(config.fighter_kind, name, facing)
            .filter(|(frame, _, _)| !airborne && scale == 1. && enemy.situation == situation::GROUND
                && !matching.clone().any(|s| s.frame == *frame))
            .filter_map(|(frame, center, radius)| contact(frame, center, center, radius));
        if matching.clone().next().is_some() || (!airborne && scale == 1.
            && fighter_data::ground_spheres(config.fighter_kind, name, facing).next().is_some())
        {
            return live.chain(reference).min_by(|a, b| a.in_frames.total_cmp(&b.in_frames));
        }
        // First use: only try a close poke on the aimed side, with real timing
        // and overlapping vertical and depth bands. Never assume weapon reach.
        let own = context.spacing_self?;
        if direction[0] != 0. {
            return data.active.iter().filter_map(|span| {
                let start = (f32::from(span.first) + context.input_delay).max(vulnerable_from);
                let stop = (f32::from(span.last) + 1. + context.input_delay).next_down();
                if start > stop { return None; }
                let entry = |window| player.startup_contact(
                    (own, depth), (target, body), direction[0], None, window,
                );
                let time = if use_current && entry([0., 0.]).is_some() { start } else { entry([start, stop])? };
                eligible_contact(time)?;
                Some(AttackContact { in_frames: time, commitment })
            }).min_by(|a, b| a.in_frames.total_cmp(&b.in_frames));
        }
        let reach = own.dimensions[0];
        return data.active.iter().flat_map(|span| span.first..=span.last).find_map(|frame| {
            let time = f32::from(frame) + context.input_delay;
            eligible_contact(time)?;
            std::iter::once(time).chain(use_current.then_some(0.)).find_map(|at| {
                let [dx, gap, overlap] = body_gap(context, enemy, at)?;
                let [_, dy] = player.offset_to(target, at)?;
                let aimed = if airborne {
                    dy * direction[1] > 0. && gap <= 0.
                } else {
                    dx * context.facing >= 0. && if direction[1] > 0. { gap <= 0. && dy >= 0. } else { dy.abs() <= 1. }
                };
                (aimed && gap <= reach && overlap > 0.).then_some(AttackContact { in_frames: time, commitment })
            })
        });
    };
    let bounds = coverage(config.fighter_kind, name, direction, context.facing)?;
    if !bounds.iter().all(|[lo, hi]| lo.is_finite() && hi.is_finite() && lo <= hi) {
        return None;
    }
    let hit = data.active.iter().filter_map(|span| {
        // Inclusive integer active frames occupy [first, last + 1).
        let first = f32::from(span.first) + context.input_delay;
        let end = f32::from(span.last) + 1. + context.input_delay;
        let start = first.max(vulnerable_from);
        let stop = end.min(120.);
        if use_current && start < end && inside_bounds(player.offset_to(target, 0.)?, bounds) {
            return eligible_contact(start);
        }
        let time = player.entry(target, bounds, start, stop)?;
        (time < end).then(|| eligible_contact(time)).flatten()
    }).min_by(|a, b| a.in_frames.total_cmp(&b.in_frames))?;
    Some(AttackContact { in_frames: hit.in_frames, commitment })
}

fn inside_bounds(offset: [f32; 2], bounds: [[f32; 2]; 2]) -> bool {
    offset.into_iter().zip(bounds).all(|(value, [low, high])| (low..=high).contains(&value))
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
            context.can_up_tilt
        } else {
            context.can_forward_tilt
        }
}

fn prediction_known(context: GameplayContext, enemy: Opponent) -> bool {
    Motion::timed_player(&context).is_some() && Motion::timed_target(&enemy).is_some()
}

fn valid_context(config: Config, context: GameplayContext) -> bool {
    context.gameplay && matches!(context.situation, situation::GROUND | situation::AIR)
        && context.input_delay.is_finite() && context.input_delay >= 0.
        && config.poke <= 3 && config.aerial <= 5
        && context.position.iter().chain(context.velocity.iter()).all(|v| v.is_finite())
}

fn valid_target(e: &Opponent) -> bool {
    crate::assistance::reaction_rules::automatic_target_available(e.status)
        && matches!(e.situation, situation::GROUND | situation::AIR)
        && e.position.iter().chain(e.velocity.iter()).all(|v| v.is_finite())
        && e.motion.is_none_or(|motion| {
            motion.frame.is_finite() && motion.frame >= 0. && motion.rate.is_finite() && motion.rate >= 0.
        })
}

#[cfg(test)]
#[path = "../../tests/unit/policy_auto_spacing.rs"]
mod tests;
