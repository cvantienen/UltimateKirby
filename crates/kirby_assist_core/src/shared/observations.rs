//! Observation contracts passed from the game adapter to policies.

pub mod battle_objects {
    //! Bounded copied identities and candidate selection; no native pointers.
    /// Maximum number of fighter current slots in the roster.
    pub const FIGHTER_CAPACITY: usize = 16;
    /// Object category for fighters.
    pub const OBJECT_CATEGORY_FIGHTER: u32 = 0;
    /// Object category for weapons.
    pub const OBJECT_CATEGORY_WEAPON: u32 = 1;
    /// Object category for items.
    pub const OBJECT_CATEGORY_ITEM: u32 = 4;
    /// Weapon kind for Pikmin Pikmin.
    pub const WEAPON_KIND_PIKMIN_PIKMIN: i32 = 0x9d;
    /// Weapon kind for Rosetta Tico.
    pub const WEAPON_KIND_ROSETTA_TICO: i32 = 0xe6;
    /// Bitshift amount (28) for extracting the category from an object ID.
    /// That label is a 32-bit number.
    /// Smash stores the object’s category in the first four bits and other identifying information in the remaining 28
    pub const BITSHIFT_CATEGORY: u32 = 28;
    /// Array holding current fighters in game.
    /// Each slot can hold an optional fighter ID; empty slots are None.
    pub type FightersInGame = [Option<u32>; FIGHTER_CAPACITY];

    /// Recieves a mutable reference to a fighter roster and a fighter ID to append.
    pub fn append_fighter(roster: &mut FightersInGame, id: u32) {
        // Ignore invalid IDs or duplicates.
        if id >> BITSHIFT_CATEGORY != OBJECT_CATEGORY_FIGHTER || roster.contains(&Some(id)) {
            return;
        }
        if let Some(slot) = roster.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(id);
        }
    }

    /// Extra actors must not turn roster ordinals into indices of eight-slot
    /// policy arrays. Keep the nearest relevant candidates when those arrays fill.
    pub fn insert_nearest<T: Copy, const N: usize>(
        targets: &mut [Option<T>; N],
        candidate: T,
        distance: impl Fn(T) -> f32,
    ) {
        let candidate_distance = distance(candidate);
        if !candidate_distance.is_finite() || candidate_distance < 0. {
            return;
        }
        if let Some(slot) = targets.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(candidate);
            return;
        }
        let Some((farthest, far_distance)) = targets
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.map(|t| (i, distance(t))))
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            return;
        };
        if candidate_distance < far_distance {
            targets[farthest] = Some(candidate);
        }
    }

    pub fn distance_squared(from: [f32; 2], to: [f32; 2]) -> f32 {
        (to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)
    }

    /// Returns whether an object ID represents a weapon or item projectile.
    pub fn is_projectile(id: u32, kind: i32, status: i32) -> bool {
        match id >> BITSHIFT_CATEGORY {
            OBJECT_CATEGORY_WEAPON => {
                kind != WEAPON_KIND_ROSETTA_TICO
                    && !(kind == WEAPON_KIND_PIKMIN_PIKMIN
                        && matches!(
                            status,
                            crate::fighters::native_states::status::LANDING_LIGHT
                                ..=crate::fighters::native_states::status::LANDING_FALL_SPECIAL
                        ))
            }
            OBJECT_CATEGORY_ITEM => true,
            _ => false,
        }
    }

    /// Entry-based damage attribution cannot distinguish two Ice Climbers on
    /// opposite sides. Preserve agreement; return no invented side on conflict.
    #[derive(Default)]
    pub struct EntryDirection {
        side: Option<f32>,
        conflict: bool,
    }
    impl EntryDirection {
        /// Records the time of the latest fighter observation.
        pub fn observe(&mut self, direction: f32) {
            if !direction.is_finite() || self.side.is_some_and(|side| side != direction) {
                self.conflict = true;
            }
            self.side = Some(direction);
        }
        pub fn direction(&self) -> Option<f32> {
            if self.conflict {
                None
            } else {
                self.side
            }
        }
    }
}

pub mod gameplay;
pub mod observation {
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
        discovered: Option<i64>,
    }
    impl ObservationSetup {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self { discovered: None }
        }
        pub fn needed(&self, tick: i64, evaluated: bool, discover: bool) -> bool {
            !evaluated || (discover && self.discovered != Some(tick))
        }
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
        last: Cell<GroundSupportCache>,
    }
    impl GroundSupportSnapshot {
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
        facts: [Cell<Option<Fact>>; FIELDS],
    }
    /// At most eight fighter identities; an unexpected extra identity reads through.
    /// Construction allocates no heap memory and does not read the game eagerly.
    pub type ObservationSnapshot = ObservationSnapshotSized<8>;
    /// Observation snapshot for a fixed number of fighters. Stores copied facts and identities for passive analysis.
    pub struct ObservationSnapshotSized<const N: usize> {
        fighters: [Fighter; N],
        last: Cell<Option<usize>>,
    }
    impl<const N: usize> Default for ObservationSnapshotSized<N> {
        /// Observation snapshot for a fixed number of fighters. Stores copied facts and identities for passive analysis.
        fn default() -> Self {
            Self {
                last: Cell::new(None),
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
}
pub(crate) mod projectile_geometry;
pub use projectile_geometry::NativeAttackWorldFacts;
pub mod state {
    //! Normalize game facts into small Rust values that policy can understand.
    //! Scenario names describe observations, not game commands. Most variants are
    //! extension points; the current live adapter publishes Clatter and Tech only.
    //!
    //! Traits at the bottom define a contract for the generic runtime/examples.
    //! They do not automatically read game memory or install native callbacks.

    /// simple label that tells the generic assist engine what it knows about the fighter
    /// It allows the engine to differentiate between known fighters, unknown fighters, and Kirby specifically.
    /// ***
    /// Need to analyse more, may be extended in the future to include other specific fighters and unique modes/modifiers.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum FighterKind {
        /// `Kirby` option in the `FighterKind` Smash policy state.
        Kirby,
        /// `Other` option in the `FighterKind` Smash policy state.
        Other,
        /// `Unknown` option in the `FighterKind` Smash policy state.
        Unknown,
    }

    /// A normalized situation that can activate an assistance rule.
    /// The priority order follows the Training Modpack's public mash selection
    /// flow: specific defensive situations win over broad grounded/airborne ones.
    #[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
    pub enum Scenario {
        /// `Tech` option in the `Scenario` Smash policy state.
        Tech,
        /// `Clatter` option in the `Scenario` Smash policy state.
        Clatter,
        /// `Tumble` option in the `Scenario` Smash policy state.
        Tumble,
        /// `Hitstun` option in the `Scenario` Smash policy state.
        Hitstun,
        /// `Parry` option in the `Scenario` Smash policy state.
        Parry,
        /// `Footstool` option in the `Scenario` Smash policy state.
        Footstool,
        /// `Landing` option in the `Scenario` Smash policy state.
        Landing,
        /// `Ledge` option in the `Scenario` Smash policy state.
        Ledge,
        /// `Grounded` option in the `Scenario` Smash policy state.
        Grounded,
        /// `Airborne` option in the `Scenario` Smash policy state.
        Airborne,
        // Sentinel for an unused observation/rule slot; it is not an active tool.
        #[default]
        /// `None` option in the `Scenario` Smash policy state.
        None,
    }

    impl Scenario {
        /// Lower values have higher precedence when multiple samples are active.
        pub const fn priority(self) -> u8 {
            match self {
                Self::Tech => 0,
                Self::Clatter => 1,
                Self::Tumble => 2,
                Self::Hitstun => 3,
                Self::Parry => 4,
                Self::Footstool => 5,
                Self::Landing => 6,
                Self::Ledge => 7,
                Self::Grounded => 8,
                Self::Airborne => 9,
                Self::None => u8::MAX,
            }
        }
    }

    /// A situation supplied by a live or pretend game-state adapter.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    // Age belongs to a particular occurrence, not match time: active -> inactive
    // -> active restarts at zero. The live ScenarioCounter implements that contract.
    ///
    pub struct ScenarioSample {
        pub scenario: Scenario,
        /// Frame zero is the first frame in this scenario.
        pub frames_active: u32,
    }

    impl ScenarioSample {
        /// `EMPTY` is a configuration value used by the Smash runtime.
        pub const EMPTY: Self = Self {
            scenario: Scenario::None,
            frames_active: 0,
        };

        /// Constructs a new value with the type’s initial state.
        pub const fn new(scenario: Scenario, frames_active: u32) -> Self {
            Self {
                scenario,
                frames_active,
            }
        }
    }

    /// A small snapshot with room for overlapping conditions (for example, tumble
    /// and hitstun). The engine chooses the highest-priority active scenario.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct FighterObservation {
        /// active-frame or active-state data.
        pub active: [ScenarioSample; Self::MAX_SAMPLES],
    }

    impl FighterObservation {
        /// Sets the upper bound for samples.
        pub const MAX_SAMPLES: usize = 3;

        /// `EMPTY` is a configuration value used by the Smash runtime.
        pub const EMPTY: Self = Self {
            active: [ScenarioSample::EMPTY; Self::MAX_SAMPLES],
        };

        pub const fn one(scenario: Scenario, frames_active: u32) -> Self {
            Self {
                active: [
                    ScenarioSample::new(scenario, frames_active),
                    ScenarioSample::EMPTY,
                    ScenarioSample::EMPTY,
                ],
            }
        }

        // Return the sample WITH its age; choosing only its name would lose the
        // timing information needed by delayed/pulsing rules.
        pub fn highest_priority(self) -> Option<ScenarioSample> {
            self.active
                .into_iter()
                .filter(|sample| sample.scenario != Scenario::None)
                .min_by_key(|sample| sample.scenario.priority())
        }
    }

    impl Default for FighterObservation {
        /// Returns the default value for this type.
        fn default() -> Self {
            Self::EMPTY
        }
    }

    /// Facts that must be established before the engine may propose an action.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct RunContext {
        pub is_locally_human_controlled: bool,
        pub fighter: FighterKind,
    }

    // Compiled only by cargo test on the host; these assertions are not live
    // Switch logging or gameplay callbacks. Add regressions here for new behavior.
    #[cfg(test)]
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/unit/observations_state.rs"
    ));
}
