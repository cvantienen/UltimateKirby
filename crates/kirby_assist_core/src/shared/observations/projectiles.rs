//! Copied, bounded projectile evidence; never native pointers or exhaustive discovery.
use std::cell::Cell;

/// A new native ATTACK on a reused object is a fresh opportunity, not the
/// previous shot. No wall-clock cooldown or permanent object-ID blacklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectileKey {
    /// Native projectile battle-object ID.
    pub id: u32,
    /// ATTACK generation, or zero for an item seen only in the current native index.
    pub generation: u32,
}

/// Recorder's attack-observed weapon/item scalars. Owner is the raw native
/// owner ID, not a resolved fighter or a guarantee about reflection ownership.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ObjectInformation {
    pub id: u32,
    pub kind: i32,
    pub owner: u64,
    pub status: i32,
    pub position: [f32; 3],
    pub velocity: [f32; 2],
    pub active_attacks: u16,
}

/// Base facts shared by defense consumers within one synchronous observation.
/// Team and ATTACK generation are not native allocation/ownership tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileInformation {
    pub key: ProjectileKey,
    pub kind: i32,
    pub status: i32,
    pub team: u64,
    pub stopped: bool,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
}
impl ProjectileInformation {
    pub fn hostile_to(self, team: u64) -> bool {
        team != u64::MAX && self.team != u64::MAX && self.team != team
    }
    pub fn projectile(self) -> bool {
        super::battle_objects::is_projectile(self.key.id, self.kind, self.status)
    }
}

/// Missing evidence is cached too. Overflow reads through without evicting
/// another identity. Construct anew at callback exit; no cross-frame freshness.
pub struct ProjectileSnapshot<const N: usize = SOURCE_CAPACITY> {
    entries: [Cell<Option<(ProjectileKey, Option<ProjectileInformation>)>>; N],
    sources: Cell<Option<[Option<ProjectileKey>; SOURCE_CAPACITY]>>,
}
impl<const N: usize> Default for ProjectileSnapshot<N> {
    fn default() -> Self {
        Self {
            entries: std::array::from_fn(|_| Cell::new(None)),
            sources: Cell::new(None),
        }
    }
}
impl<const N: usize> ProjectileSnapshot<N> {
    pub fn sources(
        &self,
        read: impl FnOnce() -> [Option<ProjectileKey>; SOURCE_CAPACITY],
    ) -> [Option<ProjectileKey>; SOURCE_CAPACITY] {
        if let Some(value) = self.sources.get() {
            return value;
        }
        let value = read();
        self.sources.set(Some(value));
        value
    }
    pub fn read(
        &self,
        key: ProjectileKey,
        read: impl FnOnce() -> Option<ProjectileInformation>,
    ) -> Option<ProjectileInformation> {
        if let Some(value) = self
            .entries
            .iter()
            .filter_map(Cell::get)
            .find(|(id, _)| *id == key)
        {
            return value.1;
        }
        let value = read().filter(|value| {
            value.key == key
                && value
                    .position
                    .iter()
                    .chain(value.velocity.iter())
                    .all(|v| v.is_finite())
        });
        if let Some(slot) = self.entries.iter().find(|slot| slot.get().is_none()) {
            slot.set(Some((key, value)));
        }
        value
    }
}

mod sources {
    //! Bounded atomic projectile identity and generation tracking.
    use super::ProjectileKey;
    use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

    /// Fixed number of projectile source entries retained by [`Sources`].
    pub const SOURCE_CAPACITY: usize = 32;
    /// Sentinel marking a vacant slot in the packed atomic record array.
    const EMPTY_SOURCE: u64 = u64::MAX;

    /// Bounded, allocation-free tracker of projectile identities that have
    /// attacked, pairing each battle-object ID with the generation of its attack.
    ///
    /// Records are packed into atomics so a concurrent snapshot always observes a
    /// coherent ID/generation pair. Only copied IDs are retained, never native
    /// pointers; callers revalidate identity and team before reading geometry.
    pub struct Sources {
        /// Packed `generation << 32 | id` records; `EMPTY_SOURCE` marks vacancy.
        records: [AtomicU64; SOURCE_CAPACITY],
        /// Round-robin replacement cursor used once every record is occupied.
        next: AtomicUsize,
        /// Monotonic wrapping counter assigned to each observed attack.
        generation: AtomicU32,
    }

    impl Default for Sources {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Sources {
        /// Constructs an empty tracker with generation zero.
        pub const fn new() -> Self {
            Self {
                records: [const { AtomicU64::new(EMPTY_SOURCE) }; SOURCE_CAPACITY],
                next: AtomicUsize::new(0),
                generation: AtomicU32::new(0),
            }
        }

        /// Records a weapon/item attack, advancing its generation. Non-projectile
        /// categories are ignored. An already tracked object is refreshed in place
        /// so a reused article or a fresh attack phase is not suppressed.
        pub fn remember(&self, id: u32) {
            if !matches!(
                id >> 28,
                crate::shared::observations::battle_objects::OBJECT_CATEGORY_WEAPON
                    | crate::shared::observations::battle_objects::OBJECT_CATEGORY_ITEM
            ) {
                return;
            }
            let generation = self
                .generation
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_add(1);
            let record = (u64::from(generation) << 32) | u64::from(id);
            let mut vacant = None;
            for (index, slot) in self.records.iter().enumerate() {
                let old = slot.load(Ordering::Relaxed);
                if old != EMPTY_SOURCE && old as u32 == id {
                    slot.store(record, Ordering::Relaxed);
                    return;
                }
                if old == EMPTY_SOURCE {
                    vacant.get_or_insert(index);
                }
            }
            // Reuse a vacant slot before evicting a live projectile.
            let index = vacant
                .unwrap_or_else(|| self.next.fetch_add(1, Ordering::Relaxed) % SOURCE_CAPACITY);
            self.records[index].store(record, Ordering::Relaxed);
        }

        /// Copies every occupied record into an owned optional key array.
        pub fn snapshot(&self) -> [Option<ProjectileKey>; SOURCE_CAPACITY] {
            std::array::from_fn(|index| {
                let record = self.records[index].load(Ordering::Relaxed);
                (record != EMPTY_SOURCE).then_some(ProjectileKey {
                    id: record as u32,
                    generation: (record >> 32) as u32,
                })
            })
        }

        /// Clears the first record matching `id` without erasing a record that a
        /// concurrent `remember` has already replaced.
        pub fn forget(&self, id: u32) {
            for slot in &self.records {
                let old = slot.load(Ordering::Relaxed);
                if old != EMPTY_SOURCE
                    && old as u32 == id
                    && slot
                        .compare_exchange(old, EMPTY_SOURCE, Ordering::Relaxed, Ordering::Relaxed)
                        .is_ok()
                {
                    break;
                }
            }
        }

        /// Empties every slot and resets the cursor. The generation counter is
        /// deliberately retained so reused IDs cannot collide with stale history.
        pub fn clear(&self) {
            for slot in &self.records {
                slot.store(EMPTY_SOURCE, Ordering::Relaxed);
            }
            self.next.store(0, Ordering::Relaxed);
        }
    }
}
pub use sources::{Sources, SOURCE_CAPACITY};
