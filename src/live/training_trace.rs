//! Read-only journal for the optional Training diagnostic build.
use super::{controller, game, mapper::Poll, CONFIG, RUNTIME_ENABLED, TRAINING_PASSTHROUGH};
use game::sampling::{FighterSample, MatchSample};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

const CAPACITY: usize = 8192;
const WORDS: usize = 32;
const MISSING: u32 = u32::MAX;

// The debugger only reads this region. The mapper callback guard serializes
// producers. The commit counter advances after the entire slot is published.
#[repr(C)]
struct Journal {
    magic: u64,
    capacity: u64,
    stride: u64,
    committed: AtomicU64,
    slots: [[AtomicU64; WORDS]; CAPACITY],
}

#[used]
static TRAINING_POLL_JOURNAL: Journal = Journal {
    magic: u64::from_le_bytes(*b"KATRACE1"),
    capacity: CAPACITY as u64,
    stride: (WORDS * 8) as u64,
    committed: AtomicU64::new(0),
    slots: [const { [const { AtomicU64::new(0) }; WORDS] }; CAPACITY],
};

impl Journal {
    fn publish(&self, words: [u64; WORDS]) {
        let sequence = self.committed.load(Ordering::Relaxed) + 1;
        let slot = &self.slots[(sequence as usize - 1) % CAPACITY];
        // A reader must check the slot sequence again after copying its data
        // if the writer could have wrapped while it was reading.
        slot[0].swap(0, Ordering::AcqRel);
        for (dst, value) in slot[1..].iter().zip(&words[1..]) {
            dst.store(*value, Ordering::Relaxed);
        }
        slot[0].store(sequence, Ordering::Release);
        self.committed.store(sequence, Ordering::Release);
    }
}

const fn pair(low: u32, high: u32) -> u64 {
    low as u64 | ((high as u64) << 32)
}

fn xy([x, y]: [f32; 2]) -> u64 {
    pair(x.to_bits(), y.to_bits())
}

fn float(value: Option<f32>) -> u32 {
    value.map_or(MISSING, f32::to_bits)
}

fn fighter_words(fighter: &FighterSample) -> [u64; 10] {
    let facts = fighter.additional;
    let contacts = facts
        .ground_contact
        .iter()
        .enumerate()
        .fold(0, |mask, (i, set)| mask | (u32::from(*set) << i));
    let transitions = facts
        .transitions
        .iter()
        .enumerate()
        .fold(0, |mask, (i, set)| mask | (u32::from(*set) << i));
    let mut flags = contacts
        | (u32::from(fighter.stopped) << 4)
        | (u32::from(fighter.damage_stop) << 5)
        | (u32::from(fighter.capture) << 6)
        | (u32::from(fighter.capture_links[0]) << 7)
        | (u32::from(fighter.capture_links[1]) << 8);
    let mut attacks = 0;
    if let Some(battle) = facts.battle {
        flags |= (1 << 9)
            | (u32::from(battle.infliction_hit) << 10)
            | (u32::from(battle.cancel_enabled) << 11)
            | (u32::from(battle.passable_ground) << 12);
        attacks = u32::from(battle.active_attacks);
    }
    let jumps = facts
        .jumps
        .map_or(MISSING, |j| (j.used as u32) | ((j.maximum as u32) << 16));
    [
        pair(fighter.id, fighter.status as u32),
        pair(fighter.kind as u32, fighter.situation as u32),
        fighter.motion,
        xy([fighter.frame, fighter.rate]),
        xy(fighter.position),
        xy(fighter.velocity),
        pair(fighter.damage.to_bits(), float(fighter.reaction)),
        pair(float(facts.shield.map(|shield| shield.current)), jumps),
        pair(flags, attacks | (transitions << 16)),
        fighter.hitstop.unwrap_or(u64::MAX),
    ]
}

pub(super) struct PollTrace {
    words: [u64; WORDS],
    controller: *mut controller::Controller,
}

impl PollTrace {
    pub(super) unsafe fn begin(
        wrapper: *mut c_void,
        index: i32,
        sample: Option<&MatchSample>,
    ) -> Option<Self> {
        let controller =
            controller::selected_controller(wrapper, index, CONFIG.get()?.player_index)?;
        if controller::connected(controller) == 0 || !game::is_training_mode() {
            return None;
        }

        let mut words = [0; WORDS];
        words[5] = u64::from(controller::trace(controller).held);
        words[8] = xy(controller::left_stick(controller));
        words[10] = pair(
            sample
                .and_then(|s| s.stage_id)
                .map_or(MISSING, |id| id as u32),
            index as u32,
        );
        words[11] = u64::from(MISSING);
        words[12] = u64::from(MISSING);
        words[22] = u64::from(MISSING);
        if let Some(sample) = sample {
            words[1] = sample.generation;
            words[2] = sample.update;
            if let Some(local) = sample.fighters.iter().flatten().find(|fighter| fighter.id == sample.local) {
                words[12..22].copy_from_slice(&fighter_words(local));
            }
        }
        Some(Self { words, controller })
    }

    pub(super) unsafe fn submitted(&mut self, poll: &Poll, sample: Option<&MatchSample>) {
        self.words[5] |= u64::from(controller::trace(self.controller).held) << 32;
        self.words[9] = xy(controller::left_stick(self.controller));
        let route = match poll {
            Poll::Pass => 0,
            Poll::Menu(_) => 1,
            Poll::Assist(..) => 2,
        };
        self.words[7] = route
            | (u64::from(RUNTIME_ENABLED.load(Ordering::Relaxed)) << 4)
            | (u64::from(TRAINING_PASSTHROUGH.load(Ordering::Relaxed)) << 5);
        let decision = poll.trace_decision();
        if let Some(target) = sample.and_then(|s| s.opponent_sample(decision.and_then(|d| d.target))) {
            self.words[22..32].copy_from_slice(&fighter_words(target));
        }
        if let Some(decision) = decision {
            self.words[3] = decision.snapshot.update;
            self.words[4] = decision.input_tick as u64;
            self.words[6] = u64::from(decision.requested);
            let owner = decision.owner.map_or(0, |owner| owner as u64 + 1);
            self.words[7] |= (owner << 8) | (((decision.phase as u64) + 1) << 16);
            // Preserve target in the low word. Upper halves identify proposed and blocked owners.
            self.words[11] = u64::from(decision.target.unwrap_or(MISSING))
                | (u64::from(decision.proposed) << 32)
                | (u64::from(decision.blocked) << 48);
            self.words[7] |= (decision.tech_reason as u64) << 24;
        }
    }

    pub(super) unsafe fn finish(mut self, output: *const c_void) {
        if !output.is_null() && output.cast::<controller::MappedInputs>().is_aligned() {
            let mapped = controller::mapped_inputs(output);
            self.words[6] |= u64::from(mapped.buttons) << 32;
            let axes = [mapped.left_x, mapped.left_y, mapped.right_x, mapped.right_y];
            self.words[7] |=
                (1 << 6) | (u64::from(u32::from_le_bytes(axes.map(|axis| axis as u8))) << 32);
        }
        TRAINING_POLL_JOURNAL.publish(self.words);
    }
}
