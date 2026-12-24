//! Copied projectile evidence; never native pointers or exhaustive discovery.
use std::cell::Cell;

pub use game_reader_api::objects::{ObjectInformation, ProjectileKey, Sources, SOURCE_CAPACITY};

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
