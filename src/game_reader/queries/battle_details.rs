//! Supplemental native observations for every live roster member on each
//! accepted capture. Traversal uses verified selectors; storage remains bounded.
//! Recorded group-zero hurtboxes and grab slots are bounded native capsules.
//! Active grab geometry is separate from allocated/inactive slot metadata.
//! Named defensive parts, guard joint transforms and ground shapes are
//! sampled separately from direct attack, grab and hurtbox volumes.
use super::{
    admitted_object, attack_contact_mask, attack_infliction_now, attack_status_contact_mask, cancel_enabled,
    cancel_frame, capture_admitted, clatter_time, cliff_position, collecting_recording,
    copied_attack_geometry, effective_button_on, effective_command_flags,
    is_flag, joint_position, kinetic_type, motion_end_frame, native, normal_hit_frame,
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
    sample: &MatchSample,
    #[cfg(not(test))] items: Result<&[u32], crate::game_reader::items::ReadError>,
) {
    if !collecting_recording() {
        return;
    }
    if sample.roster(Instant::now()).is_none() || !battle_capture::current(sample) {
        unavailable_observation();
        return;
    }
    // The base capture already ran the object scan, even if no
    // tracked objects remained active. This describes scope, not completeness.
    OBSERVATIONS.with(|o| o.borrow_mut().coverage.scope |= 4);
    let checkpoint = DetailCheckpoint::begin();
    if !checkpoint.finish(capture_battle_context(sample, #[cfg(not(test))] items)) {
        return;
    }

    // Entry resources belong to the base observation. They also survive
    // simultaneous KOs, when there is no live fighter to anchor module reads.
    for fighter in sample.fighters.iter().flatten() {
        record_resources(fighter, sample.update);
    }
    if !super::recording_lease_matches(sample) {
        if sample.fighters.iter().flatten().any(FighterSample::has_recording_pose) {
            unavailable_observation();
        }
        return;
    }

    let live = sample.fighters.iter().flatten().filter(|fighter| fighter.has_recording_pose());

    for fighter in live {
        if !capture_admitted(sample, None, Some(fighter), None) {
            unavailable_observation();
            if !reader::complete() || !battle_capture::current(sample) { return; }
            continue;
        }
        let object = native::module_accessor(fighter.id);
        if admitted_object(object) != Some(fighter.id) || native::fighter_kind(fighter.id) != fighter.kind {
            unavailable_observation();
            if !reader::complete() || !battle_capture::current(sample) { return; }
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
        // Game-consumed controls, independent of local controller delivery.
        for button in 0..crate::game_reader::sampling::BUTTON_COUNT {
            effective_button_on(object, button);
        }
        // Categories 1–4 use zero-based selectors. The enclosing mapper or
        // command callback guard prevents nested recorder acquisition.
        for category in 0..4 {
            effective_command_flags(object, category);
        }
        let ready = fighter.additional.readiness;
        let record = |query, value| observe_query(Key { id: fighter.id, query, args: [0; 5] }, value, sample.update);
        if let Some(changing) = ready.status_changing {
            record(Query::StatusChanging, u64::from(changing));
            if changing {
                if let Some(next) = ready.next_status {
                    record(Query::NextStatusKind, next as u64);
                } else {
                    unavailable_observation();
                }
            }
        }
        if let Some(previous) = ready.previous_situation {
            record(Query::PreviousSituationKind, previous as u64);
        } else {
            unavailable_observation();
        }
        if let Some(ended) = ready.motion_ended {
            record(Query::MotionEnded, u64::from(ended));
        }
        super::attack_part_size(object);
        super::volumes::defense(object, fighter.id, sample.update);
        super::volumes::environment(object, fighter.id, sample.update);
        capture_movement_details(object, fighter);
        // Status-scoped work IDs can be reused immediately after a transition.
        if !capture_admitted(sample, None, Some(fighter), Some(object)) {
            checkpoint.finish(false);
            if !reader::complete() || !battle_capture::current(sample) { return; }
            continue;
        }
        capture_status_details(object, fighter, sample.update);
        super::hit_status(object, 0);
        // The portable harness has no live capsule readers. Live capture
        // emits indexed fields only from checked snapshots in collisions.rs.
        #[cfg(test)]
        super::record_unavailable_indexed_collision_details(fighter.id, sample.update);
        if fighter.additional.battle.is_some_and(|battle| battle.active_attacks != 0) {
            attack_modifiers(object, fighter.id, sample.update);
        }
        capture_attack_details(sample, object, fighter);

        let valid = capture_admitted(sample, None, Some(fighter), Some(object))
            && reader::timing_matches(fighter);
        if !checkpoint.finish(valid) && (!reader::complete() || !battle_capture::current(sample)) {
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
        for decision in crate::game_reader::controller_capture::take_decisions(sample.generation) {
            observe_query(Key { id: recording::NO_LOCAL_FIGHTER, query: Query::MapperDecision, args: decision.args },
                          decision.flags, sample.update);
        }
        if sample.update == 1 {
            if let Some((value, args)) = crate::game_reader::controller_capture::opening_facts() {
                observe_query(Key { id: recording::NO_LOCAL_FIGHTER, query: Query::OpeningMapperCounter, args },
                              value, sample.update);
            }
        }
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
        record(Query::TimeLimitEnabled, u64::from(native::time_limit_enabled()));
        record(Query::FlatStage, u64::from(native::flat_stage()));
        record(Query::StageCanDeadBack, u64::from(native::stage_can_dead_back()));
        record(Query::StageCanDeadFront, u64::from(native::stage_can_dead_front()));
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
        attack_infliction_now(object, native::COLLISION_KIND_MASK_HIT);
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

fn record_resources(fighter: &FighterSample, update: u64) {
    let id = fighter.id;
    let record = |query, value| observe_query(Key { id, query, args: [0; 5] }, value, update);
    let float = |query, value: f32| record(query, u64::from(value.to_bits()));
    if fighter.additional.battle.is_none() {
        if let Some(entry) = fighter.additional.entry_id {
            record(Query::FighterEntryId, entry as u64);
        } else {
            unavailable_observation();
        }
    }
    if !fighter.has_recording_pose() {
        if let Some(situation) = fighter.additional.native_situation {
            record(Query::SituationKind, situation as u64);
        }
    }
    if let Some((current, maximum)) = fighter.additional.hit_points {
        float(Query::FighterHitPoint, current);
        float(Query::FighterHitPointMax, maximum);
    }
    if let Some(cpu) = fighter.additional.is_cpu {
        record(Query::FighterIsCpu, u64::from(cpu));
    } else {
        unavailable_observation();
    }
    if let Some(info) = fighter.additional.info {
        record(Query::FighterColor, info.color);
        float(Query::FighterGravity, info.gravity);
        record(Query::LastDeathSuicide, info.last_death_suicide as u64);
        record(Query::OnRebirth, info.on_rebirth as u64);
        record(Query::EquippedReflector, info.reflector as u64);
        record(Query::EquippedBackshield, info.backshield as u64);
    }
}

/// Only the primary hand slot is established. A count of attached items
/// cannot be used to infer additional hand slots.
unsafe fn capture_held_item(object: *mut native::Object, id: u32, update: u64) {
    let record = |query, value| observe_query(Key { id, query, args: [0; 5] }, value, update);
    let held = native::holding_item(object, 0);
    record(Query::HoldingItem, u64::from(held));
    if !held { return; }
    let item = native::held_item_id(object, 0);
    if item >> 28 != 4 || !native::is_active(item as u32) {
        unavailable_observation();
        return;
    }
    let kind = native::held_item_kind(object, 0);
    let traits = native::held_item_trait(object, 0);
    let size = native::held_item_size(object, 0);
    let hold = native::held_item_hold_kind(object, 0);
    if kind < 0 || !native::is_active(item as u32) || native::fighter_kind(item as u32) != kind
        || !native::holding_item(object, 0) || native::held_item_id(object, 0) != item {
        unavailable_observation();
        return;
    }
    record(Query::HeldItemId, item);
    record(Query::HeldItemKind, kind as u64);
    record(Query::HeldItemTrait, traits);
    record(Query::HeldItemSize, size);
    record(Query::HeldItemHoldKind, hold);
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
        float(Query::EffectiveStickX, input.stick[0]);
        float(Query::EffectiveStickY, input.stick[1]);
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
    record(Query::HitStopActive, native::hit_stop_active(object) as u64);
    record(Query::SpecialStop, native::special_stop(object) as u64);
    record(Query::ItemStop, native::item_stop(object) as u64);
    record(Query::OtherStop, native::other_stop(object) as u64);
    record(Query::FighterSlow, native::fighter_slow(object) as u64);
    float(Query::FighterSlowRate, native::fighter_slow_rate(object));
    record(Query::FighterSlowSkip, native::fighter_slow_skip(object) as u64);
    record(Query::FighterPreviousSlowSkip, native::fighter_previous_slow_skip(object) as u64);
    record(Query::SituationChanged, native::situation_changed(object) as u64);
    record(Query::MotionChanging, native::motion_changing(object) as u64);
    record(Query::MotionBlend, native::motion_blend(object) as u64);
    record(Query::MotionLoopFlag, native::motion_loop_flag(object) as u64);
    record(Query::MotionFlip, native::motion_flip(object) as u64);
    record(Query::ComboCount, native::combo_count(object));
    record(Query::ComboInputEnabled, native::combo_input_enabled(object) as u64);
    record(Query::CatchActive, native::catch_active(object) as u64);
    record(Query::AbsoluteHit, native::absolute_hit(object) as u64);
    float(Query::StatusPowerMultiplier, native::status_power_multiplier(object));
    float(Query::StatusPowerAddition, native::status_power_addition(object));
    float(Query::DamageReactionMultiplier, native::damage_reaction_multiplier(object));
    float(Query::AttackScaleMultiplier, native::attack_scale_multiplier(object));
    record(Query::TouchFlags, native::touch_flags(object));
    record(Query::GroundCorrection, native::ground_correction(object) as u64);
    record(Query::PassableCheck, native::passable_check(object) as u64);
    record(Query::GroundAttached, native::ground_attached(object) as u64);
    record(Query::CliffAttached, native::cliff_attached(object) as u64);
    float(Query::UnclampedStickX, native::unclamped_stick_x(object));
    float(Query::UnclampedStickY, native::unclamped_stick_y(object));
    float(Query::AerialStickX, native::aerial_stick_x(object));
    float(Query::AerialStickY, native::aerial_stick_y(object));
    record(Query::FlickDirectionX, native::flick_direction_x(object) as u64);
    record(Query::FlickDirectionY, native::flick_direction_y(object) as u64);
    record(Query::SubFlickX, native::sub_flick_x(object) as u64);
    record(Query::SubFlickY, native::sub_flick_y(object) as u64);
    record(Query::MiniJumpButton, native::mini_jump_button(object) as u64);
    record(Query::ClatterInput, native::clatter_input(object) as u64);
    record(Query::ClatterStop, native::clatter_stop(object) as u64);
    float(Query::DamageReaction, native::damage_reaction(object, 0));
    let previous = native::previous_position(object);
    float(Query::PreviousPositionX, previous.x);
    float(Query::PreviousPositionY, previous.y);
    capture_held_item(object, id, update);
    let stamina = native::stamina_mode(object);
    record(Query::StaminaMode, u64::from(stamina));
    if stamina && fighter.additional.hit_points.is_none() {
        unavailable_observation();
    }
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
    if (status::DAMAGE..=status::DAMAGE_FALL).contains(&fighter.status) {
        work_float(object, w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X);
        work_float(object, w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y);
    }
    // Status work storage is reused. Never interpret the previous layout
    // after a change, including while the next status is being installed.
    let readiness = fighter.additional.readiness;
    let changing = native::status_changing(object);
    if readiness.status_changing != Some(changing) || native::status_kind(object) != fighter.status {
        unavailable_observation();
        return;
    }
    if changing {
        // StatusChanging + NextStatusKind describe this callback. There is no
        // stable status bank yet. A missing target was counted by the caller,
        // and timing_matches rechecks the target before committing the details.
        return;
    }
    let work = |keys: &[(Query, i32)]| capture_work(object, fighter.id, update, keys);
    work(fields::RESERVE);
    match fighter.status {
        status::ATTACK => work(fields::ATTACK),
        status::ATTACK_AIR => work(fields::ATTACK_AIR),
        status::ATTACK_S4_HOLD | status::ATTACK_HI4_HOLD | status::ATTACK_LW4_HOLD => work(fields::SMASH_HOLD),
        status::ESCAPE | status::ESCAPE_F | status::ESCAPE_B => work(fields::ESCAPE),
        status::ESCAPE_AIR => work(fields::ESCAPE_AIR),
        status::ESCAPE_AIR_SLIDE => work(fields::ESCAPE_AIR_SLIDE),
        status::DAMAGE_FLY => {
            work(fields::DAMAGE_FLY);
            is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_FLY_DISABLE_PASSIVE);
            is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_END_REACTION);
            is_flag(object, w::FIGHTER_STATUS_DAMAGE_FLAG_REACTION_CANCEL);
        }
        status::GUARD_DAMAGE => work(fields::GUARD_DAMAGE),
        status::GUARD_ON => work(fields::GUARD_ON),
        status::GUARD_OFF => work(fields::GUARD_OFF),
        status::DOWN_DAMAGE => {
            work_int(object, w::FIGHTER_INSTANCE_WORK_ID_INT_DOWN_DAMAGE_COUNT);
        }
        status::CAPTURE_PULLED..=status::CAPTURE_DAMAGE => {
            clatter_time(object, 0);
        }
        status::CLIFF_WAIT => {
            work(fields::CLIFF_WAIT);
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

unsafe fn attack_modifiers(object: *mut native::Object, id: u32, update: u64) {
    let record = |query, value| observe_query(Key { id, query, args: [0; 5] }, value, update);
    for (query, value) in [
        (Query::AttackShieldStiffMultiplier, native::attack_shield_stiff_mul(object)),
        (Query::AttackPowerMultiplierSecond, native::attack_power_mul_2nd(object)),
        (Query::AttackPowerMultiplierThird, native::attack_power_mul_3rd(object)),
        (Query::AttackPowerMultiplierFourth, native::attack_power_mul_4th(object)),
        (Query::AttackPowerMultiplierFifth, native::attack_power_mul_5th(object)),
        (Query::AttackReactionMultiplierSecond, native::attack_reaction_mul_2nd(object)),
        (Query::AttackReactionMultiplierThird, native::attack_reaction_mul_3rd(object)),
        (Query::AttackReactionMultiplierFourth, native::attack_reaction_mul_4th(object)),
        (Query::AttackPowerUp, native::attack_get_power_up(object)),
        (Query::AttackPowerUpAttribute, native::attack_get_power_up_attr(object)),
        (Query::AttackPowerMultiplierPattern, native::attack_get_attack_power_mul_pattern(object)),
    ] {
        record(query, u64::from(value.to_bits()));
    }
    record(Query::AttackPowerUpReaction, u64::from(native::attack_is_power_up_reaction(object)));
    record(Query::AttackConstraintPosition, u64::from(native::attack_is_constraint_pos(object)));
    record(Query::AttackIndirectTeam, native::attack_indirect_team_no(object));
}

// The owner can change on reflection. Keep current team, reflection history,
// original founder and link owner distinct, including between active hitboxes.
unsafe fn projectile_state(object: *mut native::Object, id: u32, update: u64) {
    let record = |query, value| observe_query(Key { id, query, args: [0; 5] }, value, update);
    let float = |query, value: f32| record(query, u64::from(value.to_bits()));
    record(Query::Team, native::team(object));
    record(Query::HitTeam, native::hit_team(object));
    record(Query::SecondaryTeam, native::secondary_team(object));
    record(Query::SecondaryHitTeam, native::secondary_hit_team(object));
    let reflected = native::reflected(object);
    let count = native::reflection_count(object);
    record(Query::Reflected, u64::from(reflected));
    record(Query::ReflectionCount, count);
    record(Query::ReflectionMax, u64::from(native::reflection_max(object)));
    if reflected || (count != 0 && count != u64::MAX) {
        record(Query::ReflectionObjectId, native::reflection_object_id(object));
        record(Query::ReflectionTeam, native::reflection_team(object));
    }
    record(Query::IndirectObjectId, native::indirect_object_id(object));
    record(Query::SituationKind, native::situation_kind(object) as u64);
    record(Query::KineticType, native::kinetic_type(object) as u64);
    record(Query::MotionKind, native::motion_kind(object));
    float(Query::MotionFrame, native::motion_frame(object));
    float(Query::MotionRate, native::motion_rate(object));
    float(Query::Scale, native::scale(object));
    float(Query::Facing, native::facing(object));
    let previous = native::previous_position(object);
    float(Query::PreviousPositionX, previous.x);
    float(Query::PreviousPositionY, previous.y);
    record(Query::IsStop, u64::from(native::is_stop(object)));
    record(Query::HitStopActive, u64::from(native::hit_stop_active(object)));
    record(Query::TouchFlags, native::touch_flags(object));
    record(Query::TouchMomentFlags, native::touch_moment_flags(object));
    record(Query::GroundCorrection, native::ground_correction(object) as u64);
    record(Query::AttackOccurred, u64::from(native::attack_occurred(object)));
    float(Query::AttackPowerMultiplier, native::attack_power_multiplier(object));
    float(Query::AttackReactionMultiplier, native::attack_reaction_multiplier(object));
    float(Query::AttackScaleMultiplier, native::attack_scale_multiplier(object));
    float(Query::StatusPowerMultiplier, native::status_power_multiplier(object));
    float(Query::StatusPowerAddition, native::status_power_addition(object));
    super::volumes::environment(object, id, update);
}

unsafe fn weapon_state(object: *mut native::Object, id: u32, kind: i32, status: i32, update: u64) {
    capture_work(object, id, update, fields::WEAPON);
    let legacy = match kind {
        0x1ec => fields::ARSENE,
        0x1ca => fields::TRAINER,
        _ => &[][..],
    };
    use kirby_assist_core::recording_schema::weapon_work_ids;
    for &key in weapon_work_ids(kind, None) {
        let bits = reader::work_bits(object, key);
        let (query, value) = match key >> 28 {
            0 => (Query::WeaponInstanceFloat, u64::from(bits)),
            1 => (Query::WeaponInstanceInt, bits as i32 as u64),
            2 => (Query::WeaponInstanceFlag, u64::from(bits)),
            _ => unreachable!(),
        };
        let args = [key as u64, kind as u64, 0, 0, 0];
        observe_query(Key { id, query, args }, value, update);
        if let Some(&(name, _)) = legacy.iter().find(|(_, work_id)| *work_id == key) {
            record_work(id, update, name, key, bits);
        }
    }
    let scoped = weapon_work_ids(kind, Some(status));
    if scoped.is_empty() { return; }
    if admitted_object(object) != Some(id) || native::status_kind(object) != status
        || native::fighter_kind(id) != kind || native::status_changing(object) {
        unavailable_observation();
        return;
    }
    let checkpoint = DetailCheckpoint::begin();
    for &key in scoped {
        let bits = reader::work_bits(object, key);
        let (query, value) = match key >> 28 {
            0 => (Query::WeaponStatusFloat, u64::from(bits)),
            1 => (Query::WeaponStatusInt, bits as i32 as u64),
            2 => (Query::WeaponStatusFlag, u64::from(bits)),
            _ => unreachable!(),
        };
        let args = [key as u64, kind as u64, status as u64, 0, 0];
        observe_query(Key { id, query, args }, value, update);
    }
    checkpoint.finish(admitted_object(object) == Some(id) && native::status_kind(object) == status
        && !native::status_changing(object));
}

/// Use the same verified attack prefix and transform as the fighter sweep.
/// A changed owner or status invalidates only this object's detail batch.
pub(crate) unsafe fn capture_object_attacks(
    sample: &MatchSample,
    objects: &[crate::game_reader::sampling::ObjectSample],
) {
    if !collecting_recording() { return; }
    for source in objects {
        if !super::recording_lease_matches(sample) || !battle_capture::current(sample) {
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
        projectile_state(object, id, sample.update);
        if !matches_source() {
            checkpoint.finish(false);
            continue;
        }
        if source.active_attacks != 0 {
            attack_modifiers(object, id, sample.update);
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
        if valid && matches_source() {
            if id >> 28 == 1 {
                weapon_state(object, id, source.kind, source.status, sample.update);
            } else {
                capture_work(object, id, sample.update, fields::ITEM);
            }
        } else {
            valid = false;
        }
        // A projectile can advance or lose its last hitbox without changing status.
        let consistent = valid && battle_capture::current(sample) && matches_source()
            && [native::pos_x(object), native::pos_y(object), native::pos_z(object)] == source.position
            && [native::speed_x(object, native::ALL_KINETIC_ENERGY_RESERVES),
                native::speed_y(object, native::ALL_KINETIC_ENERGY_RESERVES)] == source.velocity
            && (0..ATTACK_CAPACITY).all(|slot| {
                native::attack_active(object, slot, false) == (source.active_attacks & (1 << slot) != 0)
            });
        checkpoint.finish(consistent && matches_source());
    }
}

unsafe fn capture_shape(object: *mut native::Object, id: u32, slot: i32, update: u64) {
    let args = [slot as u64, 0, 0, 0, 0];
    let Some(data) = copied_attack_geometry(object, slot, false) else {
        return;
    };
    for (query, value) in [
        (Query::AttackSlotSize, u64::from(native::attack_slot_size(object, slot).to_bits())),
        (Query::AttackSlotGroup, native::attack_slot_group(object, slot)),
        (Query::AttackReactionEffect, native::attack_reaction_effect(object, slot, false) as u64),
        (Query::AttackReactionFix, native::attack_reaction_fix(object, slot, false) as u64),
        (Query::AttackReactionAdd, native::attack_reaction_add(object, slot, false) as u64),
        (Query::AttackInvalidXlu, native::attack_invalid_xlu(object, slot, false) as u64),
        (Query::AttackInvalidInvincible, native::attack_invalid_invincible(object, slot, false) as u64),
        // Legacy query 51 stored the category bytes under a misleading name.
        // New captures separate the category mask from AttackShape at 0x73.
        (Query::AttackTargetCategory, u64::from(data.target_category)),
        (Query::AttackSituation, u64::from(data.situation)),
        (Query::AttackTargetPart, u64::from(data.target_part)),
        (Query::AttackAttribute, data.attribute),
        (Query::AttackSoundLevel, u64::from(data.sound_level)),
        (Query::AttackSoundAttribute, u64::from(data.sound_attribute)),
    ] {
        observe_query(Key { id, query, args }, value, update);
    }
    if data.target_lr <= 1 {
        observe_query(Key { id, query: Query::AttackTargetLr, args }, u64::from(data.target_lr), update);
    } else {
        unavailable_observation();
    }
    if data.node == 0 || data.node >> 40 != 0 || !data.size.is_finite() || data.size <= 0. {
        unavailable_observation();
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
    // A capsule can end at the bone origin. Shape, not a zero vector,
    // determines whether the second transform participates in the collision.
    joint_position(object, data.node, &end, &mut world, true);
}

