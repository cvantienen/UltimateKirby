//! Copied projectile evidence; never native pointers or exhaustive discovery.
use std::cell::Cell;

/// A new native ATTACK on a reused object is a fresh opportunity, not the
/// previous shot. No wall-clock cooldown or permanent object-ID blacklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

type ProjectileEntry = (ProjectileKey, Option<ProjectileInformation>);

/// Missing evidence is cached too. Overflow reads through without evicting
/// another identity. Construct anew at callback exit; no cross-frame freshness.
pub struct ProjectileSnapshot<const N: usize = SOURCE_CAPACITY> {
    entries: [Cell<Option<ProjectileEntry>>; N],
    sources: std::cell::OnceCell<Vec<ProjectileKey>>,
}
impl<const N: usize> Default for ProjectileSnapshot<N> {
    fn default() -> Self {
        Self { entries: std::array::from_fn(|_| Cell::new(None)), sources: std::cell::OnceCell::new() }
    }
}
thread_local! {
    static SCRATCH: Cell<Vec<ProjectileKey>> = const { Cell::new(Vec::new()) };
}

impl<const N: usize> Drop for ProjectileSnapshot<N> {
    fn drop(&mut self) {
        if let Some(mut keys) = self.sources.take() {
            keys.clear();
            let _ = SCRATCH.try_with(|scratch| scratch.set(keys));
        }
    }
}

impl<const N: usize> ProjectileSnapshot<N> {
    pub fn sources(&self, read: impl FnOnce(&mut Vec<ProjectileKey>)) -> &[ProjectileKey] {
        self.sources.get_or_init(|| {
            let mut keys = SCRATCH.with(Cell::take);
            read(&mut keys);
            keys
        })
    }
    pub fn read(
        &self,
        key: ProjectileKey,
        read: impl FnOnce() -> Option<ProjectileInformation>,
    ) -> Option<ProjectileInformation> {
        // Entries fill from the front. Do not scan unused slots on a miss.
        for slot in &self.entries {
            let Some((id, value)) = slot.get() else { break };
            if id == key { return value; }
        }
        let value = read().filter(|value| {
            value.key == key && value.position.iter().chain(value.velocity.iter()).all(|v| v.is_finite())
        });
        if let Some(slot) = self.entries.iter().find(|slot| slot.get().is_none()) {
            slot.set(Some((key, value)));
        }
        value
    }
}

mod sources {
    //! Atomic ID/generation pairs. Grow in reusable pages instead of evicting live objects.
    use super::ProjectileKey;
    use std::sync::{OnceLock, atomic::{AtomicU32, AtomicU64, Ordering}};

    /// Initial page and lookup-cache size. Neither limits the number of sources.
    pub const SOURCE_CAPACITY: usize = 32;
    const EMPTY_SOURCE: u64 = u64::MAX;

    struct Page {
        records: [AtomicU64; SOURCE_CAPACITY],
        next: OnceLock<Box<Page>>,
    }

    impl Page {
        const fn new() -> Self {
            Self { records: [const { AtomicU64::new(EMPTY_SOURCE) }; SOURCE_CAPACITY], next: OnceLock::new() }
        }
    }

    pub struct Sources {
        first: Page,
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
            Self { first: Page::new(), generation: AtomicU32::new(0) }
        }

        fn pages(&self) -> impl Iterator<Item = &Page> {
            std::iter::successors(Some(&self.first), |page| page.next.get().map(Box::as_ref))
        }

        pub fn iter(&self) -> impl Iterator<Item = ProjectileKey> + '_ {
            self.pages().flat_map(|page| &page.records).filter_map(|slot| {
                let record = slot.load(Ordering::Relaxed);
                (record != EMPTY_SOURCE).then_some(ProjectileKey {
                    id: record as u32, generation: (record >> 32) as u32,
                })
            })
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
            let generation = self.generation.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
            let record = (u64::from(generation) << 32) | u64::from(id);
            'retry: loop {
                let mut vacant = None;
                let mut last = &self.first;
                for page in self.pages() {
                    last = page;
                    for slot in &page.records {
                        let old = slot.load(Ordering::Relaxed);
                        if old != EMPTY_SOURCE && old as u32 == id {
                            if slot.compare_exchange(old, record, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                                return;
                            }
                            continue 'retry;
                        } else if old == EMPTY_SOURCE {
                            vacant.get_or_insert(slot);
                        }
                    }
                }
                if let Some(slot) = vacant {
                    if slot.compare_exchange(EMPTY_SOURCE, record, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                        return;
                    }
                } else {
                    last.next.get_or_init(|| Box::new(Page::new()));
                }
            }
        }

        /// Clears the first record matching `id` without erasing a record that a
        /// concurrent `remember` has already replaced.
        pub fn forget(&self, id: u32) {
            for slot in self.pages().flat_map(|page| &page.records) {
                let old = slot.load(Ordering::Relaxed);
                if old != EMPTY_SOURCE
                    && old as u32 == id
                    && slot.compare_exchange(old, EMPTY_SOURCE, Ordering::Relaxed, Ordering::Relaxed).is_ok()
                {
                    break;
                }
            }
        }

        /// Empties every slot for reuse. The generation counter is
        /// deliberately retained so reused IDs cannot collide with stale history.
        pub fn clear(&self) {
            for slot in self.pages().flat_map(|page| &page.records) {
                slot.store(EMPTY_SOURCE, Ordering::Relaxed);
            }
        }
    }
}
pub use sources::{Sources, SOURCE_CAPACITY};
