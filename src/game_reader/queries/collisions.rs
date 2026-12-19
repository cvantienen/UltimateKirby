//! Diagnostic collision capture, separate from scalar battle enrichment.
use super::{
    capture_admitted, collecting_recording, native, observe_query, reader, unavailable_observation,
    Key, Query, CACHE, OBSERVATIONS,
};
use crate::game_reader::{battle_capture, recording, sampling::MatchSample};

/// Optional collision diagnostics run independently of the scalar sweep.
pub(crate) unsafe fn capture_collision_details(battle_sample: &MatchSample) {
    let Some(sample) = reader::current().filter(|_| reader::complete()) else {
        return;
    };
    if !collecting_recording()
        || !battle_capture::current(battle_sample)
        || !capture_admitted(&sample, None, None, None)
    {
        return;
    }
    observe_query(
        Key {
            id: u32::MAX,
            query: Query::DiagnosticCollisionStride,
            args: [0; 5],
        },
        crate::game_reader::collision_stride(),
        sample.update,
    );
    for fighter in sample
        .fighters
        .iter()
        .flatten()
        .filter(|f| f.has_combat_state())
    {
        let object = native::module_accessor(fighter.id);
        if !capture_admitted(&sample, None, Some(fighter), Some(object)) {
            return;
        }
        let epoch = CACHE.with(|cache| cache.borrow().epoch);
        let (start, geometry_start, geometry_coverage) = OBSERVATIONS.with(|o| {
            let o = o.borrow();
            (o.len, o.geometry_len, o.geometry_coverage)
        });
        if recording::detail_due(sample.update, crate::game_reader::detail_stride()) {
            observe_query(
                Key {
                    id: fighter.id,
                    query: Query::CollisionSourceAccessor,
                    args: [0; 5],
                },
                object as usize as u64,
                sample.update,
            );
            for (module, address) in [
                (1, native::reflector_group_count as *const () as usize),
                (2, native::absorber_group_count as *const () as usize),
            ] {
                observe_query(
                    Key {
                        id: fighter.id,
                        query: Query::CollisionGetterAddress,
                        args: [module, 0, 0, 0, 0],
                    },
                    address as u64,
                    sample.update,
                );
            }
        }
        match crate::game_reader::hurtboxes::read(fighter.id) {
            Ok(snapshot) => {
                super::geometry::record_hurtboxes(&snapshot, sample.update);
                if recording::detail_due(sample.update, crate::game_reader::detail_stride()) {
                    observe_query(
                        Key {
                            id: snapshot.object,
                            query: Query::HurtboxSourceParts,
                            args: [0; 5],
                        },
                        snapshot.source_parts as u64,
                        sample.update,
                    );
                }
                observe_query(
                    Key {
                        id: snapshot.object,
                        query: Query::HurtboxGroupZeroCount,
                        args: [0; 5],
                    },
                    snapshot.count as u64,
                    sample.update,
                );
            }
            Err(error) => {
                let code = match error {
                    crate::game_reader::hurtboxes::ReadError::UnsupportedLayout => 1,
                    crate::game_reader::hurtboxes::ReadError::Unreadable => 2,
                    crate::game_reader::hurtboxes::ReadError::InvalidLayout => 3,
                    crate::game_reader::hurtboxes::ReadError::InvalidGeometry => 4,
                    crate::game_reader::hurtboxes::ReadError::Changed => 5,
                };
                observe_query(
                    Key {
                        id: fighter.id,
                        query: Query::HurtboxReadError,
                        args: [0; 5],
                    },
                    code,
                    sample.update,
                );
                observe_query(
                    Key {
                        id: fighter.id,
                        query: Query::HurtboxGuardFailure,
                        args: [0; 5],
                    },
                    crate::game_reader::hurtboxes::guard_failure(),
                    sample.update,
                );
                unavailable_observation();
            }
        }
        match crate::game_reader::grabs::read(fighter.id) {
            Ok(snapshot) => {
                super::geometry::record_grabs(&snapshot, sample.update);
                for grab in snapshot.slots[..snapshot.count].iter().flatten() {
                    observe_query(
                        Key {
                            id: fighter.id,
                            query: Query::GrabSlotState,
                            args: [
                                grab.slot as u64,
                                u64::from(grab.target_status),
                                u64::from(grab.situation_mask),
                                grab.bone,
                                0,
                            ],
                        },
                        u64::from(grab.active) | (u64::from(grab.suppressed) << 1),
                        sample.update,
                    );
                    if grab.source_collision != 0 {
                        observe_query(
                            Key {
                                id: fighter.id,
                                query: Query::GrabSourceCollision,
                                args: [grab.slot as u64, 0, 0, 0, 0],
                            },
                            grab.source_collision as u64,
                            sample.update,
                        );
                    }
                }
            }
            Err(error) => {
                use crate::game_reader::grabs::ReadError;
                let code = match error {
                    ReadError::UnsupportedLayout => 1,
                    ReadError::Unreadable => 2,
                    ReadError::InvalidLayout => 3,
                    ReadError::InvalidGeometry => 4,
                    ReadError::Changed => 5,
                };
                observe_query(
                    Key {
                        id: fighter.id,
                        query: Query::GrabReadError,
                        args: [0; 5],
                    },
                    code,
                    sample.update,
                );
                unavailable_observation();
            }
        }
        if !capture_admitted(&sample, None, Some(fighter), Some(object))
            || !crate::game_reader::reader::timing_matches(fighter)
            || CACHE.with(|cache| cache.borrow().epoch) != epoch
        {
            if CACHE.with(|cache| cache.borrow().epoch) == epoch {
                OBSERVATIONS.with(|o| {
                    let mut o = o.borrow_mut();
                    o.len = start;
                    o.geometry_len = geometry_start;
                    o.geometry_coverage = geometry_coverage;
                });
                unavailable_observation();
            }
            return;
        }
    }
}
