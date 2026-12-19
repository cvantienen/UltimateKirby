//! Shared timing admission for automatic recovery punishes; range is checked separately.
use crate::sequence_config::{Action, InputReference, Sequence};
use crate::shared::native_input::{MAPPER_A, MAPPER_B, SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS};
use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate, Opponent};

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
        context: crate::shared::observations::gameplay::GameplayContext,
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
        observation: Option<(
            crate::shared::observations::gameplay::GameplayContext,
            Opponent,
        )>,
    ) -> Self {
        if !input_delay.is_finite() || !(0.0..=120.0).contains(&input_delay) {
            return Self::default();
        }
        let mut setup = f32::from(sequence.start_delay.saturating_sub(input_delay as u16));
        let airborne = observation
            .is_some_and(|(c, _)| c.situation == crate::fighters::native_states::situation::AIR);
        for action in sequence.actions() {
            if setup == 0. && observation.is_some_and(|(c, e)|
                crate::policies::ledge_trap::satisfied_setup(*action, c, e)) {
                continue;
            }
            let literal = match *action {
                Action::Input {
                    buttons,
                    stick,
                    frames,
                    ..
                }
                | Action::OpponentInput {
                    buttons,
                    stick,
                    frames,
                } => Some((buttons, stick, [0.; 2], u16::from(frames))),
                Action::Controller {
                    buttons,
                    stick,
                    cstick,
                    frames,
                    ..
                } => Some((buttons, stick, cstick, u16::from(frames))),
                Action::Tap {
                    buttons,
                    stick,
                    frames,
                    ..
                } => Some((buttons, stick, [0.; 2], frames)),
                Action::CStick { stick, frames } => Some((0, [0.; 2], stick, u16::from(frames))),
                _ => None,
            };
            if let Some((buttons, stick, cstick, frames)) = literal {
                if frames == 0 {
                    return Self {
                        setup,
                        ..Self::default()
                    };
                }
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
                            crate::fighters::fighter_data::fighter(kind)?
                                .out_of_shield_startup(short)
                                .or_else(|| Self::named_startup(kind, name).map(|first| first + 3.))
                        })
                    } else { None };
                    return Self { setup, startup, ..Self::default() };
                }
                let grab = buttons & SEQUENCE_GRAB_BUTTONS != 0;
                if grab || buttons & (MAPPER_A | MAPPER_B) != 0 || cstick != [0.; 2] {
                    let startup = if grab
                        && !airborne
                        && buttons & (MAPPER_A | MAPPER_B) == 0
                        && stick == [0.; 2]
                        && cstick == [0.; 2]
                    {
                        grab_startup
                    } else {
                        let facing = observation.map_or(Some(1.), |(c, _)| {
                            (c.facing.is_finite() && c.facing.abs() >= 0.5)
                                .then_some(c.facing.signum())
                        });
                        let reference = |r: InputReference| match r {
                            InputReference::Screen => Some(1.),
                            InputReference::Facing => facing,
                            InputReference::Opponent => observation.and_then(|(c, e)| {
                                let dx = e.position[0] - c.position[0];
                                (dx.is_finite() && dx.abs() > 0.001).then_some(dx.signum())
                            }),
                        };
                        let (left, right) = match *action {
                            Action::Input { relative, .. } => (
                                if relative {
                                    reference(InputReference::Facing)
                                } else {
                                    Some(1.)
                                },
                                Some(1.),
                            ),
                            Action::OpponentInput { .. } => {
                                (reference(InputReference::Opponent), Some(1.))
                            }
                            Action::Tap { .. } => (reference(InputReference::Facing), Some(1.)),
                            Action::Controller {
                                reference: left,
                                cstick_reference: right,
                                ..
                            } => (reference(left), reference(right)),
                            _ => (Some(1.), Some(1.)),
                        };
                        let left = if stick[0] == 0. { Some(1.) } else { left };
                        let right = if cstick[0] == 0. { Some(1.) } else { right };
                        let facing = if !airborne || stick[0] == 0. && cstick[0] == 0. {
                            Some(1.)
                        } else {
                            facing
                        };
                        match left.zip(right).zip(facing) {
                            Some(_) if !airborne && frames == 1 && buttons == MAPPER_A
                                && cstick == [0.; 2] && (stick[0].abs() == 0.6 && stick[1] == 0.
                                    || stick[1].abs() == 0.6 && stick[0] == 0.) => {
                                // A one-frame tilt starts the first hit or light variant.
                                // Never reuse this timing for a hold or a C-stick mixup.
                                use crate::fighters::fighter_kinds::*;
                                let (tilt, _) = Self::ground_moves(stick);
                                Self::named_startup(kind, match (kind, tilt) {
                                    (SNAKE | PIRANHA_PLANT, "Forward Tilt") => "Forward Tilt 1",
                                    (SIMON | RICHTER, "Down Tilt") => "Down Tilt 1",
                                    (KEN | RYU, "Down Tilt") => "Down Tilt (Light)",
                                    (KEN | RYU, "Up Tilt") => "Up Tilt (Light)",
                                    (KAZUYA, "Up Tilt") => "Up Tilt (Twin Pistons)",
                                    _ => tilt,
                                })
                            }
                            Some(((left, right), facing)) => Self::startup(
                                kind,
                                buttons,
                                [stick[0] * left, stick[1]],
                                [cstick[0] * right, cstick[1]],
                                airborne,
                                facing,
                            ),
                            None => None,
                        }
                    };
                    let earliest_startup = if !airborne && cstick != [0.; 2] {
                        let (tilt, smash) = Self::ground_moves(cstick);
                        Self::named_startup(kind, tilt)
                            .zip(Self::named_startup(kind, smash))
                            .map(|(tilt, smash)| tilt.min(smash))
                    } else {
                        startup
                    };
                    return Self {
                        setup,
                        startup,
                        earliest_startup,
                        grab,
                    };
                }
                setup += f32::from(frames);
                continue;
            }
            setup += match *action {
                Action::Wait(frames) | Action::Drift { frames, .. } => f32::from(frames),
                Action::Chase { frames, .. } | Action::Approach { frames, .. } => f32::from(frames),
                Action::Walk { .. }
                | Action::Run { .. }
                | Action::Face(_)
                | Action::LedgePosition { .. } => {
                    return Self {
                        setup,
                        ..Self::default()
                    }
                }
                Action::Empty | Action::EndFacing | Action::Range(_) => 0.,
                _ => {
                    return Self {
                        setup,
                        ..Self::default()
                    }
                }
            };
        }
        Self {
            setup,
            ..Self::default()
        }
    }

    pub(crate) fn offensive(sequence: &Sequence) -> bool {
        sequence.actions().iter().any(|action| match action {
            Action::Input { buttons, .. }
            | Action::OpponentInput { buttons, .. }
            | Action::Tap { buttons, .. } => buttons & (MAPPER_A | MAPPER_B | SEQUENCE_GRAB_BUTTONS) != 0,
            Action::Controller {
                buttons, cstick, ..
            } => buttons & (MAPPER_A | MAPPER_B | SEQUENCE_GRAB_BUTTONS) != 0 || *cstick != [0.; 2],
            Action::CStick { .. } => true,
            _ => false,
        })
    }

    fn named_startup(kind: i32, name: &str) -> Option<f32> {
        crate::fighters::fighter_data::named_move(kind, name)?
            .active
            .iter()
            .map(|span| f32::from(span.first))
            .min_by(f32::total_cmp)
    }

    fn ground_moves(axis: [f32; 2]) -> (&'static str, &'static str) {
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
    ) -> Option<f32> {
        if !stick
            .iter()
            .chain(cstick.iter())
            .all(|v| v.is_finite() && v.abs() <= 1.)
        {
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
                return named(if axis == [0.; 2] {
                    "Neutral Air"
                } else if axis[1] > 0. {
                    "Up Air"
                } else if axis[1] < 0. {
                    "Down Air"
                } else if axis[0] * facing < 0. {
                    "Back Air"
                } else {
                    "Forward Air"
                });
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
                named(tilt)
            } else {
                None
            };
        }
        if airborne || cstick != [0.; 2] || attack_buttons != MAPPER_B {
            return None;
        }
        if stick == [0., 1.] {
            return crate::policies::out_of_shield::OutOfShield::up_b_startup(kind);
        }
        let motion = if stick == [0., -1.] {
            "special_lw"
        } else if stick == [0.; 2] {
            "special_n"
        } else {
            return None;
        };
        crate::fighters::fighter_data::fighter(kind)?
            .move_for_motion(crate::shared::timing::motion_hash(motion))?
            .active
            .iter()
            .map(|span| f32::from(span.first))
            .min_by(f32::total_cmp)
    }

    pub(crate) fn projected_range(
        self,
        context: &crate::shared::observations::gameplay::GameplayContext,
        enemy: Opponent,
        range: f32,
        height: f32,
        delay: f32,
    ) -> bool {
        let Some(startup) = self.startup else {
            return false;
        };
        let frames = self.setup + startup + delay;
        if !frames.is_finite()
            || !(0.0..=120.0).contains(&frames)
            || !range.is_finite()
            || range < 0.
            || !height.is_finite()
            || height < 0.
        {
            return false;
        }
        // Roll motion ends at recovery. Never extrapolate that velocity
        // past its observed deadline into an apparently punishable position.
        if matches!(enemy.status, crate::fighters::native_states::ESCAPE_F
            | crate::fighters::native_states::ESCAPE_B)
            && enemy.actionable_in.is_some_and(|end| !end.is_finite() || end <= frames)
        {
            return false;
        }
        use crate::shared::observations::trajectory::Motion;
        let Some(own) = Motion::timed_player(context) else { return false; };
        let Some(target) = Motion::timed_target(&enemy) else { return false; };
        let Some(offset) = own.offset_to(target, frames) else { return false; };
        let earliest = self.earliest_startup.unwrap_or(startup);
        let first = self.setup + earliest + delay;
        let Some(early_offset) = own.offset_to(target, first) else { return false; };
        offset[0].abs() <= range
            && offset[1].abs() <= height
            && early_offset[0].abs() <= range
            && early_offset[1].abs() <= height
    }

    pub(crate) fn within_opening(
        self,
        enemy: Opponent,
        delay: f32,
        elapsed: f32,
        emitting: bool,
    ) -> bool {
        self.opportunity(enemy, delay, elapsed, emitting)
            .is_some_and(|opportunity| opportunity.within_known_opening())
    }

    pub(crate) fn opportunity(
        self,
        enemy: Opponent,
        delay: f32,
        elapsed: f32,
        emitting: bool,
    ) -> Option<crate::shared::observations::gameplay::PunishOpportunity> {
        if !delay.is_finite()
            || !(0.0..=120.0).contains(&delay)
            || !elapsed.is_finite()
            || elapsed < 0.
        {
            return None;
        }
        let startup = self.startup.filter(|v| v.is_finite() && *v > 0.)?;
        let setup = if emitting { 0. } else { (self.setup - elapsed).max(0.) };
        let contact = ContactEstimate::new(setup + startup + delay, ContactConfidence::Estimated)?;
        let mut opportunity = crate::shared::observations::gameplay::PunishOpportunity::from_opponent(
            enemy, contact, delay,
        );
        let earliest = ContactEstimate::new(
            setup + self.earliest_startup.unwrap_or(startup) + delay,
            ContactConfidence::Estimated,
        );
        opportunity.ready = earliest.is_some_and(|contact| {
            crate::shared::observations::gameplay::PunishOpportunity::from_opponent(
                enemy, contact, delay,
            ).within_known_opening()
        });
        Some(opportunity)
    }
}
