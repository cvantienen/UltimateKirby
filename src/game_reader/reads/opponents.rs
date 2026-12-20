//! Opponent acquisition and interpreted timing.
use super::*;

unsafe fn observed_cliff_position(
    reads: &super::super::frame::FrameReads,
    object: *mut game::Object,
    status: i32,
) -> Option<[f32; 2]> {
    if status != kirby_assist_core::fighters::native_states::status::CLIFF_WAIT {
        return None;
    }
    let p = game::cliff_position(object);
    (p.x.is_finite()
        && p.y.is_finite()
        && (p.x - reads.pos_x(object)).abs() <= 12.0
        && (p.y - reads.pos_y(object)).abs() <= 64.0)
        .then_some([p.x, p.y])
}

/// Relative position of the nearest available fighter at controller delivery.
/// # Safety
/// Native manager and object state must remain valid during this synchronous query.
pub(in super::super) unsafe fn posture_opponent(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    input_delay: f32,
) -> Option<[f32; 2]> {
    let roster = reads.roster()?;
    let frames = input_delay.clamp(0., 4.);
    use kirby_assist_core::shared::observations::trajectory::Motion;
    let movement = |object| {
        let moving = frames > 0. && !reads.is_stop(object);
        Motion {
            position: if object == own { [reads.pos_x(own), reads.pos_y(own)] } else { reads.target_position(object) },
            velocity: if moving { [reads.projected_speed_x(object, frames), reads.speed_y(object)] } else { [0.; 2] },
            air: (moving && reads.situation_kind(object)
                == kirby_assist_core::fighters::native_states::situation::AIR)
                .then(|| reads.air_physics(object, false)).flatten(),
        }
    };
    let player = movement(own);
    let team = reads.team(own);
    let mut nearest: Option<(f32, u32, [f32; 2])> = None;
    for id in roster.into_iter().flatten() {
        let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
            continue;
        };
        let status = reads.status_kind(enemy);
        if !kirby_assist_core::policies::reaction_rules::automatic_target_available(status)
            || status >= kirby_assist_core::fighters::native_states::status::FINAL
                && kirby_assist_core::fighters::native_states::fighter_noncombat(reads.fighter_kind(enemy), status)
        {
            continue;
        }
        let Some(offset) = player.offset_to(movement(enemy), frames) else { continue; };
        let distance = offset[0] * offset[0] + offset[1] * offset[1];
        if distance.is_finite() && nearest.is_none_or(|(old_distance, old_id, _)| {
            (distance, id) < (old_distance, old_id)
        }) {
            nearest = Some((distance, id, offset));
        }
    }
    nearest.map(|(_, _, offset)| offset)
}

/// Preserve animation identity during hitstop without exposing a running clock.
unsafe fn opponent_motion(
    reads: &super::super::frame::FrameReads,
    enemy: *mut game::Object,
    stopped: bool,
) -> MotionTiming {
    MotionTiming {
        kind: reads.motion_kind(enemy),
        frame: reads.motion_frame(enemy),
        rate: if stopped { 0. } else { reads.motion_rate(enemy) },
        remaining: None,
    }
}

unsafe fn opponent_information(
    reads: &super::super::frame::FrameReads,
    enemy: *mut game::Object,
    status: i32,
    situation: i32,
) -> kirby_assist_core::shared::observations::observation::OpponentInformation {
    reads.opponent_information(game::battle_object_id(enemy), || {
        let mut vulnerability = game::target_vulnerability(enemy);
        if vulnerability == Some(true) && reads.body(enemy, false)
            == kirby_assist_core::shared::observations::projectile_geometry::Body::Inactive
        {
            vulnerability = Some(false);
        }
        kirby_assist_core::shared::observations::observation::OpponentInformation {
            vulnerability,
            predictions: opponent_predictions(reads, enemy, status, situation, vulnerability),
        }
    })
}

unsafe fn opponent_predictions(
    reads: &super::super::frame::FrameReads,
    enemy: *mut game::Object,
    status: i32,
    situation: i32,
    vulnerability: Option<bool>,
) -> kirby_assist_core::shared::observations::gameplay::OpponentPredictions {
    let stopped = reads.is_stop(enemy);
    let mut timing = opponent_motion(reads, enemy, stopped);
    let MotionTiming { kind, frame, rate, .. } = timing;
    let running = kirby_assist_core::shared::timing::clock_known(kind, frame, rate);
    if running {
        let cancel = game::cancel_frame(enemy, kind, false);
        timing.remaining = kirby_assist_core::shared::observations::gameplay::recovery_frames(
            frame, reads.motion_end_frame(enemy), cancel, rate,
        );
    }
    let motion = (running || stopped && kind != 0 && frame.is_finite() && frame >= 0.)
        .then_some(timing);
    let native_recovery = if (kirby_assist_core::fighters::native_states::status::DAMAGE
        ..=kirby_assist_core::fighters::native_states::status::DAMAGE_FALL).contains(&status)
    {
        Some(game::work_float(enemy,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME))
    } else if status == kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE {
        Some(game::work_int(enemy,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME) as f32)
    } else {
        None
    };
    let actionable_in = if stopped {
        None
    } else if let Some(remaining) = native_recovery {
        // Reaction and shieldstun clocks are independent of animation duration.
        (remaining.is_finite() && (0.0..=120.0).contains(&remaining)).then_some(remaining)
    } else if game::cancel_enabled(enemy)
        || kirby_assist_core::fighters::native_states::jump_or_fall(status)
        || kirby_assist_core::policies::reaction_rules::automatic_start_status(status)
            && !matches!(status,
                kirby_assist_core::fighters::native_states::status::LANDING
                    ..=kirby_assist_core::fighters::native_states::status::LANDING_LIGHT)
    {
        Some(0.0)
    } else {
        motion.and_then(|m| m.remaining)
    };
    kirby_assist_core::shared::observations::gameplay::OpponentPredictions {
        motion,
        actionable_in,
        vulnerable_in: if vulnerability == Some(true) { Some(0.0) } else if vulnerability == Some(false) && !stopped && motion.is_some() {
            frames_until(frame, game::normal_hit_frame(enemy, kind, false), rate)
        } else { None },
        air_physics: (!stopped && situation == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| reads.air_physics(enemy, false)).flatten(),
    }
}

#[cfg(test)]
pub(in super::super) unsafe fn spacing_opponent(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
) -> Option<Opponent> {
    spacing_opponent_ranked(reads, own, own_id, 4., 20., 12., None).map(|(enemy, _)| enemy)
}

pub(in super::super) unsafe fn spacing_opponent_ranked(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    horizon: f32,
    range: f32,
    height: f32,
    incoming_source: Option<u32>,
) -> Option<(Opponent, f32)> {
    let roster = reads.roster()?;
    use kirby_assist_core::fighters::native_states::situation::AIR;
    use kirby_assist_core::policies::auto_spacing::proximity_entry;
    use kirby_assist_core::shared::observations::battle_objects::distance_squared;
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;

    let stopped = reads.is_stop(own);
    let situation = reads.situation_kind(own);
    let own_pose = GameplayContext {
        position: [reads.pos_x(own), reads.pos_y(own)],
        velocity: if stopped { [0.; 2] } else { [reads.speed_x(own), reads.speed_y(own)] },
        situation,
        air_physics: (situation == AIR && !stopped).then(|| reads.air_physics(own, false)).flatten(),
        ..GameplayContext::default()
    };
    if ![horizon, range, height].iter().all(|v| v.is_finite() && *v >= 0.) {
        return None;
    }
    let team = reads.team(own);
    let mut nearest: Option<((bool, f32, f32), Opponent, f32)> = None;
    for id in roster.into_iter().flatten() {
        if incoming_source.is_some_and(|source| source != id) {
            continue;
        }
        let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
            continue;
        };
        let status = reads.status_kind(enemy);
        let situation = reads.situation_kind(enemy);
        if !matches!(
            situation,
            kirby_assist_core::fighters::native_states::situation::GROUND
                | kirby_assist_core::fighters::native_states::situation::AIR
        ) || !kirby_assist_core::policies::reaction_rules::automatic_target_available(status)
            || kirby_assist_core::fighters::native_states::fighter_noncombat(
                reads.fighter_kind(enemy),
                status,
            )
            || reads.capture_link(enemy)
        {
            continue;
        }
        let information = opponent_information(reads, enemy, status, situation);
        let vulnerable = information.vulnerability == Some(true);
        let stopped = reads.is_stop(enemy);
        let mut predictions = information.predictions;
        // A gap before the first or between successive hits is not recovery.
        // Withhold the spacing opening until the final known active frame ends.
        use kirby_assist_core::fighters::{fighter_data, native_states::status as st};
        if matches!(status, st::ATTACK..=st::ATTACK_AIR | st::CATCH | st::CATCH_DASH | st::CATCH_TURN) {
            let kind = reads.fighter_kind(enemy);
            predictions.actionable_in = predictions.motion.and_then(|motion| {
                let remaining = predictions.actionable_in?;
                if remaining <= 0. || motion.rate <= 0. { return None; }
                let (last, total) = if status >= st::CATCH {
                    let grab = fighter_data::ordinary_grab(kind, status)?;
                    (u16::from(grab.last), None)
                } else {
                    let data = fighter_data::fighter(kind)?.move_for_motion(motion.kind)?;
                    (data.last_active()?, data.total)
                };
                if motion.frame < f32::from(last) + 1. { return None; }
                // The animation can outlast the move. Use the earlier deadline.
                let deadline = total.map_or(remaining, |end| {
                    remaining.min((f32::from(end) - motion.frame) / motion.rate)
                });
                (deadline > 0.).then_some(deadline)
            });
        }
        let target = Opponent {
            id,
            status,
            situation,
            vulnerable,
            previous_status: reads.previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
            attack_active: game::fighter_attack_active(enemy),
            position: reads.target_position(enemy),
            velocity: if stopped {
                [0.; 2]
            } else {
                [reads.speed_x(enemy), reads.speed_y(enemy)]
            },
            ..Default::default()
        }.with_predictions(predictions);
        let distance = distance_squared(own_pose.position, target.position);
        if !distance.is_finite() || !target.velocity.iter().all(|v| v.is_finite()) {
            continue;
        }
        let scale = reads.scale(enemy);
        let facing_us = (own_pose.position[0] - target.position[0]) * reads.facing(enemy);
        let reach = kirby_assist_core::fighters::fighter_data::spacing_reach(
            reads.fighter_kind(enemy), status, !facing_us.is_finite() || facing_us >= 0.,
        ) * scale;
        if !(0.01..=10.).contains(&scale) {
            continue;
        }
        if incoming_source.is_some() {
            return Some((target, reach));
        }
        let entry = proximity_entry(own_pose, target, horizon, [range.max(reach), height]);
        let rank = (entry.is_none(), entry.unwrap_or(0.), distance);
        if nearest.is_none_or(|(previous, old, _)| {
            rank < previous || rank == previous && target.id < old.id
        }) {
            nearest = Some((rank, target, reach));
        }
    }
    nearest.map(|(_, target, reach)| (target, reach))
}

/// Builds the bounded target snapshot used by combat policies.
/// # Safety
/// Native fighter IDs must be revalidated by this function before each accessor read.
pub(in super::super) unsafe fn combat_targets(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    watch_trip: bool,
    watch_sdi: bool,
) -> (TripTargets, f32) {
    let roster = reads.roster();
    let own_x = reads.pos_x(own);
    let own_y = reads.pos_y(own);
    let own_entry = if watch_trip {
        game_entry_id(own_id)
    } else {
        -1
    };
    let trip_hit = watch_trip && game::attack_infliction_now(own, game::COLLISION_KIND_MASK_HIT);
    let mut outward = 0.0;
    let mut opposing_count = 0;
    let mut sole_opponent_direction = 0.0;
    let mut attacker_found = false;
    let mut attacker_direction = kirby_assist_core::shared::observations::battle_objects::EntryDirection::default();
    let mut targets = TripTargets::default();
    let Some(roster) = roster else {
        return (targets, outward);
    };
    let attacker_entry = if watch_sdi {
        game::work_int(own, kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID)
    } else {
        -1
    };
    let own_team = reads.team(own);
    for id in roster.into_iter().flatten() {
        let Some(enemy) = reads.hostile_fighter(id, own_id, own_team) else {
            continue;
        };
        if watch_sdi {
            let dx = own_x - reads.pos_x(enemy);
            let direction = if dx.is_finite() && dx.abs() > 0.5 {
                dx.signum()
            } else {
                0.0
            };
            opposing_count += 1;
            sole_opponent_direction = direction;
            if (0..8).contains(&attacker_entry) && game_entry_id(id) == attacker_entry {
                attacker_found = true;
                attacker_direction.observe(direction);
                outward = attacker_direction.direction().unwrap_or(0.0);
            }
        }
        if watch_trip {
            if let Some(slot) = targets.iter_mut().find(|slot| slot.is_none()) {
                *slot = Some(TripTarget {
                    id,
                    status: reads.status_kind(enemy),
                    relative_position: [reads.target_position(enemy)[0] - own_x, reads.pos_y(enemy) - own_y],
                    grounded: reads.situation_kind(enemy) == kirby_assist_core::fighters::native_states::situation::GROUND,
                    // Victim-side last-attacker evidence corroborates HIT, but is not
                    // an exact collision recipient. Core also requires a fresh trip.
                    hit_confirmed: kirby_assist_core::fighters::kirby::trip_hit_confirmed(
                        trip_hit, own_entry, || game::work_int(enemy,
                            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID),
                    ),
                });
            }
        }
    }
    if watch_sdi && !attacker_found && opposing_count == 1 {
        outward = sole_opponent_direction;
    }
    (targets, outward)
}

/// Optional onstage reactions and shield punishes from the bounded fighter roster.
pub(in super::super) struct RuleTargetQuery {
    pub(in super::super) follow: Option<u32>,
    pub(in super::super) watch_shield_punish: bool,
    pub(in super::super) watch_events: bool,
    pub(in super::super) sequence_follow: bool,
}

pub(in super::super) unsafe fn rule_targets(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    query: RuleTargetQuery,
) -> (
    [Option<kirby_assist_core::shared::observations::gameplay::ObservedOpponent>; 8],
    Option<Opponent>,
) {
    let RuleTargetQuery {
        follow,
        watch_shield_punish,
        watch_events,
        sequence_follow,
    } = query;
    let mut targets = [None; 8];
    let mut following = None;
    // A committed response follows only its locked actor during recovery.
    // It never searches other fighters for a fresh punish in that state.
    if !watch_events && !watch_shield_punish {
        return (
            targets,
            follow.and_then(|id| rule_follow(reads, own, own_id, id, sequence_follow)),
        );
    }

    let Some(roster) = reads.roster() else {
        return (targets, following);
    };
    let team = reads.team(own);
    let own_position = [reads.pos_x(own), reads.pos_y(own)];
    for id in roster.into_iter().flatten() {
        let Some(e) = reads.hostile_fighter(id, own_id, team) else {
            continue;
        };
        let status = reads.status_kind(e);
        if status >= kirby_assist_core::fighters::native_states::status::FINAL
            && kirby_assist_core::fighters::native_states::fighter_noncombat(reads.fighter_kind(e), status)
        {
            continue;
        }
        let available = kirby_assist_core::policies::reaction_rules::automatic_target_available(status);
        let retained_follow = sequence_follow
            && follow == Some(id)
            && kirby_assist_core::policies::reaction_rules::automatic_follow_target_available(status);
        if !(available || retained_follow) {
            continue;
        }
        use kirby_assist_core::fighters::native_states::{situation as situations, status as statuses};
        let event = kirby_assist_core::policies::reaction_rules::simple_event_for_status(status);
        let watch_event = available && watch_events && event.is_some();
        let grab = available && watch_shield_punish
            && kirby_assist_core::policies::out_of_shield::automatic_shield_target_status(status);
        if (!grab && !watch_event && follow != Some(id)) || reads.capture_link(e) {
            continue;
        }
        let situation = reads.situation_kind(e);
        let from_ledge = event.is_some()
            && (statuses::CLIFF_CATCH_MOVE..=statuses::CLIFF_JUMP3)
                .contains(&reads.previous_status(e, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX));
        let eligible_event = watch_event && !from_ledge && if matches!(status, statuses::ESCAPE_AIR | statuses::ESCAPE_AIR_SLIDE) {
            situation == situations::AIR
        } else {
            situation == situations::GROUND
        };
        let watch_punish = grab && !from_ledge
            && matches!(situation, situations::GROUND | situations::AIR);
        if !eligible_event && !watch_punish && follow != Some(id) {
            continue;
        }
        let position = reads.target_position(e);
        let stopped = reads.is_stop(e);
        let tracked = follow == Some(id);
        let information = opponent_information(reads, e, status, situation);
        let vulnerability = information.vulnerability;
        let predictions = information.predictions;
        let eligible_grab = watch_punish && predictions.vulnerable_in.is_some();
        let motion = predictions.motion.unwrap_or_else(|| opponent_motion(reads, e, stopped));
        let velocity = if !stopped {
            [reads.speed_x(e), reads.speed_y(e)]
        } else {
            [0.; 2]
        };
        if tracked {
            following = Some(Opponent {
                id,
                status,
                situation,
                position,
                velocity,
                vulnerable: vulnerability == Some(true),
                ..Default::default()
            }.with_predictions(predictions));
        }
        if !eligible_event && !eligible_grab {
            continue;
        }
        kirby_assist_core::shared::observations::battle_objects::insert_nearest(
            &mut targets,
            kirby_assist_core::shared::observations::gameplay::ObservedOpponent {
                id,
                status,
                situation,
                motion: motion.kind,
                frame: motion.frame,
                rate: motion.rate,
                position,
                velocity,
                air_physics: predictions.air_physics,
                vulnerable_in: predictions.vulnerable_in,
                actionable_in: predictions.actionable_in,
            },
            |target| {
                kirby_assist_core::shared::observations::battle_objects::distance_squared(own_position, target.position)
            },
        );
    }
    (targets, following)
}

/// Updates observation state for a configured reaction-rule follow-up.
/// # Safety
/// Any native objects read by the function must remain valid for this observation.
unsafe fn rule_follow(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    id: u32,
    sequence_follow: bool,
) -> Option<Opponent> {
    if !reads.roster()?.contains(&Some(id)) {
        return None;
    }
    let e = reads.hostile_fighter(id, own_id, reads.team(own))?;
    let status = reads.status_kind(e);
    if status >= kirby_assist_core::fighters::native_states::status::FINAL
        && kirby_assist_core::fighters::native_states::fighter_noncombat(reads.fighter_kind(e), status)
    {
        return None;
    }
    if !(kirby_assist_core::policies::reaction_rules::automatic_target_available(status)
        || sequence_follow
            && kirby_assist_core::policies::reaction_rules::automatic_follow_target_available(status))
        || reads.capture_link(e)
    {
        return None;
    }
    let situation = reads.situation_kind(e);
    let information = opponent_information(reads, e, status, situation);
    let vulnerable = information.vulnerability == Some(true);
    Some(Opponent {
        id,
        status,
        situation,
        vulnerable,
        position: reads.target_position(e),
        velocity: if reads.is_stop(e) { [0.; 2] } else { [reads.speed_x(e), reads.speed_y(e)] },
        ..Default::default()
    }.with_predictions(information.predictions))
}

// Prefer the tracked opponent through its get-up; selection uses the existing
// bounded follow box. All stage preparation queries are ground-only.
/// Clock-only observation for a committed literal tape whose own pose has zero
/// motion rate or a held edge-balancing pose. Read the already locked actor; no roster scan, hitbox/physics
/// lookup, ray query or action-readiness query. Never retain its native pointer.
/// Reads animation timing for an already selected ledge target without rescanning the roster.
pub(in super::super) unsafe fn tracked_ledge_clock(reads: &super::super::frame::FrameReads) -> Option<Opponent> {
    let id = STATE
        .try_lock()
        .ok()?
        .combat
        .ledge
        .policy()?
        .observation_target()?;
    if !reads.roster()?.contains(&Some(id)) || !game::is_active(id) {
        return None;
    }
    let object = game::module_accessor(id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
        return None;
    }
    let motion = opponent_motion(reads, object, reads.is_stop(object));
    let motion = kirby_assist_core::shared::timing::clock_known(
        motion.kind, motion.frame, motion.rate,
    ).then_some(motion);
    let status = reads.status_kind(object);
    let cliff_position = observed_cliff_position(reads, object, status);
    Some(Opponent {
        id,
        status,
        previous_status: reads.previous_status(object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
        cliff_position,
        situation: reads.situation_kind(object),
        // One read on the already locked actor, only while actually at ledge.
        vulnerable: (kirby_assist_core::policies::ledge_trap::CLIFF_CATCH_MOVE
            ..=kirby_assist_core::policies::ledge_trap::CLIFF_WAIT)
            .contains(&status)
            && game::target_vulnerability(object) == Some(true),
        position: [reads.pos_x(object), reads.pos_y(object)],
        ..Opponent::default()
    }.with_predictions(kirby_assist_core::shared::observations::gameplay::OpponentPredictions {
        motion, ..Default::default()
    }))
}

/// Selects the nearest valid opponent relevant to the current ledge observation.
/// # Safety
/// Native object accessors are only valid during the current observation.
pub(in super::super) unsafe fn nearest_ledge_opponent(
    reads: &super::super::frame::FrameReads,
    object: *mut game::Object,
    own_id: u32,
    settings: AssistSettings,
) -> Option<Opponent> {
    let (tracked, preview) = {
        let state = STATE.try_lock().ok()?;
        (
            state
                .combat
                .ledge
                .policy()
                .and_then(LedgeTrap::observation_target),
            state
                .presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.preview_slot().is_some()),
        )
    };
    let roster = reads.roster()?;
    let position = [reads.pos_x(object), reads.pos_y(object)];
    let team = reads.team(object);
    let mut nearest: Option<(f32, Opponent)> = None;
    for id in roster.into_iter().flatten() {
        let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
            continue;
        };
        let status = reads.status_kind(enemy);
        let previous_status =
            reads.previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX);
        let on_ledge = (CLIFF_CATCH_MOVE..=CLIFF_JUMP3).contains(&status);
        let recent_option = (kirby_assist_core::fighters::native_states::status::CLIFF_ATTACK..=CLIFF_JUMP3)
            .contains(&previous_status)
            || settings.drop_defense
                && reads.situation_kind(enemy) == 2
                && (CLIFF_CATCH_MOVE..=kirby_assist_core::fighters::native_states::status::CLIFF_WAIT)
                    .contains(&previous_status);
        if !preview && !on_ledge && !recent_option && tracked != Some(id) {
            continue;
        }
        let mut vulnerability = game::target_vulnerability(enemy);
        if vulnerability == Some(true) && reads.body(enemy, false)
            == kirby_assist_core::shared::observations::projectile_geometry::Body::Inactive
        {
            vulnerability = Some(false);
        }
        let vulnerable = vulnerability == Some(true);
        let cliff_position = observed_cliff_position(reads, enemy, status);
        let frame = reads.motion_frame(enemy);
        let rate = reads.motion_rate(enemy);
        let kind = reads.motion_kind(enemy);
        let cancel = if ((kirby_assist_core::fighters::native_states::status::CLIFF_ATTACK
            ..=kirby_assist_core::fighters::native_states::status::CLIFF_JUMP3)
            .contains(&status)
            || matches!(
                status,
                kirby_assist_core::fighters::native_states::status::ATTACK_AIR
                    | kirby_assist_core::fighters::native_states::ESCAPE_AIR
                    ..=kirby_assist_core::fighters::native_states::ESCAPE_AIR_SLIDE
            ))
            && kind != 0
        {
            game::cancel_frame(enemy, kind, false)
        } else {
            0.0
        };
        let stopped = reads.is_stop(enemy);
        let motion =
            (frame.is_finite() && frame >= 0.0 && kind != 0 && rate.is_finite() && rate > 0.0)
                .then(|| MotionTiming {
                    kind,
                    frame,
                    rate: if stopped { 0.0 } else { rate },
                    remaining: (!stopped).then(|| kirby_assist_core::shared::observations::gameplay::recovery_frames(
                        frame,
                        reads.motion_end_frame(enemy),
                        cancel,
                        rate,
                    )).flatten(),
                });
        // None means unknown, not "vulnerable immediately". Divide animation
        // time by its native rate in frames_until before comparing attack startup.
        let vulnerable_in = if !stopped && vulnerability == Some(false)
            && motion.is_some()
            && (kirby_assist_core::fighters::native_states::status::CLIFF_ATTACK
                ..=kirby_assist_core::fighters::native_states::status::CLIFF_JUMP3)
                .contains(&status)
        {
            frames_until(frame, game::normal_hit_frame(enemy, kind, false), rate).or_else(|| {
                // Grounded ledge options keep an instance-specific normal-hit
                // deadline in their shared cliff status work. Never read this
                // status-local slot from jump/fall, which use different work.
                if (kirby_assist_core::fighters::native_states::status::CLIFF_ATTACK
                    ..=kirby_assist_core::fighters::native_states::status::CLIFF_ESCAPE)
                    .contains(&status)
                {
                    frames_until(frame, game::work_float(enemy, kirby_assist_core::fighters::native_states::work_ids::FIGHTER_STATUS_CLIFF_WORK_FLOAT_HIT_NORMAL_FRAME), rate)
                } else {
                    None
                }
            })
        } else {
            None
        };
        let opponent = Opponent {
            id,
            status,
            previous_status,
            situation: reads.situation_kind(enemy),
            position: [reads.pos_x(enemy), reads.pos_y(enemy)],
            vulnerable,
            velocity: if stopped { [0.; 2] } else { [reads.speed_x(enemy), reads.speed_y(enemy)] },
            cliff_position,
            attack_active: game::fighter_attack_active(enemy),
            ..Opponent::default()
        }.with_predictions(kirby_assist_core::shared::observations::gameplay::OpponentPredictions {
            vulnerable_in,
            motion,
            air_physics: if !stopped && reads.situation_kind(enemy) == 2
                && !matches!(
                    status,
                    kirby_assist_core::fighters::native_states::status::CLIFF_JUMP1
                        | kirby_assist_core::fighters::native_states::status::CLIFF_JUMP2
                ) {
                reads.air_physics(enemy, false)
            } else {
                None
            },
            actionable_in: if stopped { None } else if status == kirby_assist_core::fighters::native_states::status::CLIFF_JUMP3
                && cancel.is_finite()
                && cancel > 0.0
            {
                if cancel <= frame {
                    Some(0.0)
                } else {
                    frames_until(frame, cancel, rate)
                }
            } else if matches!(
                status,
                kirby_assist_core::fighters::native_states::status::CLIFF_ATTACK
                    ..=kirby_assist_core::fighters::native_states::status::CLIFF_ESCAPE
            ) {
                motion.and_then(|motion| motion.remaining)
            } else if kirby_assist_core::fighters::native_states::jump_or_fall(status) {
                Some(0.0)
            } else if matches!(
                status,
                kirby_assist_core::fighters::native_states::status::ATTACK_AIR
                    | kirby_assist_core::fighters::native_states::ESCAPE_AIR
                    ..=kirby_assist_core::fighters::native_states::ESCAPE_AIR_SLIDE
            ) {
                if game::cancel_enabled(enemy) {
                    Some(0.0)
                } else {
                    motion.and_then(|motion| motion.remaining)
                }
            } else {
                None
            },
        });
        // Rank hanging fighters by the verified cliff anchor. Their body
        // positions vary with the hang animation and fighter size.
        let anchor = opponent.cliff_position.unwrap_or(opponent.position);
        let distance = kirby_assist_core::shared::observations::battle_objects::distance_squared(
            position, anchor,
        );
        if !distance.is_finite()
            || !opponent.velocity.iter().all(|value| value.is_finite())
        {
            continue;
        }
        if tracked == Some(id) {
            return Some(opponent);
        }
        // Squared distance ranks candidates without a square root. A tracked
        // target returned above wins, preventing mid-option target switching.
        if nearest.as_ref().is_none_or(|(best, _)| distance < *best) {
            nearest = Some((distance, opponent));
        }
    }
    nearest.map(|(_, opponent)| opponent)
}

/// Bounded ordinary-grab warning pass: existing roster, status filter first.
/// No hitbox scans, allocated lists or retained game pointers. Command grabs
/// are excluded until their timing/geometry has a verified model.
pub(in super::super) unsafe fn grab_targets(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    _fallback: kirby_assist_core::policies::autopilot_guard::Envelope,
) -> kirby_assist_core::policies::spot_dodge::GrabTargets {
    use kirby_assist_core::policies::spot_dodge::GrabTargets;

    let mut targets = GrabTargets::default();
    let Some(roster) = reads.roster() else {
        return targets;
    };
    let team = reads.team(own);
    for (slot, id) in targets.iter_mut().zip(roster.into_iter().flatten()) {
        let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
            continue;
        };
        let status = reads.status_kind(enemy);
        if !matches!(
            status,
            kirby_assist_core::fighters::native_states::CATCH
                | kirby_assist_core::fighters::native_states::CATCH_DASH
                | kirby_assist_core::fighters::native_states::CATCH_TURN
        ) || reads.situation_kind(enemy) != kirby_assist_core::fighters::native_states::situation::GROUND
            || reads.capture_link(enemy)
        {
            continue;
        }
        let enemy_kind = reads.fighter_kind(enemy);
        let Some(grab) = kirby_assist_core::fighters::fighter_data::ordinary_grab(enemy_kind, status)
        else {
            continue;
        };
        use kirby_assist_core::policies::spot_dodge::GrabForecast;
        let stopped = reads.is_stop(enemy);
        let frame = reads.motion_frame(enemy);
        let velocity = if stopped { [0.; 2] } else { [reads.speed_x(enemy), reads.speed_y(enemy)] };
        #[cfg(test)]
        let forecast = GrabForecast::Estimate;
        #[cfg(not(test))]
        let forecast = match game::queries::fighter_grabs(enemy) {
            Ok(snapshot) => snapshot.forecast(frame < f32::from(grab.first), velocity, || {
                use kirby_assist_core::shared::observations::projectile_geometry::Body;
                let body = match reads.body(own, true) {
                    Body::Measured(bounds) => bounds,
                    Body::Unsupported => _fallback.fallback_bounds(
                        [reads.pos_x(own), reads.pos_y(own), game::pos_z(own)], reads.scale(own),
                    )?,
                    Body::Inactive | Body::Unknown => return None,
                };
                let speed = if reads.is_stop(own) { [0.; 2] } else { [reads.speed_x(own), reads.speed_y(own)] };
                Some((body, speed))
            }),
            Err(game::grabs::ReadError::UnsupportedLayout) => GrabForecast::Estimate,
            Err(_) => GrabForecast::NoContact,
        };
        let reach = if forecast == GrabForecast::Estimate {
            let Some(reach) = kirby_assist_core::fighters::fighter_data::incoming_grab_reach(enemy_kind, grab.reach)
            else { continue };
            let scale = reads.scale(enemy);
            if !(0.01..=10.).contains(&scale) { continue; }
            reach * scale
        } else { 0. };
        *slot = Some(kirby_assist_core::policies::spot_dodge::Target {
            id,
            status,
            motion: reads.motion_kind(enemy),
            frame,
            forecast,
            // Retain grab identity during hitstop without forecasting progress.
            rate: if stopped { 0. } else { reads.motion_rate(enemy) },
            position: [reads.pos_x(enemy), reads.pos_y(enemy)],
            velocity,
            facing: reads.facing(enemy),
            first: grab.first,
            last: grab.last,
            reach,
        });
    }
    targets
}
