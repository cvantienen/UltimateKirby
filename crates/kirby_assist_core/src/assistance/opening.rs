//! Shared timing admission for automatic recovery punishes; range is checked separately.
use crate::fighters::fighter_data;
use crate::sequence_config::{Action, InputReference, Sequence};
use crate::shared::native_input::{MAPPER_A, MAPPER_B, SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS};
use crate::shared::observations::gameplay::{self, ContactConfidence, ContactEstimate, Opponent};

fn attack_input(buttons: u32, right: [f32; 2]) -> bool {
    buttons & (MAPPER_A | MAPPER_B | SEQUENCE_GRAB_BUTTONS) != 0 || right != [0.; 2]
}

fn first_active(data: &fighter_data::MoveData) -> Option<f32> {
    data.active.iter().map(|span| span.first).min().map(f32::from)
}

pub(crate) fn up_b_startup(kind: i32) -> Option<f32> {
    let fighter = fighter_data::fighter(kind)?;
    let motion = fighter.move_for_motion(crate::shared::timing::motion_hash("special_hi"))
        .and_then(first_active);
    motion.or_else(|| fighter.out_of_shield_startup("UpB"))
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Contact {
    pub(crate) setup: f32,
    pub(crate) startup: Option<f32>,
    pub(crate) earliest_startup: Option<f32>,
    pub(crate) grab: bool,
}

impl Contact {
    pub(crate) fn recipe(
        sequence: &Sequence,
        kind: i32,
        grab_startup: Option<f32>,
        input_delay: f32,
    ) -> Self {
        Self::resolve_recipe(sequence, kind, grab_startup, input_delay, None)
    }

    pub(crate) fn reaction_recipe(
        sequence: &Sequence,
        kind: i32,
        grab_startup: Option<f32>,
        context: gameplay::GameplayContext,
        enemy: Opponent,
    ) -> Self {
        Self::resolve_recipe(
            sequence,
            kind,
            grab_startup,
            context.sequence_input_delay,
            Some((context, enemy)),
        )
    }

    fn resolve_recipe(
        sequence: &Sequence,
        kind: i32,
        grab_startup: Option<f32>,
        input_delay: f32,
        observation: Option<(gameplay::GameplayContext, Opponent)>,
    ) -> Self {
        let Some(start) = crate::shared::timing::scheduled_start(sequence.start_delay, input_delay) else {
            return Self::default();
        };
        let mut setup = f32::from(start);
        let airborne = observation
            .is_some_and(|(c, _)| c.situation == crate::fighters::native_states::situation::AIR);
        for action in sequence.actions() {
            if setup == 0. && observation.is_some_and(|(c, e)|
                crate::assistance::ledge_trap::satisfied_setup(*action, c, e)) {
                continue;
            }
            let Some((buttons, stick, cstick, frames)) = action.literal_input() else {
                setup += match *action {
                    Action::Wait(frames) | Action::Drift { frames, .. } => f32::from(frames),
                    Action::Chase { frames, .. } | Action::Approach { frames, .. } => f32::from(frames),
                    Action::Empty | Action::EndFacing | Action::Range(_) => 0.,
                    _ => break,
                };
                continue;
            };
            if frames == 0 { break; }
            if buttons & SEQUENCE_JUMP_BUTTONS != 0 && !airborne {
                // Only a simultaneous, unambiguous jump attack has a catalog
                // startup. Split jumps and directional mixups need more facts.
                let jump = buttons & SEQUENCE_JUMP_BUTTONS;
                let ready = observation.is_none_or(|(c, _)| {
                    c.can_jump && !c.stopped
                        && c.situation == crate::fighters::native_states::situation::GROUND
                });
                let startup = if ready && setup == 0. && jump.count_ones() == 1
                    && buttons == (jump | MAPPER_A) && cstick == [0.; 2]
                {
                    let aerial = match stick {
                        [0., 0.] => Some(("Nair", "Neutral Air")),
                        [0., 1.] => Some(("Uair", "Up Air")),
                        [0., -1.] => Some(("Dair", "Down Air")),
                        _ => None,
                    };
                    // Ranked OOS lists include jump squat but cover only the
                    // fastest moves. Otherwise use the first active frame.
                    aerial.and_then(|(short, name)| {
                        fighter_data::fighter(kind)?
                            .out_of_shield_startup(short)
                            .or_else(|| Self::named_startup(kind, name).map(|first| first + 3.))
                    })
                } else { None };
                return Self { setup, startup, ..Self::default() };
            }
            if !attack_input(buttons, cstick) {
                setup += f32::from(frames);
                continue;
            }
            let grab = buttons & SEQUENCE_GRAB_BUTTONS != 0;
            let startup = if grab
                && !airborne
                && buttons & (MAPPER_A | MAPPER_B) == 0
                && stick == [0.; 2]
                && cstick == [0.; 2]
            {
                grab_startup
            } else {
                let (left, right) = match *action {
                    Action::Input { relative: true, .. } | Action::Tap { .. } =>
                        (InputReference::Facing, InputReference::Screen),
                    Action::OpponentInput { .. } => (InputReference::Opponent, InputReference::Screen),
                    Action::Controller { reference, cstick_reference, .. } => (reference, cstick_reference),
                    _ => (InputReference::Screen, InputReference::Screen),
                };
                let facing = observation.map_or(Some(1.), |(c, _)| {
                    (c.facing.is_finite() && c.facing.abs() >= 0.5).then_some(c.facing.signum())
                });
                let resolve = |[x, y]: [f32; 2], reference| {
                    let sign = match reference {
                        InputReference::Screen => 1.,
                        _ if x == 0. => 1.,
                        InputReference::Facing => facing?,
                        InputReference::Opponent => {
                            let (c, e) = observation?;
                            let dx = e.position[0] - c.position[0];
                            (dx.is_finite() && dx.abs() > 0.001).then_some(dx.signum())?
                        }
                    };
                    Some([x * sign, y])
                };
                resolve(stick, left).zip(resolve(cstick, right)).and_then(|(stick, cstick)| {
                    let facing = if airborne && (stick[0] != 0. || cstick[0] != 0.) { facing? } else { 1. };
                    Self::startup(kind, buttons, stick, cstick, airborne, facing, frames)
                })
            };
            let earliest_startup = if !airborne && cstick != [0.; 2] {
                let (tilt, smash) = Self::ground_moves(cstick);
                Self::named_startup(kind, tilt)
                    .zip(Self::named_startup(kind, smash))
                    .map(|(tilt, smash)| tilt.min(smash))
            } else {
                startup
            };
            return Self { setup, startup, earliest_startup, grab };
        }
        Self { setup, ..Self::default() }
    }

    pub(crate) fn offensive(sequence: &Sequence) -> bool {
        sequence.actions().iter().any(|action| {
            matches!(action, Action::CStick { .. }) || action.literal_input().is_some_and(|(buttons, _, right, _)| {
                attack_input(buttons, right)
            })
        })
    }

    fn named_startup(kind: i32, name: &str) -> Option<f32> {
        fighter_data::named_move(kind, name).and_then(first_active)
    }

    pub(crate) fn aerial_move(axis: [f32; 2], facing: f32) -> &'static str {
        if axis == [0.; 2] { "Neutral Air" }
        else if axis[1] > 0. { "Up Air" }
        else if axis[1] < 0. { "Down Air" }
        else if axis[0] * facing < 0. { "Back Air" }
        else { "Forward Air" }
    }

    pub(crate) fn ground_moves(axis: [f32; 2]) -> (&'static str, &'static str) {
        if axis[1] > 0. {
            ("Up Tilt", "Up Smash")
        } else if axis[1] < 0. {
            ("Down Tilt", "Down Smash")
        } else {
            ("Forward Tilt", "Forward Smash")
        }
    }

    fn startup(
        kind: i32,
        buttons: u32,
        stick: [f32; 2],
        cstick: [f32; 2],
        airborne: bool,
        facing: f32,
        frames: u16,
    ) -> Option<f32> {
        if !stick.iter().chain(cstick.iter()).all(|v| v.is_finite() && v.abs() <= 1.) {
            return None;
        }
        let attack_buttons = buttons & (MAPPER_A | MAPPER_B | SEQUENCE_GRAB_BUTTONS);
        if buttons & SEQUENCE_JUMP_BUTTONS != 0 {
            return None;
        }
        if attack_buttons == MAPPER_A || attack_buttons == 0 && cstick != [0.; 2] {
            let axis = if cstick != [0.; 2] { cstick } else { stick };
            let named = |name| Self::named_startup(kind, name);
            if axis[0] != 0. && axis[1] != 0. {
                return None;
            }
            if airborne {
                return named(Self::aerial_move(axis, facing));
            }
            if axis == [0.; 2] {
                return named("Jab 1");
            }
            let (tilt, smash) = Self::ground_moves(axis);
            return if cstick != [0.; 2] {
                // The player's C-stick mapping can select tilt or smash.
                Some(named(tilt)?.max(named(smash)?))
            } else if axis[0].abs().max(axis[1].abs()) == 1. {
                named(smash)
            } else if axis[0].abs().max(axis[1].abs()) == 0.6 {
                // Only an unmodified one-frame tilt selects the light/first variant.
                if frames == 1 && buttons == MAPPER_A {
                    fighter_data::first_tilt(kind, tilt).and_then(first_active)
                } else {
                    named(tilt)
                }
            } else {
                None
            };
        }
        if airborne || cstick != [0.; 2] || attack_buttons != MAPPER_B {
            return None;
        }
        if stick == [0., 1.] {
            return up_b_startup(kind);
        }
        let motion = if stick == [0., -1.] {
            "special_lw"
        } else if stick == [0.; 2] {
            "special_n"
        } else {
            return None;
        };
        fighter_data::fighter(kind)?
            .move_for_motion(crate::shared::timing::motion_hash(motion))
            .and_then(first_active)
    }

    /// Earliest and latest contact include delivery delay exactly once.
    pub(crate) fn contact_times(self, delay: f32, elapsed: f32, emitting: bool) -> Option<[f32; 2]> {
        let startup = self.startup?;
        let first = self.earliest_startup.unwrap_or(startup);
        if !(0.0..=120.).contains(&delay) || !elapsed.is_finite() || elapsed < 0.
            || !self.setup.is_finite() || self.setup < 0.
            || !(first > 0. && first <= startup)
        {
            return None;
        }
        let setup = if emitting { 0. } else { (self.setup - elapsed).max(0.) };
        let latest = setup + startup + delay;
        (latest <= 120.).then_some([setup + first + delay, latest])
    }

    /// Both possible C-stick mappings must pass; evaluate equal timings once.
    pub(super) fn at_contacts(
        self, delay: f32, elapsed: f32, emitting: bool, mut check: impl FnMut(f32) -> bool,
    ) -> bool {
        self.contact_times(delay, elapsed, emitting)
            .is_some_and(|[first, last]| check(last) && (first == last || check(first)))
    }

    pub(crate) fn projected_range(
        self,
        context: &gameplay::GameplayContext,
        enemy: Opponent,
        range: f32,
        height: f32,
        delay: f32,
    ) -> bool {
        use crate::shared::observations::trajectory::Motion;
        let in_range = |frames| {
            ContactEstimate::new(frames, ContactConfidence::Estimated)
                .is_some_and(|contact| contact.within_vulnerability_window(enemy.vulnerable_in, enemy.actionable_in))
                && Motion::contact_offset(context, &enemy, frames)
                    .is_some_and(|[x, y]| x.abs() <= range && y.abs() <= height)
        };
        range.is_finite() && height.is_finite() && self.at_contacts(delay, 0., false, in_range)
    }

    #[cfg(test)]
    pub(crate) fn within_opening(self, enemy: Opponent, delay: f32, elapsed: f32, emitting: bool) -> bool {
        self.at_contacts(delay, elapsed, emitting, |frames| known_opening(enemy, frames))
    }
}

/// Frames already include the input delay; the recovery deadline is exclusive.
pub(super) fn known_opening(enemy: Opponent, frames: f32) -> bool {
    ContactEstimate::new(frames, ContactConfidence::Estimated)
        .is_some_and(|contact| contact.within_known_opening(enemy.vulnerable_in, enemy.actionable_in))
}
