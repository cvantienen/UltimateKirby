//! Synchronous process-local requests. Only primitive arguments and a caller-owned
//! byte buffer cross the ABI. The bridge codec versions and bounds each reply.
use super::{FighterData, Span, GRAB_STATUSES, KIND_COUNT};
use crate::bridge;
use serde::{Deserialize, Serialize};

/// (schema, kind, query, output, capacity) -> initialized bytes, or zero.
pub type Provider = unsafe extern "C" fn(u32, i32, u32, *mut u8, usize) -> usize;
const VERSION: u32 = 1;
const MOTIONS: u32 = 1;
const REACH: u32 = 2;
const GRAB: u32 = 3; // plus standing, dash or pivot index
const MAX_BYTES: usize = 2048;

#[derive(Serialize, Deserialize)]
struct Motion {
    hash: u64,
    total: Option<u16>,
    damaging: bool,
    active: [Option<Span>; 16],
}

type Motions = [Option<Motion>; 16];

#[cfg(not(feature = "reader"))]
fn motions(fighter: &FighterData) -> Option<Motions> {
    let mut facts = [const { None }; 16];
    let mut slots = facts.iter_mut();
    for data in &fighter.moves {
        for &hash in &data.motions {
            let mut active = [None; 16];
            for (i, &span) in data.active.iter().enumerate() {
                *active.get_mut(i)? = Some(span);
            }
            *slots.next()? = Some(Motion {
                hash,
                total: data.total,
                damaging: data.has_damage_data(),
                active,
            });
        }
    }
    Some(facts)
}

/// Serve only initialized data. Never trigger catalog parsing from a reader call.
///
/// # Safety
/// `output` must be exclusively writable for `capacity` bytes during this call.
#[cfg(not(feature = "reader"))]
pub unsafe extern "C" fn provide(
    version: u32,
    kind: i32,
    query: u32,
    output: *mut u8,
    capacity: usize,
) -> usize {
    if version != VERSION
        || kind as usize >= KIND_COUNT
        || output.is_null()
        || !(1..=MAX_BYTES).contains(&capacity)
    {
        return 0;
    }
    let Some(Ok(rows)) = super::FIGHTERS.get() else {
        return 0;
    };
    let Ok(index) = rows.binary_search_by_key(&kind, |row| row.kind) else {
        return 0;
    };
    let out = unsafe { std::slice::from_raw_parts_mut(output, capacity) };
    match query {
        MOTIONS => motions(&rows[index]).and_then(|facts| bridge::encode(&facts, out)),
        REACH => bridge::encode(&super::reach(kind), out),
        _ => query
            .checked_sub(GRAB)
            .and_then(|slot| GRAB_STATUSES.get(slot as usize))
            .and_then(|&status| super::ordinary_grab(kind, status))
            .and_then(|grab| bridge::encode(&grab, out)),
    }
    .unwrap_or(0)
}

#[cfg(feature = "reader")]
mod reader {
    use super::super::{GrabReference, MoveData};
    use super::*;
    type Reach = (Option<f32>, Option<f32>);
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    };

    static PROVIDER: OnceLock<Provider> = OnceLock::new();
    static CACHE: [OnceLock<FighterData>; KIND_COUNT] = [const { OnceLock::new() }; KIND_COUNT];
    static LOADING: [AtomicBool; KIND_COUNT] = [const { AtomicBool::new(false) }; KIND_COUNT];

    /// Install the process-lifetime provider before enabling acquisition.
    pub fn install_provider(provider: Provider) -> bool {
        PROVIDER.set(provider).is_ok()
    }

    fn request<T: serde::de::DeserializeOwned, const N: usize>(kind: i32, query: u32) -> Option<T> {
        if kind as usize >= KIND_COUNT {
            return None;
        }
        let provider = PROVIDER.get()?;
        let mut out = [0; N];
        let size = unsafe { provider(VERSION, kind, query, out.as_mut_ptr(), N) };
        bridge::decode(out.get(..size)?)
    }

    pub fn ordinary_grab(kind: i32, status: i32) -> Option<GrabReference> {
        let slot = GRAB_STATUSES.iter().position(|&known| known == status)?;
        let grab = request::<GrabReference, 16>(kind, GRAB + slot as u32)?;
        (grab.first > 0
            && grab.first <= grab.last
            && grab.last <= 120
            && grab.reach.is_none_or(|value| (1.0..=60.0).contains(&value)))
        .then_some(grab)
    }

    // Tuning changes during play, so unlike motion windows it must not be cached.
    pub(crate) fn reach(kind: i32) -> Reach {
        let (poke, grab) = request::<Reach, 16>(kind, REACH).unwrap_or_default();
        let valid = |v: &f32| v.is_finite() && *v > 0.;
        (poke.filter(valid), grab.filter(valid))
    }

    fn load(kind: i32) -> Option<FighterData> {
        let facts = request::<Motions, MAX_BYTES>(kind, MOTIONS)?;
        let mut moves = Vec::new();
        for fact in facts.into_iter().flatten() {
            if fact
                .active
                .iter()
                .flatten()
                .any(|span| span.first == 0 || span.first > span.last)
            {
                return None;
            }
            moves.push(MoveData {
                name: String::new(),
                total: fact.total,
                landing_lag: None,
                active: fact.active.into_iter().flatten().collect(),
                motions: vec![fact.hash],
                whiff_eligible: false,
                damaging: fact.damaging,
            });
        }
        Some(FighterData {
            kind,
            name: String::new(),
            stats: Vec::new(),
            moves,
        })
    }

    /// Only observed kinds acquire a motion projection. Never wait on a racing
    /// load, and never cache an absent provider or a rejected response.
    pub fn fighter(kind: i32) -> Option<&'static FighterData> {
        let index = kind as usize;
        let slot = CACHE.get(index)?;
        if slot.get().is_none() && !LOADING[index].swap(true, Ordering::Acquire) {
            if slot.get().is_none() {
                if let Some(row) = load(kind) {
                    let _ = slot.set(row);
                }
            }
            LOADING[index].store(false, Ordering::Release);
        }
        slot.get()
    }
}

#[cfg(feature = "reader")]
pub(super) use reader::reach;
#[cfg(feature = "reader")]
pub use reader::{fighter, install_provider, ordinary_grab};

#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;
