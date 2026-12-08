//! One observation's lazy, fixed-size fighter facts. Never retain native pointers
//! or reuse these facts across callbacks. Readiness queries remain live; the
//! separate floor cache only reuses an identical query inside this observation.
use std::cell::Cell;

/// Input proposals belong to exactly one selected-controller update. Wall-clock
/// freshness is only a secondary timeout; it cannot make an old packet current.
pub fn input_update_current(evaluated: Option<i64>, current: i64) -> bool {
    evaluated == Some(current)
}

/// Reject setup that began before a settings/cancellation fence or mapper update.
pub fn observation_inputs_current(
    captured_sequence: u64,
    current_sequence: u64,
    captured_tick: i64,
    current_tick: i64,
) -> bool {
    captured_sequence == current_sequence
        && input_update_current(Some(captured_tick), current_tick)
}

/// A command callback may upgrade a mapper-only sample once, including when
/// no policy needs a roster. Discovery capability is distinct from roster data.
#[derive(Clone, Copy, Default)]
pub struct ObservationSetup {
    /// Runtime discovered value used by ObservationSetup..
    discovered: Option<i64>,
}
impl ObservationSetup {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self { discovered: None }
    }
    /// Determines whether the `needed` condition holds.
    pub fn needed(&self, tick: i64, evaluated: bool, discover: bool) -> bool {
        !evaluated || (discover && self.discovered != Some(tick))
    }
    /// Updates the `complete` state using the supplied inputs.
    pub fn complete(&mut self, tick: i64, discover: bool) {
        if discover {
            self.discovered = Some(tick);
        }
    }
    /// Clears the remembered fighter observation.
    pub fn clear(&mut self) {
        self.discovered = None;
    }
}

/// Exact floor-query reuse within ONE synchronous observation. Store copied
/// values, never a pointer, and discard at callback exit so moving platforms
/// and later frames always get new collision queries.
type GroundSupportCache = Option<(u32, [f32; 2], f32, [bool; 2])>;

/// Runtime Smash data carried by `GroundSupportSnapshot`.
#[derive(Default)]
pub struct GroundSupportSnapshot {
    // `Cell` lets this synchronous snapshot cache copied results through a
    // shared reference; it is interior mutability, not cross-thread locking.
    /// Runtime last value used by GroundSupportSnapshot..
    last: Cell<GroundSupportCache>,
}
impl GroundSupportSnapshot {
    /// Returns the `read` result.
    pub fn read(
        &self,
        object: u32,
        position: [f32; 2],
        vx: f32,
        query: impl FnOnce() -> [bool; 2],
    ) -> [bool; 2] {
        if let Some((id, at, speed, supported)) = self.last.get() {
            if id == object && at == position && speed == vx {
                return supported;
            }
        }
        let supported = query();
        self.last.set(Some((object, position, vx, supported)));
        supported
    }
}
/// Field identifiers for fighter facts. Used as indices into the `facts` array of a `Fighter`.
///
/// `Kind` must stay last: `FIELDS` sizes the array from its index.
#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Field {
    /// Native fighter status ID.
    Status,
    /// Native ground/air situation ID.
    Situation,
    /// Native motion hash of the current animation.
    Motion,
    /// Fractional frame within the current motion.
    Frame,
    /// Playback rate of the current motion.
    Rate,
    /// Horizontal position.
    X,
    /// Vertical position.
    Y,
    /// Horizontal speed across all kinetic reserves.
    Vx,
    /// Vertical speed across all kinetic reserves.
    Vy,
    /// Facing direction, natively +1 or -1.
    Facing,
    /// Native team identifier.
    Team,
    /// Whether native game stop (hitstop) is active.
    Stop,
    /// Most recent entry of the native previous-status history.
    PreviousStatus,
    /// Final frame of the current motion.
    EndFrame,
    /// Whether either capture-related link slot is active.
    CaptureLink,
    /// Native fighter kind. Must remain the last variant.
    Kind,
}
/// Number of distinct [`Field`] values cached per fighter.
const FIELDS: usize = Field::Kind as usize + 1;
/// Available `Fact` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fact {
    /// `Int` option in the `Fact` Smash policy state.
    Int(
        /// Carries the observed int fact value in `Fact`.
        i32,
    ),
    /// `Motion` option in the `Fact` Smash policy state.
    Motion(
        /// Carries the observed motion fact value in `Fact`.
        u64,
    ),
    /// `Float` option in the `Fact` Smash policy state.
    Float(
        /// Carries the observed float fact value in `Fact`.
        f32,
    ),
    /// `Bool` option in the `Fact` Smash policy state.
    Bool(
        /// Carries the observed bool fact value in `Fact`.
        bool,
    ),
}
impl Fact {
    /// Returns an optional `int` value.
    fn int(self) -> Option<i32> {
        match self {
            Self::Int(value) => Some(value),
            _ => None,
        }
    }
    /// Returns the motion value when the observation contains one.
    fn motion(self) -> Option<u64> {
        match self {
            Self::Motion(value) => Some(value),
            _ => None,
        }
    }
    /// Returns the floating-point value when the fact contains one.
    fn float(self) -> Option<f32> {
        match self {
            Self::Float(value) => Some(value),
            _ => None,
        }
    }
}
/// A fighter in the observation snapshot, storing its identity and copied facts.
struct Fighter {
    // Cache facts lazily so sharing a snapshot does not force unrelated
    // policies to perform every possible native observation.
    /// battle-object ID.
    id: Cell<Option<u32>>,
    /// Runtime facts value used by Fighter..
    facts: [Cell<Option<Fact>>; FIELDS],
}
/// At most eight fighter identities; an unexpected extra identity reads through.
/// Construction allocates no heap memory and does not read the game eagerly.
pub type ObservationSnapshot = ObservationSnapshotSized<8>;
/// Observation snapshot for a fixed number of fighters. Stores copied facts and identities for passive analysis.
pub struct ObservationSnapshotSized<const N: usize> {
    /// Runtime fighters value used by ObservationSnapshotSized..
    fighters: [Fighter; N],
    /// Runtime last value used by ObservationSnapshotSized..
    last: Cell<Option<usize>>,
    truncated: Cell<bool>,
}
impl<const N: usize> Default for ObservationSnapshotSized<N> {
    /// Observation snapshot for a fixed number of fighters. Stores copied facts and identities for passive analysis.
    fn default() -> Self {
        Self {
            last: Cell::new(None),
            truncated: Cell::new(false),
            fighters: std::array::from_fn(|_| Fighter {
                id: Cell::new(None),
                facts: std::array::from_fn(|_| Cell::new(None)),
            }),
        }
    }
}
impl<const N: usize> ObservationSnapshotSized<N> {
    /// A copied motion clock from an already observed other fighter. No native
    /// calls or additional roster scan; passive frozen poses cannot time a tail.
    pub fn known_progress_clock(&self, own: u32) -> Option<(u32, i32, u64, f32, f32)> {
        self.fighters.iter().find_map(|f| {
            let id = f.id.get().filter(|id| *id != own)?;
            let fact = |field: Field| f.facts[field as usize].get();
            let status = fact(Field::Status)?.int()?;
            if matches!(
                status,
                crate::fighters::native_states::GUARD_ON
                    | crate::fighters::native_states::GUARD
                    | crate::fighters::native_states::status::CLIFF_WAIT
                    | crate::fighters::native_states::status::OTTOTTO
                    | crate::fighters::native_states::status::OTTOTTO_WAIT
            ) || fact(Field::Stop) == Some(Fact::Bool(true))
            {
                return None;
            }
            let motion = fact(Field::Motion)?.motion()?;
            let frame = fact(Field::Frame)?.float()?;
            let rate = fact(Field::Rate)?.float()?;
            crate::shared::timing::clock_known(motion, frame, rate)
                .then_some((id, status, motion, frame, rate))
        })
    }
    /// True if a native read exceeded the identity cache in this callback.
    /// Read-through policy behavior is unchanged; a recorder must report the gap.
    pub fn truncated(&self) -> bool {
        self.truncated.get()
    }
    /// Already-read statuses only: no native calls, eager reads or allocation.
    /// Event consumers can distinguish a known end from a missing observation.
    pub fn known_statuses(&self) -> [Option<(u32, i32)>; N] {
        std::array::from_fn(|i| {
            let entry = &self.fighters[i];
            let id = entry.id.get()?;
            Some((id, entry.facts[Field::Status as usize].get()?.int()?))
        })
    }
    /// Most consumers read several fields from the same fighter in a row.
    /// This cursor only speeds slot lookup; fact lifetime/overflow stay exact.
    pub fn read(&self, id: u32, field: Field, read: impl FnOnce() -> Fact) -> Fact {
        let index = self
            .last
            .get()
            .filter(|i| self.fighters[*i].id.get() == Some(id))
            .or_else(|| self.fighters.iter().position(|e| e.id.get() == Some(id)))
            .or_else(|| self.fighters.iter().position(|e| e.id.get().is_none()));
        let Some(index) = index else {
            self.truncated.set(true);
            return read();
        };
        self.last.set(Some(index));
        let entry = &self.fighters[index];
        entry.id.set(Some(id));
        let fact = &entry.facts[field as usize];
        if let Some(value) = fact.get() {
            return value;
        }
        let value = read();
        fact.set(Some(value));
        value
    }
}

/// One synchronous observation's roster IDs. Empty/unavailable is cached too.
/// No native pointers, allocation, frame throttling, or cross-frame lifetime.
pub struct RosterSnapshot<const N: usize = 8> {
    /// Runtime value value used by RosterSnapshot..
    value: Cell<Option<Option<[Option<u32>; N]>>>,
}
impl<const N: usize> Default for RosterSnapshot<N> {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            value: Cell::new(None),
        }
    }
}
impl<const N: usize> RosterSnapshot<N> {
    /// Returns an optional `read` value.
    pub fn read(
        &self,
        query: impl FnOnce() -> Option<[Option<u32>; N]>,
    ) -> Option<[Option<u32>; N]> {
        if let Some(value) = self.value.get() {
            return value;
        }
        let value = query();
        self.value.set(Some(value));
        value
    }
}
