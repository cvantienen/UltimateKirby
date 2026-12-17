//! Fixed game-thread capture scope, independent of assistance and recording storage.
#[derive(Clone, Copy)]
pub(crate) struct CaptureProfile {
    pub surfaces: bool,
    pub stocks: bool,
    pub objects: bool,
    pub attack_sources: bool,
}

pub(crate) const INDEPENDENT: CaptureProfile = CaptureProfile {
    surfaces: false,
    stocks: false,
    objects: false,
    attack_sources: true,
};

pub(crate) const BATTLE_LOG: CaptureProfile = CaptureProfile {
    surfaces: true,
    stocks: true,
    objects: true,
    ..INDEPENDENT
};

// Pace native reads by elapsed time, independently of controller poll frequency.
pub(super) const BATTLE_LOG_INTERVAL: std::time::Duration = std::time::Duration::from_millis(12);
pub(super) const FIGHTER_CALLBACK_FALLBACK: std::time::Duration = std::time::Duration::from_millis(32);

// Two fighters per capture, rotating through larger rosters.
pub(crate) const DETAIL_FIGHTERS: usize = 2;

pub(crate) const OBJECT_CAPACITY: usize = 32;
pub(crate) const ATTACK_CAPACITY: i32 = 8;
pub(crate) const AUXILIARY_READ_LIMIT: u32 = 512;
// One trump press can require 1 origin + 2 * (100 steps + 6 refinements).
// Leave space for concurrent ground support and the required tech reserve.
pub(crate) const RAY_PROBE_LIMIT: u32 = 213 + 18 + REQUIRED_RAY_RESERVE;
pub(crate) const ATTACK_GEOMETRY_LIMIT: u32 = 32;
pub(crate) const JOINT_PROBE_LIMIT: u32 = 64;
pub(crate) const REQUIRED_READ_RESERVE: u32 = 64;
pub(crate) const REQUIRED_RAY_RESERVE: u32 = 32;

thread_local! {
    static ADDITIONAL_READS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts profile-added scalar reads, not elapsed time or all lifecycle native calls.
#[cfg(test)]
pub(crate) fn additional_native_reads() -> u64 {
    ADDITIONAL_READS.with(std::cell::Cell::get)
}

pub(super) fn count_additional_read() {
    ADDITIONAL_READS.with(|reads| reads.set(reads.get().saturating_add(1)));
}
