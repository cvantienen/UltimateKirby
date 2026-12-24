//! Guarded AttackData fields. Offsets are from the size and offset
//! assertions in blu-dev/smash-rs src/app/modules/attack.rs. The pinned
//! skyline-smash binding describes only the prefix through 0x61.
use super::{observe_query, unavailable_observation, Key, Query};

const END: usize = 0xa7;

// Copy inside the attack_data borrow, before any other game getter. Only
// the named spans are read. Neither opaque bytes nor pointers enter recordings.
#[cfg(not(test))]
pub(super) unsafe fn copy(pointer: *const super::native::AttackGeometry) -> Option<[u8; END]> {
    use crate::game_reader::{frame_clock, memory};
    // The counter address is installed only on a verified 13.0.5 mapping.
    if frame_clock::counter().is_none() || !memory::readable(pointer as usize, END) {
        return None;
    }
    copy_fields(pointer.cast())
}

// Keep recording and live observation offsets in one place. The copy owns these
// bytes, including the presence flag, even after the native lease expires.
pub(super) fn apply(geometry: &mut super::native::AttackGeometry, data: &[u8; END]) {
    geometry.shape = u32::from(data[0x73]);
    geometry.no_scale = data[0x63];
    geometry.shield = data[0x64];
    geometry.reflectable = data[0x65];
    geometry.absorbable = data[0x66];
    geometry.catch_only = data[0x6b];
    geometry.properties_known = 1;
}

// The caller supplies readable bytes up to END under the same callback lease.
unsafe fn copy_fields(src: *const u8) -> Option<[u8; END]> {
    let mut data = [0; END];
    for span in [
        0x62..0x6f,
        0x70..0x77,
        0x78..0x82,
        0x88..0x98,
        0xa0..0xa5,
        0xa6..END,
    ] {
        std::ptr::copy_nonoverlapping(src.add(span.start), data.as_mut_ptr().add(span.start), span.len());
    }
    valid(&data).then_some(data)
}

// Reject a mismatched layout before reporting even a single capability.
// Inspect bytes as integers, never as native Rust bools or enums.
fn valid(data: &[u8; END]) -> bool {
    data[0x62] <= 3
        && data[0x6a] <= 8
        && data[0x73] <= 2
        && [
            0x63..0x6a,
            0x6b..0x6f,
            0x70..0x71,
            0x72..0x73,
            0x7c..0x7e,
            0x80..0x82,
            0xa4..0xa5,
            0xa6..END,
        ]
        .into_iter()
        .all(|span| data[span].iter().all(|&byte| byte <= 1))
}

pub(super) fn record(id: u32, slot: i32, secondary: bool, update: u64, data: Option<[u8; END]>) {
    let Some(data) = data else {
        unavailable_observation();
        return;
    };
    let args = [slot as u64, u64::from(secondary), 0, 0, 0];
    let byte = |offset: usize| u64::from(data[offset]);
    let word = |offset: usize| u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
    for (query, value) in [
        (Query::AttackSetOff, byte(0x62)),
        (Query::AttackNoScale, byte(0x63)),
        (Query::AttackShield, byte(0x64)),
        (Query::AttackReflectable, byte(0x65)),
        (Query::AttackAbsorbable, byte(0x66)),
        (Query::AttackDirect, byte(0x67)),
        (Query::AttackNoInvincible, byte(0x68)),
        (Query::AttackNoXlu, byte(0x69)),
        (Query::AttackLrCheck, byte(0x6a)),
        (Query::AttackCatch, byte(0x6b)),
        (Query::AttackNoTeam, byte(0x6c)),
        (Query::AttackNoStop, byte(0x6d)),
        (Query::AttackNoEffect, byte(0x6e)),
        (Query::AttackSpeed, byte(0x70)),
        (Query::AttackRegion, byte(0x71)),
        (Query::AttackIgnoreDown, byte(0x72)),
        (Query::AttackShape, byte(0x73)),
        (
            Query::AttackSubShieldRaw,
            u64::from(u16::from_le_bytes([data[0x74], data[0x75]])),
        ),
        (Query::AttackCameraQuake, byte(0x76)),
        (Query::AttackSerialHitFrame, u64::from(word(0x78))),
        (Query::AttackForceReaction, byte(0x7c)),
        (Query::AttackNoAttackerLog, byte(0x7d)),
        (Query::AttackNoWeightReaction, byte(0x7e)),
        (Query::AttackNoReactionSearch, byte(0x7f)),
        (Query::AttackKeepRumble, byte(0x80)),
        (Query::AttackCompositionSpeed, byte(0x81)),
        (
            Query::AttackTargetPositionNode,
            u64::from_le_bytes(data[0x88..0x90].try_into().unwrap()),
        ),
        (Query::AttackTargetPositionX, u64::from(word(0x90))),
        (Query::AttackTargetPositionY, u64::from(word(0x94))),
        (Query::AttackTargetPositionFrame, word(0xa0) as i32 as u64),
        (Query::AttackFixedDamageSpeedUp, byte(0xa4)),
        (Query::AttackCapturedSameTime, byte(0xa6)),
    ] {
        observe_query(Key { id, query, args }, value, update);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarded_tail_preserves_flags_shape_and_signed_target_frame() {
        let mut raw = [0; END];
        raw[0x62] = 2;
        raw[0x65] = 1;
        raw[0x67] = 1;
        raw[0x73] = 2;
        raw[0x74..0x76].copy_from_slice(&0xfe01u16.to_le_bytes());
        raw[0x88..0x90].copy_from_slice(&0x0123456789u64.to_le_bytes());
        raw[0xa0..0xa4].copy_from_slice(&(-5i32).to_le_bytes());
        raw[0xa6] = 1;
        raw[0x6f] = 0xff; // unnamed byte
        let data = unsafe { copy_fields(raw.as_ptr()) }.unwrap();
        assert_eq!(data[0x6f], 0);
        let mut geometry: super::super::native::AttackGeometry = unsafe { std::mem::zeroed() };
        apply(&mut geometry, &data);
        assert_eq!(geometry.shape, 2);
        assert_eq!((geometry.properties_known, geometry.reflectable, geometry.absorbable), (1, 1, 0));
        assert_eq!((geometry.no_scale, geometry.shield, geometry.catch_only), (0, 0, 0));
        super::super::clear();
        record(0x10000001, 7, false, 1, Some(data));
        super::super::observations(|queries, _, _| {
            let value = |query: Query| queries.iter().find(|q| q.query == query as u16).unwrap().value;
            assert!(queries
                .iter()
                .all(|q| q.object == 0x10000001 && q.args == [7, 0, 0, 0, 0]));
            assert_eq!(value(Query::AttackReflectable), 1);
            assert_eq!(value(Query::AttackAbsorbable), 0);
            assert_eq!(value(Query::AttackDirect), 1);
            assert_eq!(value(Query::AttackShape), 2);
            assert_eq!(value(Query::AttackSubShieldRaw), 0xfe01);
            assert_eq!(value(Query::AttackTargetPositionNode), 0x0123456789);
            assert_eq!(value(Query::AttackTargetPositionFrame), (-5i32) as u64);
            assert_eq!(value(Query::AttackCapturedSameTime), 1);
        });
        super::super::clear();
    }

    #[test]
    fn attack_flags_require_canonical_bytes_and_known_shapes() {
        let mut data = [0; END];
        data[0x65] = 1;
        data[0x73] = 2;
        data[0x74] = 0xff;
        assert!(valid(&data));
        for offset in [0x63, 0x65, 0x66, 0x67, 0x73, 0x80, 0xa6] {
            let mut bad = data;
            bad[offset] = 3;
            assert!(!valid(&bad));
        }
    }
}
