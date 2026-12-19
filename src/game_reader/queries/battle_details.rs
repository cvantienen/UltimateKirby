//! Supplemental native observations for every live roster member on each
//! accepted capture. Traversal uses verified selectors; storage remains bounded.
//! Diagnostic group-zero hurtboxes and grab slots are bounded native capsules.
//! Active grab geometry is separate from allocated/inactive slot metadata.
//! Shield/reflector/absorber group metadata and search counts are raw scalars;
//! they neither enumerate active volumes nor establish valid indexed selectors.
use super::{
    admitted_object, attack_contact_mask, attack_infliction_now, attack_status_contact_mask,
    cancel_enabled, cancel_frame, capture_admitted, clatter_time, cliff_position,
    collecting_recording, copied_attack_geometry, effective_button_on, effective_command_flags,
    effective_stick_x, effective_stick_y, is_flag, joint_position, kinetic_type, motion_end_frame,
    native, normal_hit_frame, observe_query, param_float, passable_ground, pos_z, ray_check,
    reader, scale, transition_enabled, unavailable_observation, work_float, work_int, Key, Query,
    CACHE, OBSERVATIONS,
};
use crate::{
    game_reader::{
        battle_capture, recording,
        sampling::{FighterSample, MatchSample, ATTACK_CAPACITY},
    },
    live::observations,
};
use std::time::Instant;

/// Enriches a recorder-owned observation with checked native reads.
pub(crate) unsafe fn capture_recording_details(battle_sample: &MatchSample) {
    use kirby_assist_core::fighters::native_states::transition_terms as t;

    if !collecting_recording() {
        return;
    }
    if battle_sample.roster(Instant::now()).is_none() || !battle_capture::current(battle_sample) {
        unavailable_observation();
        return;
    }
    // The base capture already ran the bounded object scan, even if no
    // tracked objects remained active. This describes scope, not completeness.
    OBSERVATIONS.with(|o| o.borrow_mut().coverage.scope |= 4);
    capture_battle_context(battle_sample);

    let Some(sample) = reader::current().filter(|_| reader::complete()) else {
        // The scene can be valid during a transition where every roster
        // member only has identity data.
        return;
    };
    if !capture_admitted(&sample, None, None, None) {
        unavailable_observation();
        return;
    }

    let live = sample
        .fighters
        .iter()
        .flatten()
        .filter(|fighter| fighter.has_combat_state());
    let count = live.clone().count();
    if count == 0 {
        return;
    }

    let terms = [
        t::CONT_ATTACK,
        t::CONT_SPECIAL_N,
        t::CONT_SQUAT,
        t::CONT_ATTACK_LW4_START,
        t::CONT_CATCH_DASH,
        t::CONT_CATCH_TURN,
    ];

    for fighter in live {
        if !capture_admitted(&sample, None, Some(fighter), None) {
            unavailable_observation();
            return;
        }
        let object = native::module_accessor(fighter.id);
        if admitted_object(object) != Some(fighter.id)
            || native::fighter_kind(fighter.id) != fighter.kind
        {
            unavailable_observation();
            return;
        }
        let epoch = CACHE.with(|cache| cache.borrow().epoch);
        let (start, geometry_start, geometry_coverage) = OBSERVATIONS.with(|o| {
            let o = o.borrow();
            (o.len, o.geometry_len, o.geometry_coverage)
        });
        for term in terms {
            transition_enabled(object, term);
        }
        effective_stick_x(object);
        effective_stick_y(object);
        // Game-consumed controls, independent of local controller delivery.
        for button in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
            effective_button_on(object, button);
        }
        // Categories 1–4 use zero-based selectors. The enclosing mapper or
        // command callback guard prevents nested recorder acquisition.
        for category in 0..4 {
            effective_command_flags(object, category);
        }
        super::readiness(object);
        // Preserve aggregate native metadata without using it as an index
        // bound or claiming that individual collision volumes were observed.
        super::attack_part_size(object);
        super::shield_group_count(object);
        super::reflector_group_count(object);
        super::absorber_group_count(object);
        super::search_active_part_count(object);
        if let Some((current, maximum)) = observations::fighter_hit_points(fighter.id) {
            for (query, value) in [
                (Query::FighterHitPoint, current),
                (Query::FighterHitPointMax, maximum),
            ] {
                observe_query(
                    Key {
                        id: fighter.id,
                        query,
                        args: [0; 5],
                    },
                    u64::from(value.to_bits()),
                    sample.update,
                );
            }
        } else {
            unavailable_observation();
        }
        let key = Key {
            id: fighter.id,
            query: Query::FighterIsCpu,
            args: [0; 5],
        };
        if let Some(is_cpu) = observations::fighter_is_cpu(fighter.id) {
            observe_query(key, u64::from(is_cpu), sample.update);
        } else {
            unavailable_observation();
        }
        capture_movement_details(object, fighter);
        capture_status_details(object, fighter);
        super::hit_status(object, 0);
        super::record_unavailable_indexed_collision_details(fighter.id, sample.update);
        capture_attack_details(&sample, object, fighter);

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

/// Battle-wide reads use scene admission even when there is no fighter cache anchor.
unsafe fn capture_battle_context(sample: &MatchSample) {
    // Training's display speed and this raw scalar differ in Smash 13.0.5.
    // Keep the native value without treating it as a simulation frame clock.
    let slow_rate = native::slow_rate();
    let training_mode = native::is_training_mode();
    // One exposed seed, not the complete RNG state or its call progression.
    let world_move_seed = native::world_move_seed();
    let entry_count = observations::recording_entry_count();
    let total_fighter_count = observations::recording_total_fighter_count();
    #[cfg(all(not(test), feature = "diagnostic"))]
    {
        if !battle_capture::current(sample) {
            unavailable_observation();
            return;
        }
        let start = OBSERVATIONS.with(|o| o.borrow().len);
        for (query, value) in [
            (Query::NativeFrameDelta, native::frame_delta()),
            (Query::StageScrollX, native::stage_scroll_x()),
        ] {
            if value.is_finite() {
                observe_query(
                    Key {
                        id: u32::MAX,
                        query,
                        args: [0; 5],
                    },
                    u64::from(value.to_bits()),
                    sample.update,
                );
            } else {
                unavailable_observation();
            }
        }
        observe_query(
            Key {
                id: u32::MAX,
                query: Query::RemainingMatchFrames,
                args: [0; 5],
            },
            u64::from(native::remaining_match_frames()),
            sample.update,
        );
        match crate::game_reader::items::collect() {
            Ok(ids) => {
                observe_query(
                    Key {
                        id: u32::MAX,
                        query: Query::ActiveItemCount,
                        args: [0; 5],
                    },
                    ids.iter().flatten().count() as u64,
                    sample.update,
                );
                for (index, id) in ids
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, id)| id.map(|id| (i, id)))
                {
                    observe_query(
                        Key {
                            id,
                            query: Query::ActiveItemIdentity,
                            args: [index as u64, 0, 0, 0, 0],
                        },
                        u64::from(id),
                        sample.update,
                    );
                    crate::game_reader::remember_battle_object(native::module_accessor(id));
                }
            }
            Err(error) => {
                use crate::game_reader::items::ReadError;
                let code = match error {
                    ReadError::Unsupported => 1,
                    ReadError::Unreadable => 2,
                    ReadError::Capacity => 3,
                    ReadError::InvalidIdentity => 4,
                    ReadError::Changed => 5,
                };
                observe_query(
                    Key {
                        id: u32::MAX,
                        query: Query::ActiveItemReadError,
                        args: [0; 5],
                    },
                    code,
                    sample.update,
                );
                unavailable_observation();
            }
        }
        observe_query(
            Key {
                id: u32::MAX,
                query: Query::StageGimmick,
                args: [0; 5],
            },
            u64::from(native::stage_gimmick()),
            sample.update,
        );
        if !battle_capture::current(sample) {
            OBSERVATIONS.with(|o| o.borrow_mut().len = start);
            unavailable_observation();
            return;
        }
    }
    #[cfg(all(not(test), feature = "diagnostic"))]
    if let Some(entries) = observations::roster_diagnostics() {
        for (ordinal, (entry, body, reason)) in entries
            .into_iter()
            .enumerate()
            .filter(|(_, row)| row.2 != 0)
        {
            observe_query(
                Key {
                    id: u32::MAX,
                    query: Query::RosterEntryDiagnostic,
                    args: [ordinal as u64, entry as i64 as u64, body, 0, 0],
                },
                u64::from(reason),
                sample.update,
            );
        }
    }
    if !battle_capture::current(sample) {
        unavailable_observation();
        return;
    }

    let id = recording::NO_LOCAL_FIGHTER;
    #[cfg(not(test))]
    if let Some(mode) = crate::game_reader::scene::current() {
        for (query, value) in [
            (Query::NativeModeInitialized, u64::from(mode.initialized)),
            (Query::NativeMeleeFlag, u64::from(mode.melee)),
            (Query::NativeModeWord, u64::from(mode.mode)),
        ] {
            observe_query(
                Key {
                    id,
                    query,
                    args: [0; 5],
                },
                value,
                sample.update,
            );
        }
    } else {
        unavailable_observation();
    }
    for (query, value) in [
        (Query::SlowRate, u64::from(slow_rate.to_bits())),
        (Query::TrainingMode, u64::from(training_mode)),
        (Query::WorldMoveSeed, world_move_seed),
    ] {
        observe_query(
            Key {
                id,
                query,
                args: [0; 5],
            },
            value,
            sample.update,
        );
    }
    for (query, count) in [
        (Query::ManagerEntryCount, entry_count),
        (Query::ManagerTotalFighterCount, total_fighter_count),
    ] {
        if let Some(count) = count {
            observe_query(
                Key {
                    id,
                    query,
                    args: [0; 5],
                },
                count as u64,
                sample.update,
            );
        } else {
            unavailable_observation();
        }
    }
}

unsafe fn capture_movement_details(object: *mut native::Object, fighter: &FighterSample) {
    use crate::live::native_params::{
        PARAM_AIR_ACCEL_Y, PARAM_AIR_SPEED_Y_STABLE, PARAM_GROUND_BRAKE,
    };
    use kirby_assist_core::fighters::native_states::situation;

    kinetic_type(object);
    if fighter.additional.battle.is_none() {
        // Each getter remains useful if an unrelated field prevented the
        // baseline fighter packet from including its compact battle fields.
        pos_z(object);
        scale(object);
        motion_end_frame(object);
        cancel_enabled(object);
        passable_ground(object);
    }
    match fighter.situation {
        situation::GROUND => {
            param_float(object, PARAM_GROUND_BRAKE, 0);
        }
        situation::AIR => {
            param_float(object, PARAM_AIR_ACCEL_Y, 0);
            param_float(object, PARAM_AIR_SPEED_Y_STABLE, 0);
        }
        _ => {}
    }
    if matches!(fighter.situation, situation::GROUND | situation::AIR) {
        let [x, y] = fighter.position;
        let dy = native::Vector2 { x: 0., y: -6. };
        let distance = (fighter.velocity[0].abs() * 4. + 4.).clamp(4., 16.);
        for passable in [false, true] {
            for dx in [-distance, distance] {
                let origin = native::Vector2 {
                    x: x + dx,
                    y: y + 2.,
                };
                ray_check(object, &origin, &dy, passable);
            }
        }
    }
}

unsafe fn capture_status_details(object: *mut native::Object, fighter: &FighterSample) {
    use kirby_assist_core::fighters::{
        fighter_kinds as kinds,
        native_states::{status, work_ids as w},
    };
    // Common FIGHTER_INSTANCE_WORK_ID_INT fields from skyline-smash d2ca90d.
    // These are independent raw counters, including during stop and slow motion.
    const TIMERS: [i32; 6] = [
        0x10000051, // FRAME_IN_AIR
        0x10000004, // CLIFF_NO_CATCH_FRAME
        0x10000092, // DISABLE_GUARD_FRAME
        0x10000093, // DISABLE_ESCAPE_FRAME
        0x1000009A, // DISABLE_SHIELD_RECOVERY_FRAME
        0x10000079, // ESCAPE_PENALTY_FRAME
    ];
    for timer in TIMERS {
        work_int(object, timer);
    }
    match fighter.status {
        status::DAMAGE..=status::DAMAGE_FALL => {
            work_float(
                object,
                w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X,
            );
            work_float(
                object,
                w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y,
            );
            work_int(
                object,
                w::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID,
            );
            if fighter.status == status::DAMAGE_FLY {
                is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_FLY_DISABLE_PASSIVE);
                is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_END_REACTION);
                is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_REACTION_CANCEL);
            }
        }
        status::DOWN_DAMAGE => {
            work_int(object, w::FIGHTER_INSTANCE_WORK_ID_INT_DOWN_DAMAGE_COUNT);
        }
        status::CAPTURE_PULLED..=status::CAPTURE_DAMAGE => {
            clatter_time(object, 0);
        }
        status::CLIFF_WAIT => {
            cliff_position(object);
        }
        status::CLIFF_ATTACK..=status::CLIFF_ESCAPE => {
            work_float(object, w::FIGHTER_STATUS_CLIFF_WORK_FLOAT_HIT_NORMAL_FRAME);
        }
        _ => {}
    }

    let ledge_option = (status::CLIFF_ATTACK..=status::CLIFF_JUMP3).contains(&fighter.status);
    let special = (status::SPECIAL_N..=status::SPECIAL_LW).contains(&fighter.status);
    if fighter.motion != 0 && (ledge_option || special) {
        normal_hit_frame(object, fighter.motion, false);
        cancel_frame(object, fighter.motion, false);
    }
    match fighter.kind {
        kinds::MR_GAME_AND_WATCH => {
            work_float(
                object,
                w::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE,
            );
        }
        kinds::ICE_CLIMBERS_POPO | kinds::ICE_CLIMBERS_NANA => {
            work_int(
                object,
                w::FIGHTER_POPO_INSTANCE_WORK_ID_INT_PARTNER_OBJECT_ID,
            );
        }
        _ => {}
    }
}

unsafe fn capture_attack_details(
    sample: &MatchSample,
    object: *mut native::Object,
    fighter: &FighterSample,
) {
    use kirby_assist_core::fighters::native_states::status;
    let active = fighter
        .additional
        .battle
        .map(|battle| battle.active_attacks);
    let attacking = (status::ATTACK..=status::ATTACK_AIR).contains(&fighter.status);
    if active.is_some_and(|mask| mask == 0) && !attacking {
        return;
    }

    if attacking || active.is_some_and(|mask| mask != 0) {
        attack_contact_mask(object);
        attack_status_contact_mask(object);
        attack_infliction_now(object, 0x4); // COLLISION_KIND_MASK_SHIELD
        if fighter.motion != 0 {
            cancel_frame(object, fighter.motion, false);
        }
    }

    for slot in 0..ATTACK_CAPACITY {
        if active.is_some_and(|mask| mask & (1 << slot) == 0) {
            continue;
        }
        if !capture_admitted(sample, None, Some(fighter), Some(object)) {
            unavailable_observation();
            return;
        }
        capture_attack_slot(sample, object, fighter, slot, active);
    }
}

unsafe fn capture_attack_slot(
    sample: &MatchSample,
    object: *mut native::Object,
    fighter: &FighterSample,
    slot: i32,
    active: Option<u16>,
) {
    if !capture_admitted(sample, None, Some(fighter), Some(object)) {
        unavailable_observation();
        return;
    }
    let slot_active = native::attack_active(object, slot, false);
    let args = [slot as u64, 0, 0, 0, 0];
    if active.is_none() {
        observe_query(
            Key {
                id: fighter.id,
                query: Query::AttackActive,
                args,
            },
            u64::from(slot_active),
            sample.update,
        );
    }
    if !slot_active {
        if active.is_some() {
            unavailable_observation();
        }
        return;
    }

    let Some(data) = copied_attack_geometry(object, slot, false) else {
        return;
    };
    for (query, value) in [
        (Query::AttackCheckType, u64::from(data.check_type)),
        (Query::AttackSituation, u64::from(data.situation)),
    ] {
        observe_query(
            Key {
                id: fighter.id,
                query,
                args,
            },
            value,
            sample.update,
        );
    }
    if data.node == 0 || !data.size.is_finite() || data.size <= 0. {
        return;
    }
    for xyz in [[data.x, data.y, data.z], [data.x2, data.y2, data.z2]] {
        if !xyz.iter().all(|v| v.is_finite()) {
            return;
        }
    }
    let start = native::Vector3 {
        x: data.x,
        y: data.y,
        z: data.z,
    };
    let end = native::Vector3 {
        x: data.x2,
        y: data.y2,
        z: data.z2,
    };
    let mut world = native::Vector3 {
        x: f32::NAN,
        y: f32::NAN,
        z: f32::NAN,
    };
    joint_position(object, data.node, &start, &mut world, true);
    if data.x2 != 0. || data.y2 != 0. || data.z2 != 0. {
        joint_position(object, data.node, &end, &mut world, true);
    }
}

