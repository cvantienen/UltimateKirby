//! Supplemental native observations for every live roster member on each
//! accepted capture. Traversal uses verified selectors; storage remains bounded.
//! Recorded group-zero hurtboxes and grab slots are bounded native capsules.
//! Active grab geometry is separate from allocated/inactive slot metadata.
//! Shield/reflector/absorber group metadata and search counts are raw scalars;
//! they neither enumerate active volumes nor establish valid indexed selectors.
use super::{
    admitted_object, attack_contact_mask, attack_infliction_now, attack_status_contact_mask, cancel_enabled,
    cancel_frame, capture_admitted, clatter_time, cliff_position, collecting_recording,
    copied_attack_geometry, effective_button_on, effective_command_flags, effective_stick_x,
    effective_stick_y, is_flag, joint_position, kinetic_type, motion_end_frame, native, normal_hit_frame,
    observe_query, param_float, passable_ground, pos_z, ray_check, reader, scale,
    unavailable_observation, work_float, work_int, DetailCheckpoint, Key, Query, OBSERVATIONS,
};
use crate::{
    game_reader::{
        battle_capture, recording,
        sampling::{fields, FighterSample, MatchSample, ATTACK_CAPACITY, FIRST_TERM, TERM_COUNT},
    },
    live::observations,
};
use std::time::Instant;

/// Enriches a recorder-owned observation with checked native reads.
pub(crate) unsafe fn capture_recording_details(
    battle_sample: &MatchSample,
    #[cfg(not(test))] items: Result<&[u32], crate::game_reader::items::ReadError>,
) {
    if !collecting_recording() {
        return;
    }
    if battle_sample.roster(Instant::now()).is_none() || !battle_capture::current(battle_sample) {
        unavailable_observation();
        return;
    }
    // The base capture already ran the object scan, even if no
    // tracked objects remained active. This describes scope, not completeness.
    OBSERVATIONS.with(|o| o.borrow_mut().coverage.scope |= 4);
    let checkpoint = DetailCheckpoint::begin();
    if !checkpoint.finish(capture_battle_context(battle_sample, #[cfg(not(test))] items)) {
        return;
    }

    let Some(sample) = reader::current().filter(|_| reader::complete()) else {
        // The scene can be valid during a transition where every roster
        // member only has identity data.
        return;
    };
    if !capture_admitted(&sample, None, None, None) {
        unavailable_observation();
        return;
    }

    let live = sample.fighters.iter().flatten().filter(|fighter| fighter.has_combat_state());

    for fighter in live {
        if !capture_admitted(&sample, None, Some(fighter), None) {
            unavailable_observation();
            if !reader::complete() || !battle_capture::current(battle_sample) { return; }
            continue;
        }
        let object = native::module_accessor(fighter.id);
        if admitted_object(object) != Some(fighter.id) || native::fighter_kind(fighter.id) != fighter.kind {
            unavailable_observation();
            if !reader::complete() || !battle_capture::current(battle_sample) { return; }
            continue;
        }
        let checkpoint = DetailCheckpoint::begin();
        if let Some(words) = fighter.additional.transition_words {
            for (i, value) in words.into_iter().enumerate() {
                let first = i * 64;
                let args = [FIRST_TERM as u64 + first as u64, (TERM_COUNT - first).min(64) as u64, 0, 0, 0];
                observe_query(Key { id: fighter.id, query: Query::TransitionMask, args }, value, sample.update);
            }
        }
        if let Some(values) = fighter.additional.character {
            for (&(query, key), bits) in fields::character(fighter.kind).iter().zip(values) {
                record_work(fighter.id, sample.update, query, key, bits);
            }
        }
        capture_extended(object, fighter, sample.update);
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
        super::attack_part_size(object);
        capture_defense(object, fighter, sample.update);
        super::search_active_part_count(object);
        if let Some((current, maximum)) = fighter.additional.hit_points {
            for (query, value) in [(Query::FighterHitPoint, current), (Query::FighterHitPointMax, maximum)] {
                observe_query(
                    Key { id: fighter.id, query, args: [0; 5] },
                    u64::from(value.to_bits()),
                    sample.update,
                );
            }
        } else {
            unavailable_observation();
        }
        if let Some(is_cpu) = fighter.additional.is_cpu {
            let key = Key { id: fighter.id, query: Query::FighterIsCpu, args: [0; 5] };
            observe_query(key, u64::from(is_cpu), sample.update);
        } else {
            unavailable_observation();
        }
        capture_movement_details(object, fighter);
        // Status-scoped work IDs can be reused immediately after a transition.
        if !capture_admitted(&sample, None, Some(fighter), Some(object)) {
            checkpoint.finish(false);
            if !reader::complete() || !battle_capture::current(battle_sample) { return; }
            continue;
        }
        capture_status_details(object, fighter, sample.update);
        super::hit_status(object, 0);
        super::record_unavailable_indexed_collision_details(fighter.id, sample.update);
        capture_attack_details(&sample, object, fighter);

        let valid = capture_admitted(&sample, None, Some(fighter), Some(object))
            && reader::timing_matches(fighter);
        if !checkpoint.finish(valid) && (!reader::complete() || !battle_capture::current(battle_sample)) {
            return;
        }
    }
}

/// Battle-wide reads use scene admission even when there is no fighter cache anchor.
unsafe fn capture_battle_context(
    sample: &MatchSample,
    #[cfg(not(test))] items: Result<&[u32], crate::game_reader::items::ReadError>,
) -> bool {
    let record = |query, value| {
        let key = Key { id: recording::NO_LOCAL_FIGHTER, query, args: [0; 5] };
        observe_query(key, value, sample.update);
    };
    // Training's display speed and this raw scalar differ in Smash 13.0.5.
    // Keep the native value without treating it as a simulation frame clock.
    let context = sample.context;
    // One exposed seed, not the complete RNG state or its call progression.
    let world_move_seed = native::world_move_seed();
    let entry_count = observations::recording_entry_count();
    let total_fighter_count = observations::recording_total_fighter_count();
    #[cfg(not(test))]
    {
        if !battle_capture::current(sample) {
            return false;
        }
        for (query, value) in [
            (Query::NativeFrameDelta, context.frame_delta),
            (Query::StageScrollX, context.stage_scroll_x),
        ] {
            if value.is_finite() {
                record(query, u64::from(value.to_bits()));
            } else {
                unavailable_observation();
            }
        }
        record(Query::RemainingMatchFrames, u64::from(context.remaining_frames));
        if let Some((active, actor, enabled)) = observations::final_state() {
            record(Query::FinalActive, u64::from(active));
            record(Query::DiscretionFinalEnabled, u64::from(enabled));
            if let Some(entry) = actor { record(Query::FinalActorEntry, entry); }
        } else {
            unavailable_observation();
        }
        match items {
            Ok(ids) => {
                record(Query::ActiveItemCount, ids.len() as u64);
                for (index, id) in ids.iter().copied().enumerate() {
                    observe_query(
                        Key { id, query: Query::ActiveItemIdentity, args: [index as u64, 0, 0, 0, 0] },
                        u64::from(id),
                        sample.update,
                    );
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
                record(Query::ActiveItemReadError, code);
                unavailable_observation();
            }
        }
        record(Query::StageGimmick, u64::from(context.stage_gimmick));
        if !battle_capture::current(sample) {
            return false;
        }
    }
    #[cfg(not(test))]
    if let Some(entries) = observations::roster_diagnostics() {
        for (ordinal, (entry, body, reason)) in entries.into_iter().enumerate().filter(|(_, row)| row.2 != 0)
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
        return false;
    }

    #[cfg(not(test))]
    if let Some(mode) = crate::game_reader::scene::current() {
        for (query, value) in [
            (Query::NativeModeInitialized, u64::from(mode.initialized)),
            (Query::NativeMeleeFlag, u64::from(mode.melee)),
            (Query::NativeModeWord, u64::from(mode.mode)),
        ] {
            record(query, value);
        }
    } else {
        unavailable_observation();
    }
    for (query, value) in [
        (Query::SlowRate, u64::from(context.slow_rate.to_bits())),
        (Query::TrainingMode, u64::from(context.training)),
        (Query::WorldMoveSeed, world_move_seed),
    ] {
        record(query, value);
    }
    for (query, count) in
        [(Query::ManagerEntryCount, entry_count), (Query::ManagerTotalFighterCount, total_fighter_count)]
    {
        if let Some(count) = count {
            record(query, count as u64);
        } else {
            unavailable_observation();
        }
    }
    battle_capture::current(sample)
}

unsafe fn capture_movement_details(object: *mut native::Object, fighter: &FighterSample) {
    use crate::live::native_params::{PARAM_AIR_ACCEL_Y, PARAM_AIR_SPEED_Y_STABLE, PARAM_GROUND_BRAKE};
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
                let origin = native::Vector2 { x: x + dx, y: y + 2. };
                ray_check(object, &origin, &dy, passable);
            }
        }
    }
}

/// Only named zero/zero pairs in lua_const: normal guard, common just-shield
/// reflector and the four fighters with group-zero absorbers. Counts do not establish
/// valid selectors for other groups or give the world-space collision shape.
unsafe fn capture_defense(object: *mut native::Object, fighter: &FighterSample, update: u64) {
    use kirby_assist_core::fighters::fighter_kinds::{LUCAS, MII_GUNNER, MR_GAME_AND_WATCH, NESS};
    let id = fighter.id;
    let record = |query, value| observe_query(Key { id, query, args: [0; 5] }, value, update);
    let present = |n: u64| n != 0 && n != u64::MAX;
    if present(super::shield_group_count(object)) {
        let count = native::shield_parts(object, 0);
        record(Query::ShieldParts, count);
        if present(count) {
            record(Query::ShieldActive, native::shield_active(object, 0, 0) as u64);
        }
    }
    if present(super::reflector_group_count(object)) {
        let count = native::reflector_parts(object, 0);
        record(Query::ReflectorParts, count);
        if present(count) {
            record(Query::ReflectorActive, native::reflector_active(object, 0, 0) as u64);
        }
    }
    if present(super::absorber_group_count(object))
        && matches!(fighter.kind, MR_GAME_AND_WATCH | NESS | LUCAS | MII_GUNNER) {
        let count = native::absorber_parts(object, 0);
        record(Query::AbsorberParts, count);
        if present(count) {
            record(Query::AbsorberActive, native::absorber_active(object, 0, 0) as u64);
        }
    }
}

/// Called inside the same per-fighter checkpoint as the pose and controls.
/// The 11 energy IDs and five reserve masks are separate SDK namespaces.
unsafe fn capture_extended(object: *mut native::Object, fighter: &FighterSample, update: u64) {
    let id = fighter.id;
    let record = |query, value| observe_query(Key { id, query, args: [0; 5] }, value, update);
    let float = |query, value: f32| record(query, u64::from(value.to_bits()));
    if let Some(input) = fighter.additional.inputs {
        record(Query::InputButtons, input.buttons as u64);
        record(Query::InputPreviousButtons, input.previous_buttons as u64);
        record(Query::InputTriggers, input.triggers as u64);
        record(Query::InputReleases, input.releases as u64);
        record(Query::InputPadFlags, input.pad_flags as u64);
        float(Query::PreviousStickX, input.previous_stick[0]);
        float(Query::PreviousStickY, input.previous_stick[1]);
        float(Query::SubStickX, input.sub_stick[0]);
        float(Query::SubStickY, input.sub_stick[1]);
        float(Query::PreviousSubStickX, input.previous_sub_stick[0]);
        float(Query::PreviousSubStickY, input.previous_sub_stick[1]);
        record(Query::FlickX, input.flick[0] as u64);
        record(Query::FlickY, input.flick[1] as u64);
        record(Query::CommandLifeMax, input.command_life_max);
        record(Query::AerialAttackKind, input.aerial_attack_kind as u64);
        record(Query::FlickJumpEnabled, input.flick_jump_enabled as u64);
    }
    if let Some(info) = fighter.additional.info {
        record(Query::FighterColor, info.color);
        float(Query::FighterGravity, info.gravity);
        record(Query::LastDeathSuicide, info.last_death_suicide as u64);
        record(Query::OnRebirth, info.on_rebirth as u64);
        record(Query::EquippedReflector, info.reflector as u64);
        record(Query::EquippedBackshield, info.backshield as u64);
    }
    record(Query::StaminaMode, native::stamina_mode(object) as u64);
    record(Query::AttachedItemCount, native::attached_item_count(object));
    record(Query::PerfectNoReaction, native::perfect_no_reaction(object) as u64);
    record(Query::DamageLocked, native::damage_locked(object) as u64);
    record(Query::Paralyzed, native::paralyzed(object) as u64);
    record(Query::ReceivedCriticalHit, native::received_critical_hit(object) as u64);
    record(Query::CriticalAttack, native::critical_attack(object) as u64);
    record(Query::AttackOccurred, native::attack_occurred(object) as u64);
    record(Query::IndirectObjectId, native::indirect_object_id(object));
    record(Query::LoggedAttackKind, native::logged_attack_kind(id));
    float(Query::AttackPowerMultiplier, native::attack_power_multiplier(object));
    float(Query::AttackReactionMultiplier, native::attack_reaction_multiplier(object));
    float(Query::PreviousMotionFrame, native::previous_motion_frame(object));
    record(Query::MotionLooped, native::motion_looped(object) as u64);
    record(Query::TouchMomentFlags, native::touch_moment_flags(object));
    if fighter.situation == kirby_assist_core::fighters::native_states::situation::CLIFF {
        record(Query::CliffId, u64::from(native::cliff_id(object)));
    }
    if fighter.additional.ground_contact[0] {
        float(Query::FloorFriction, native::floor_friction(object));
        record(Query::FloorVanishing, native::floor_vanishing(object) as u64);
    }
    for energy in 0..11 {
        let args = [energy as u64, 0, 0, 0, 0];
        for (query, value) in [
            (Query::EnergyEnabled, native::energy_enabled(object, energy)),
            (Query::EnergySuspended, native::energy_suspended(object, energy)),
        ] {
            observe_query(Key { id, query, args }, u64::from(value), update);
        }
    }
    for mask in [1, 2, 4, 8, 16] {
        let args = [mask as u64, 0, 0, 0, 0];
        for (query, value) in [
            (Query::EnergySpeedX, native::speed_x(object, mask)),
            (Query::EnergySpeedY, native::speed_y(object, mask)),
        ] {
            observe_query(Key { id, query, args }, u64::from(value.to_bits()), update);
        }
    }
}

fn record_work(id: u32, update: u64, query: Query, key: i32, bits: u32) {
    let value = if query.value_type() == 2 { bits as i32 as u64 } else { u64::from(bits) };
    observe_query(Key { id, query, args: [key as u64, 0, 0, 0, 0] }, value, update);
}

unsafe fn capture_work(object: *mut native::Object, id: u32, update: u64, keys: &[(Query, i32)]) {
    for &(query, key) in keys {
        record_work(id, update, query, key, reader::work_bits(object, key));
    }
}

unsafe fn capture_status_details(object: *mut native::Object, fighter: &FighterSample, update: u64) {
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
    capture_work(object, fighter.id, update, fields::COMMON);
    // A valid last attacker entry is not proof of a hit on this frame.
    if let Some(entry) = fighter.additional.attacker_entry.filter(|entry| (0..8).contains(entry)) {
        let key = w::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID as u64;
        observe_query(Key { id: fighter.id, query: Query::AttackerEntry, args: [key, 0, 0, 0, 0] },
            entry as u64, update);
    }
    match fighter.status {
        status::DAMAGE..=status::DAMAGE_FALL => {
            work_float(object, w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X);
            work_float(object, w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y);
            if fighter.status == status::DAMAGE_FLY {
                is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_FLY_DISABLE_PASSIVE);
                is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_END_REACTION);
                is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_REACTION_CANCEL);
            }
        }
        status::GUARD_DAMAGE => capture_work(object, fighter.id, update, fields::GUARD_DAMAGE),
        status::GUARD_ON => capture_work(object, fighter.id, update, fields::GUARD_ON),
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
            if let Some(gauge) = fighter.additional.bucket_gauge {
                let key = w::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE as u64;
                observe_query(Key { id: fighter.id, query: Query::WorkFloat, args: [key, 0, 0, 0, 0] },
                    u64::from(gauge.to_bits()), update);
            }
        }
        kinds::ICE_CLIMBERS_POPO | kinds::ICE_CLIMBERS_NANA => {
            work_int(object, w::FIGHTER_POPO_INSTANCE_WORK_ID_INT_PARTNER_OBJECT_ID);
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
    let active = fighter.additional.battle.map(|battle| battle.active_attacks);
    let attacking = (status::ATTACK..=status::ATTACK_AIR).contains(&fighter.status);
    // Contact flags can remain latched after the last hitbox disappears.
    attack_contact_mask(object);
    attack_status_contact_mask(object);
    attack_infliction_now(object, 0x4); // COLLISION_KIND_MASK_SHIELD
    if fighter.motion != 0 && (attacking || active.is_some_and(|mask| mask != 0)) {
        cancel_frame(object, fighter.motion, false);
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
    let slot_active = native::attack_active(object, slot, false);
    let args = [slot as u64, 0, 0, 0, 0];
    if active.is_none() {
        observe_query(
            Key { id: fighter.id, query: Query::AttackActive, args },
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

    capture_shape(object, fighter.id, slot, sample.update);
}

/// Use the same verified attack prefix and transform as the fighter sweep.
/// A changed owner or status invalidates only this object's detail batch.
pub(crate) unsafe fn capture_object_attacks(
    sample: &MatchSample,
    objects: &[crate::game_reader::sampling::ObjectSample],
) {
    if !collecting_recording() { return; }
    for source in objects {
        if !reader::complete() || !battle_capture::current(sample) {
            unavailable_observation();
            return;
        }
        let id = source.id;
        if !matches!(id >> 28, 1 | 4) || !native::is_active(id) {
            unavailable_observation();
            continue;
        }
        let object = native::module_accessor(id);
        let matches_source = || {
            admitted_object(object) == Some(id)
                && native::fighter_kind(id) == source.kind
                && native::status_kind(object) == source.status
                && native::team_owner_id(object) == source.owner
        };
        if !matches_source() {
            unavailable_observation();
            continue;
        }
        let checkpoint = DetailCheckpoint::begin();
        attack_contact_mask(object);
        attack_status_contact_mask(object);
        if !matches_source() {
            checkpoint.finish(false);
            continue;
        }
        if id >> 28 == 1 {
            capture_work(object, id, sample.update, fields::WEAPON);
            match source.kind {
                0x1ec => capture_work(object, id, sample.update, fields::ARSENE),
                0x1ca => capture_work(object, id, sample.update, fields::TRAINER),
                _ => {}
            }
        }
        let mut valid = true;
        for slot in 0..ATTACK_CAPACITY {
            if source.active_attacks & (1 << slot) == 0 { continue; }
            if admitted_object(object) != Some(id) || !native::attack_active(object, slot, false) {
                valid = false;
                break;
            }
            capture_shape(object, id, slot, sample.update);
        }
        checkpoint.finish(valid && battle_capture::current(sample) && matches_source());
    }
}

unsafe fn capture_shape(object: *mut native::Object, id: u32, slot: i32, update: u64) {
    let args = [slot as u64, 0, 0, 0, 0];
    let Some(data) = copied_attack_geometry(object, slot, false) else {
        return;
    };
    for (query, value) in [
        (Query::AttackInvalidXlu, native::attack_invalid_xlu(object, slot, false) as u64),
        (Query::AttackInvalidInvincible, native::attack_invalid_invincible(object, slot, false) as u64),
        (Query::AttackCheckType, u64::from(data.check_type)),
        (Query::AttackSituation, u64::from(data.situation)),
        (Query::AttackTargetLr, u64::from(data.target_lr)),
        (Query::AttackTargetPart, u64::from(data.target_part)),
        (Query::AttackAttribute, data.attribute),
        (Query::AttackSoundLevel, u64::from(data.sound_level)),
        (Query::AttackSoundAttribute, u64::from(data.sound_attribute)),
    ] {
        observe_query(Key { id, query, args }, value, update);
    }
    if data.node == 0 || !data.size.is_finite() || data.size <= 0. {
        return;
    }
    for xyz in [[data.x, data.y, data.z], [data.x2, data.y2, data.z2]] {
        if !xyz.iter().all(|v| v.is_finite()) {
            return;
        }
    }
    let start = native::Vector3 { x: data.x, y: data.y, z: data.z };
    let end = native::Vector3 { x: data.x2, y: data.y2, z: data.z2 };
    let mut world = native::Vector3 { x: f32::NAN, y: f32::NAN, z: f32::NAN };
    joint_position(object, data.node, &start, &mut world, true);
    if data.x2 != 0. || data.y2 != 0. || data.z2 != 0. {
        joint_position(object, data.node, &end, &mut world, true);
    }
}

