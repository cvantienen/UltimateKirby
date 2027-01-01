//! Optional, fixed-layout recording sections. All values are callback-local copies.
use super::{controller_capture, recording::ControllerState, sampling::MatchSample};
use std::cell::Cell;

thread_local! {
    static FAILURES: Cell<[u32; 4]> = const { Cell::new([0; 4]) };
    static ISSUES: std::cell::RefCell<Vec<(u32, u16, u8, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn begin() {
    ISSUES.with_borrow_mut(Vec::clear);
}

pub(super) fn issue(object: u32, query: u16, reason: u8) {
    ISSUES.with_borrow_mut(|issues| {
        if let Some(entry) = issues
            .iter_mut()
            .find(|e| (e.0, e.1, e.2) == (object, query, reason))
        {
            entry.3 = entry.3.saturating_add(1);
        } else if issues.len() < 64 {
            issues.push((object, query, reason, 1));
        }
    });
}

pub(super) fn reset() {
    begin();
    FAILURES.set([0; 4]);
}

pub(super) fn failure(index: usize) {
    let mut counts = FAILURES.get();
    counts[index] = counts[index].saturating_add(1);
    FAILURES.set(counts);
}

macro_rules! fields {
    ($out:expr, $($v:expr),+ $(,)?) => { $( $out.extend_from_slice(&$v.to_le_bytes()); )+ };
}

#[derive(Default)]
pub(super) struct Metadata {
    counts: [u32; 4],
    issues: Vec<(u32, u16, u8, u32)>,
    polls: Vec<controller_capture::Poll>,
}

impl Metadata {
    pub(super) fn capture(&mut self, generation: u64, session: u64, completed: std::time::Instant) {
        self.counts = FAILURES.get();
        ISSUES.with_borrow(|issues| self.issues.clone_from(issues));
        self.polls.clear();
        controller_capture::drain(generation, session, completed, |poll| self.polls.push(poll));
    }

    pub(super) fn encode(&self, sample: &MatchSample, out: &mut Vec<u8>) {
        out.clear();
        fields!(out, 0x7001u16, 52u32);
        // Only this display version has a validated frame clock.
        for version in [super::frame_clock::GAME_VERSION, env!("CARGO_PKG_VERSION")] {
            let mut bytes = [0; 16];
            bytes[..version.len()].copy_from_slice(version.as_bytes());
            out.extend_from_slice(&bytes);
        }
        fields!(out, game_reader_api::VERSION);
        for count in self.counts {
            fields!(out, count);
        }
        for &(object, query, reason, count) in &self.issues {
            fields!(out, 0x7004u16, 11u32, object, query, reason, count);
        }
        for f in sample.fighters.iter().flatten() {
            let facts = &f.additional;
            if let (Some(surface), Some(battle)) = (facts.surfaces[0], facts.battle) {
                let [x, y] = surface.position;
                if x.is_finite() && y.is_finite() {
                    fields!(out, 0x7003u16, 13u32, f.id, x, y);
                    out.push(battle.passable_ground.into());
                }
            }
        }
        for poll in &self.polls {
            let obs = poll.observation;
            let Some(physical) = obs.physical else {
                continue;
            };
            let state = poll.assisted.and_then(|a| a.state);
            let flags = poll.assisted.and_then(|a| a.flags);
            let valid = u8::from(state.is_some())
                | (u8::from(flags.is_some()) << 1)
                | (u8::from(obs.mapped.is_some()) << 2);
            let object = poll.route.map_or(u32::MAX, |r| r.object);
            let entry = poll.route.map_or(-1, |r| r.entry);
            let flick = poll
                .route
                .and_then(|r| r.flick_jump_enabled)
                .map_or(255, u8::from);
            fields!(
                out,
                0x7002u16,
                142u32,
                poll.tick,
                poll.update,
                obs.index,
                poll.npad,
                poll.style,
                poll.controller_id,
                object,
                entry,
                flick,
                valid,
                flags.unwrap_or(0)
            );
            let assisted = state.map(|s| ControllerState {
                buttons: s.buttons.into(),
                sticks: s.sticks,
                triggers: s.triggers,
            });
            for input in [Some(physical), assisted, obs.mapped] {
                if let Some(input) = input {
                    fields!(out, input.buttons);
                    for axis in input.sticks.into_iter().chain(input.triggers) {
                        fields!(out, axis);
                    }
                } else {
                    out.extend_from_slice(&[0; 32]);
                }
            }
        }
    }
}
