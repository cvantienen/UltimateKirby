//! Copied battle object identities and native roster entries.
/// Maximum number of fighter current slots in the roster.
pub use crate::FIGHTER_CAPACITY;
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

/// One manager walk. Entry ordinals are not fighter slots: partners share an entry.
#[derive(Clone, Copy, Default)]
pub struct ManagerRoster {
    pub ids: FightersInGame,
    pub missing: u64,
    pub entries: [RosterEntry; 8],
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct RosterEntry {
    pub entry: i32,
    pub body: u64,
    /// Replay diagnostic code; zero denotes an unused ordinal.
    pub reason: u8,
}

pub fn append_fighter(roster: &mut FightersInGame, id: u32) {
    // Ignore invalid IDs or duplicates.
    if id >> BITSHIFT_CATEGORY != OBJECT_CATEGORY_FIGHTER || roster.contains(&Some(id)) {
        return;
    }
    if let Some(slot) = roster.iter_mut().find(|slot| slot.is_none()) {
        *slot = Some(id);
    }
}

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

mod sources {
    //! Atomic ID/generation pairs. Grow in reusable pages instead of evicting live objects.
    use super::ProjectileKey;
    use std::sync::{
        atomic::{AtomicU32, AtomicU64, Ordering},
        OnceLock,
    };

    /// Initial page and lookup-cache size. Neither limits the number of sources.
    pub const SOURCE_CAPACITY: usize = 32;
    const EMPTY_SOURCE: u64 = u64::MAX;

    struct Page {
        records: [AtomicU64; SOURCE_CAPACITY],
        next: OnceLock<Box<Page>>,
    }

    impl Page {
        const fn new() -> Self {
            Self {
                records: [const { AtomicU64::new(EMPTY_SOURCE) }; SOURCE_CAPACITY],
                next: OnceLock::new(),
            }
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
            Self {
                first: Page::new(),
                generation: AtomicU32::new(0),
            }
        }

        fn pages(&self) -> impl Iterator<Item = &Page> {
            std::iter::successors(Some(&self.first), |page| page.next.get().map(Box::as_ref))
        }

        pub fn iter(&self) -> impl Iterator<Item = ProjectileKey> + '_ {
            self.pages()
                .flat_map(|page| &page.records)
                .filter_map(|slot| {
                    let record = slot.load(Ordering::Relaxed);
                    (record != EMPTY_SOURCE).then_some(ProjectileKey {
                        id: record as u32,
                        generation: (record >> 32) as u32,
                    })
                })
        }

        /// Records a weapon/item attack, advancing its generation. Non-projectile
        /// categories are ignored. An already tracked object is refreshed in place
        /// so a reused article or a fresh attack phase is not suppressed.
        pub fn remember(&self, id: u32) {
            if !matches!(
                id >> super::BITSHIFT_CATEGORY,
                super::OBJECT_CATEGORY_WEAPON | super::OBJECT_CATEGORY_ITEM
            ) {
                return;
            }
            let generation = self
                .generation
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_add(1);
            let record = (u64::from(generation) << 32) | u64::from(id);
            'retry: loop {
                let mut vacant = None;
                let mut last = &self.first;
                for page in self.pages() {
                    last = page;
                    for slot in &page.records {
                        let old = slot.load(Ordering::Relaxed);
                        if old != EMPTY_SOURCE && old as u32 == id {
                            if slot
                                .compare_exchange(old, record, Ordering::Relaxed, Ordering::Relaxed)
                                .is_ok()
                            {
                                return;
                            }
                            continue 'retry;
                        } else if old == EMPTY_SOURCE {
                            vacant.get_or_insert(slot);
                        }
                    }
                }
                if let Some(slot) = vacant {
                    if slot
                        .compare_exchange(
                            EMPTY_SOURCE,
                            record,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        )
                        .is_ok()
                    {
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
                    && slot
                        .compare_exchange(old, EMPTY_SOURCE, Ordering::Relaxed, Ordering::Relaxed)
                        .is_ok()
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
