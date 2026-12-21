//! Diagnostic collision capture, separate from scalar battle enrichment.
use super::{
    capture_admitted, collecting_recording, native, observe_query, reader, unavailable_observation,
    DetailCheckpoint, Key, Query,
};
use crate::game_reader::{battle_capture, recording, sampling::MatchSample};

fn error_code(error: crate::game_reader::memory::ReadError) -> u64 {
    use crate::game_reader::memory::ReadError::*;
    match error {
        UnsupportedLayout => 1,
        Unreadable => 2,
        InvalidLayout => 3,
        InvalidGeometry => 4,
        Changed => 5,
    }
}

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
    let record = |id, query, args, value| observe_query(Key { id, query, args }, value, sample.update);
    record(u32::MAX, Query::DiagnosticCollisionStride, [0; 5], crate::game_reader::collision_stride());
    for fighter in sample.fighters.iter().flatten().filter(|f| f.has_combat_state()) {
        let object = native::module_accessor(fighter.id);
        if !capture_admitted(&sample, None, Some(fighter), Some(object)) {
            return;
        }
        let checkpoint = DetailCheckpoint::begin();
        let record_fighter = |query, args, value| record(fighter.id, query, args, value);
        if recording::detail_due(sample.update, crate::game_reader::detail_stride()) {
            record_fighter(Query::CollisionSourceAccessor, [0; 5], object as usize as u64);
            for (module, address) in [
                (1, native::reflector_group_count as *const () as usize),
                (2, native::absorber_group_count as *const () as usize),
            ] {
                record_fighter(Query::CollisionGetterAddress, [module, 0, 0, 0, 0], address as u64);
            }
        }
        match crate::game_reader::hurtboxes::read(fighter.id) {
            Ok(snapshot) => {
                super::geometry::record_hurtboxes(&snapshot, sample.update);
                if let Some(battle) = fighter.additional.battle {
                    let body = super::geometry::transform_body(object, &snapshot, battle.scale);
                    if body == kirby_assist_core::shared::observations::projectile_geometry::Body::Unknown {
                        unavailable_observation();
                    }
                } else {
                    unavailable_observation();
                }
                if recording::detail_due(sample.update, crate::game_reader::detail_stride()) {
                    record(snapshot.object, Query::HurtboxSourceParts, [0; 5], snapshot.source_parts as u64);
                }
                record(snapshot.object, Query::HurtboxGroupZeroCount, [0; 5], snapshot.count as u64);
            }
            Err(error) => {
                record_fighter(Query::HurtboxReadError, [0; 5], error_code(error));
                record_fighter(Query::HurtboxGuardFailure, [0; 5], crate::game_reader::hurtboxes::guard_failure());
                unavailable_observation();
            }
        }
        match crate::game_reader::grabs::read(fighter.id) {
            Ok(snapshot) => {
                super::geometry::record_grabs(&snapshot, sample.update);
                for grab in snapshot.slots[..snapshot.count].iter().flatten() {
                    let slot = grab.slot as u64;
                    let args = [slot, u64::from(grab.target_status), u64::from(grab.situation_mask), grab.bone, 0];
                    let flags = u64::from(grab.active) | (u64::from(grab.suppressed) << 1);
                    record_fighter(Query::GrabSlotState, args, flags);
                    if grab.source_collision != 0 {
                        record_fighter(Query::GrabSourceCollision, [slot, 0, 0, 0, 0], grab.source_collision as u64);
                    }
                }
            }
            Err(error) => {
                record_fighter(Query::GrabReadError, [0; 5], error_code(error));
                unavailable_observation();
            }
        }
        let valid = capture_admitted(&sample, None, Some(fighter), Some(object))
            && reader::timing_matches(fighter);
        if !checkpoint.finish(valid) {
            return;
        }
    }
}
