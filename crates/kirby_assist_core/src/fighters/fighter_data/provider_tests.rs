use super::super::{self as catalog, GrabReference};
use super::*;

#[cfg(not(feature = "reader"))]
#[test]
fn provider_preserves_catalog_windows_and_grabs_within_wire_bounds() {
    catalog::prepare_grab_references().unwrap();
    let provider: Provider = provide;
    let mut out = [0; MAX_BYTES];
    for row in catalog::all() {
        let size = unsafe { provider(VERSION, row.kind, MOTIONS, out.as_mut_ptr(), out.len()) };
        let facts: Motions = bridge::decode(&out[..size]).unwrap();
        let expected = row
            .moves
            .iter()
            .flat_map(|data| data.motions.iter().map(move |hash| (data, hash)));
        let mut received = facts.iter().flatten();
        for (data, hash) in expected {
            let fact = received.next().unwrap();
            assert_eq!(fact.hash, *hash);
            assert_eq!(fact.total, data.total);
            assert_eq!(fact.damaging, data.has_damage_data());
            assert!(fact.active.iter().flatten().eq(&data.active));
        }
        assert!(received.next().is_none());
        for (slot, &status) in GRAB_STATUSES.iter().enumerate() {
            let size =
                unsafe { provider(VERSION, row.kind, GRAB + slot as u32, out.as_mut_ptr(), 16) };
            assert_eq!(
                bridge::decode::<GrabReference>(&out[..size]),
                catalog::ordinary_grab(row.kind, status)
            );
        }
    }
    for (version, kind, query, capacity) in [
        (VERSION + 1, 0, REACH, 16),
        (VERSION, -1, REACH, 16),
        (VERSION, 0, MOTIONS, 1),
        (VERSION, 0, u32::MAX, 16),
    ] {
        assert_eq!(
            unsafe { provider(version, kind, query, out.as_mut_ptr(), capacity) },
            0
        );
    }
}

#[cfg(feature = "reader")]
#[test]
fn reader_retries_invalid_replies_caches_only_motion_facts_and_refreshes_reach() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static LOADS: AtomicUsize = AtomicUsize::new(0);
    static READS: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "C" fn fake(
        version: u32,
        kind: i32,
        query: u32,
        output: *mut u8,
        capacity: usize,
    ) -> usize {
        if version != VERSION || kind != 6 {
            return 0;
        }
        let out = unsafe { std::slice::from_raw_parts_mut(output, capacity) };
        match query {
            MOTIONS => {
                if LOADS.fetch_add(1, Ordering::Relaxed) == 0 {
                    return capacity + 1;
                }
                let mut facts: Motions = [const { None }; 16];
                let mut active = [None; 16];
                active[0] = Some(Span { first: 4, last: 7 });
                facts[0] = Some(Motion {
                    hash: 99,
                    total: Some(19),
                    damaging: true,
                    active,
                });
                bridge::encode(&facts, out)
            }
            GRAB => bridge::encode(
                &GrabReference {
                    first: 3,
                    last: 5,
                    reach: None,
                },
                out,
            ),
            REACH => bridge::encode(
                &(
                    None::<f32>,
                    Some(10. + READS.fetch_add(1, Ordering::Relaxed) as f32),
                ),
                out,
            ),
            _ => None,
        }
        .unwrap_or(0)
    }
    assert!(catalog::fighter(6).is_none());
    assert!(catalog::install_provider(fake));
    assert!(catalog::fighter(6).is_none());
    let row = catalog::fighter(6).unwrap();
    let data = row.move_for_motion(99).unwrap();
    assert_eq!(data.last_active(), Some(7));
    assert_eq!(data.total, Some(19));
    assert!(data.has_damage_data());
    assert!(catalog::fighter(6).unwrap().move_for_motion(100).is_none());
    assert_eq!(LOADS.load(Ordering::Relaxed), 2);
    assert_eq!(catalog::ordinary_grab(6, GRAB_STATUSES[0]).unwrap().last, 5);
    assert_eq!(catalog::incoming_grab_reach(6, None), Some(10.));
    assert_eq!(catalog::incoming_grab_reach(6, None), Some(11.));
}
