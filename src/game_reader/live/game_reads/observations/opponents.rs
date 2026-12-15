//! Opponent acquisition and interpreted timing.
use super::*;

unsafe fn roster_opponent(
    reads: &super::super::frame::FrameReads,
    id: u32,
    own_id: u32,
    team: u64,
) -> Option<*mut game::Object> {
    if id == own_id
        || id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
    {
        return None;
    }
    let enemy = game::module_accessor(id);
    if !game::object_pointer_aligned(enemy) || game::battle_object_id(enemy) != id || !reads.hostile_to(enemy, team) {
        return None;
    }
    Some(enemy)
}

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

/// finds the nearest valid enemy fighter and returns that enemy’s position relative to you.
/// # Safety
/// Native manager and object state must remain valid during this synchronous query.
pub(in super::super) unsafe fn posture_opponent(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
) -> Option<[f32; 2]> {
    // roster consists of all potential fighter IDs in the current match.
    let roster = reads.roster()?;
    // x,y, and team of the controlled(you) fighter.
    let own_x = reads.pos_x(own);
    let own_y = reads.pos_y(own);
    let team = reads.team(own);
    let mut nearest: Option<(f32, [f32; 2])> = None;
    for id in roster.into_iter().flatten() {
        let Some(enemy) = roster_opponent(reads, id, own_id, team) else {
            continue;
        };
        let dx = reads.pos_x(enemy) - own_x;
        let dy = reads.pos_y(enemy) - own_y;
        let distance = dx * dx + dy * dy;
        if distance.is_finite() && nearest.is_none_or(|old| distance < old.0) {
            nearest = Some((distance, [dx, dy]));
        }
    }
    nearest.map(|(_, offset)| offset)
}

unsafe fn opponent_predictions(
    reads: &super::super::frame::FrameReads,
    enemy: *mut game::Object,
    status: i32,
    situation: i32,
    vulnerability: Option<bool>,
) -> kirby_assist_core::shared::observations::gameplay::OpponentPredictions {
    let kind = reads.motion_kind(enemy);
    let frame = reads.motion_frame(enemy);
    let rate = reads.motion_rate(enemy);
    let cancel = if kind != 0 { game::cancel_frame(enemy, kind, false) } else { 0.0 };
    let motion = kirby_assist_core::shared::timing::clock_known(kind, frame, rate).then(|| MotionTiming {
        kind, frame, rate,
        remaining: kirby_assist_core::shared::observations::gameplay::recovery_frames(
            frame, reads.motion_end_frame(enemy), cancel, rate,
        ),
    });
    let stopped = reads.is_stop(enemy);
    let motion = motion.map(|mut timing| {
        if stopped { timing.remaining = None; }
        timing
    });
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
        air_physics: (situation == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| native_air_physics(enemy)).flatten(),
    }
}

#[cfg(test)]
pub(in super::super) unsafe fn spacing_opponent(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
) -> Option<Opponent> {
    spacing_opponent_ranked(reads, own, own_id, 4., 20., 12.)
}

pub(in super::super) unsafe fn spacing_opponent_ranked(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    horizon: f32,
    range: f32,
    height: f32,
) -> Option<Opponent> {
    let roster = reads.roster()?;
    let position = [reads.pos_x(own), reads.pos_y(own)];
    let velocity = if reads.is_stop(own) { [0.; 2] } else { [reads.speed_x(own), reads.speed_y(own)] };
    let team = reads.team(own);
    let mut nearest: Option<((bool, f32, f32), Opponent)> = None;
    for id in roster.into_iter().flatten() {
        let Some(enemy) = roster_opponent(reads, id, own_id, team) else {
            continue;
        };
        let status = reads.status_kind(enemy);
        let situation = reads.situation_kind(enemy);
        if !matches!(
            situation,
            kirby_assist_core::fighters::native_states::situation::GROUND
                | kirby_assist_core::fighters::native_states::situation::AIR
                | kirby_assist_core::fighters::native_states::situation::CLIFF
        ) || (!kirby_assist_core::policies::reaction_rules::automatic_target_available(status)
            && !matches!(
                status,
                kirby_assist_core::fighters::native_states::status::CLIFF_CATCH_MOVE
                    ..=kirby_assist_core::fighters::native_states::status::CLIFF_JUMP3
            ))
            || kirby_assist_core::fighters::native_states::fighter_noncombat(
                reads.fighter_kind(enemy),
                status,
            )
            || reads.capture_link(enemy)
        {
            continue;
        }
        let vulnerability = game::target_vulnerability(enemy);
        let vulnerable = vulnerability == Some(true);
        let stopped = reads.is_stop(enemy);
        let predictions = opponent_predictions(reads, enemy, status, situation, vulnerability);
        let target = Opponent {
            id,
            status,
            situation,
            vulnerable,
            previous_status: reads.previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
            attack_active: game::fighter_attack_active(enemy),
            position: [reads.pos_x(enemy), reads.pos_y(enemy)],
            velocity: if stopped {
                [0.; 2]
            } else {
                [reads.speed_x(enemy), reads.speed_y(enemy)]
            },
            ..Default::default()
        }.with_predictions(predictions);
        let distance = kirby_assist_core::shared::observations::battle_objects::distance_squared(position, target.position);
        if distance.is_finite()
            && target
                .position
                .iter()
                .chain(target.velocity.iter())
                .all(|v| v.is_finite())
        {
            let Some(rank) = interaction_rank(position, velocity, target, horizon, range, height) else {
                continue;
            };
            if nearest.is_none_or(|(old, _)| rank.0 < old.0
                || rank.0 == old.0 && (rank.1 < old.1 || rank.1 == old.1 && rank.2 < old.2)) {
                nearest = Some((rank, target));
            }
        }
    }
    nearest.map(|(_, target)| target)
}

fn interaction_rank(
    position: [f32; 2], velocity: [f32; 2], target: Opponent,
    horizon: f32, range: f32, height: f32,
) -> Option<(bool, f32, f32)> {
    if ![horizon, range, height].iter().all(|v| v.is_finite() && *v >= 0.)
        || !velocity.iter().chain(position.iter()).all(|v| v.is_finite()) {
        return None;
    }
    let offset = [target.position[0] - position[0], target.position[1] - position[1]];
    let relative = [target.velocity[0] - velocity[0], target.velocity[1] - velocity[1]];
    let mut interval = [0_f32, horizon.min(120.)];
    let mut intersects = true;
    for axis in 0..2 {
        let radius = if axis == 0 { range } else { height };
        if relative[axis] == 0. {
            intersects &= offset[axis].abs() <= radius;
        } else {
            let a = (-radius - offset[axis]) / relative[axis];
            let b = (radius - offset[axis]) / relative[axis];
            interval[0] = interval[0].max(a.min(b));
            interval[1] = interval[1].min(a.max(b));
        }
    }
    intersects &= interval[0] <= interval[1];
    let speed_squared = relative[0] * relative[0] + relative[1] * relative[1];
    let closest = if speed_squared > 0. {
        (-(offset[0] * relative[0] + offset[1] * relative[1]) / speed_squared)
            .clamp(0., horizon.min(120.))
    } else { 0. };
    let separation = [offset[0] + relative[0] * closest, offset[1] + relative[1] * closest];
    let distance = separation[0] * separation[0] + separation[1] * separation[1];
    distance.is_finite().then_some((!intersects, if intersects { interval[0] } else { closest }, distance))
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
) -> ([Option<TripTarget>; 8], f32) {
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
    let mut targets = [None; 8];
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
        let Some(enemy) = roster_opponent(reads, id, own_id, own_team) else {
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
                    previous_status: reads
                        .previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
                    relative_position: [reads.pos_x(enemy) - own_x, reads.pos_y(enemy) - own_y],
                    grounded: reads.situation_kind(enemy) == kirby_assist_core::fighters::native_states::situation::GROUND,
                    // Victim-side last-attacker evidence corroborates HIT, but is not
                    // an exact collision recipient. Core also requires a fresh trip.
                    hit_confirmed: trip_hit && (0..8).contains(&own_entry) && game::work_int(enemy,
                        kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID) == own_entry,
                });
            }
        }
    }
    if watch_sdi && !attacker_found && opposing_count == 1 {
        outward = sole_opponent_direction;
    }
    (targets, outward)
}

/// Optional onstage reactions, front grabs and either-side shield fallbacks. Status and
/// spatial filters precede detailed reads; sixteen copied actor IDs bound the pass.
pub(in super::super) struct RuleTargetQuery {
    pub(in super::super) follow: Option<u32>,
    pub(in super::super) grab_range: Option<[f32; 2]>,
    pub(in super::super) shield_fallback: bool,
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
        grab_range,
        shield_fallback,
        watch_events,
        sequence_follow,
    } = query;
    let mut targets = [None; 8];
    let mut following = None;
    // A committed response follows only its locked actor during recovery.
    // It never searches other fighters for a fresh punish in that state.
    if !watch_events && grab_range.is_none() {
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
    let grab_from = grab_range
        .filter(|r| r[0].is_finite() && r[0] > 0. && r[1].is_finite() && r[1] >= 0.)
        .map(|r| (own_position, reads.facing(own), r));
    for id in roster.into_iter().flatten() {
        let Some(e) = roster_opponent(reads, id, own_id, team) else {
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
        let event = available
            && watch_events
            && matches!(
                status,
                kirby_assist_core::fighters::native_states::ESCAPE
                    ..=kirby_assist_core::fighters::native_states::ESCAPE_AIR_SLIDE
            );
        let grab = available
            && grab_from.is_some()
            && shield_fallback
            && kirby_assist_core::policies::out_of_shield::automatic_shield_target_status(status);
        if !grab && !event && follow != Some(id) {
            continue;
        }
        if reads.capture_link(e) {
            continue;
        }
        let situation = reads.situation_kind(e);
        let eligible_event = event
            && !((kirby_assist_core::fighters::native_states::status::CLIFF_CATCH_MOVE
                ..=kirby_assist_core::fighters::native_states::status::CLIFF_JUMP3)
                .contains(&reads.previous_status(e, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX))
                || matches!(
                    status,
                    kirby_assist_core::fighters::native_states::ESCAPE
                        ..=kirby_assist_core::fighters::native_states::ESCAPE_B
                ) && situation != kirby_assist_core::fighters::native_states::situation::GROUND
                || matches!(
                    status,
                    kirby_assist_core::fighters::native_states::ESCAPE_AIR
                        | kirby_assist_core::fighters::native_states::ESCAPE_AIR_SLIDE
                ) && situation != kirby_assist_core::fighters::native_states::situation::AIR);
        let position = [reads.pos_x(e), reads.pos_y(e)];
        let eligible_grab =
            grab && grab_from.is_some_and(|(from, facing, range)| {
                facing.is_finite()
                    && facing.abs() >= 0.5
                    && (shield_fallback || (position[0] - from[0]) * facing > 0.)
                    && within_observation_range(from, position, range)
            }) && game::target_vulnerability(e) == Some(true)
                && !(event
                    && (kirby_assist_core::fighters::native_states::status::CLIFF_CATCH_MOVE
                        ..=kirby_assist_core::fighters::native_states::status::CLIFF_JUMP3)
                        .contains(
                            &reads.previous_status(e, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
                        ));
        if !eligible_event && !eligible_grab && follow != Some(id) {
            continue;
        }
        let motion = MotionTiming {
            kind: reads.motion_kind(e),
            frame: reads.motion_frame(e),
            rate: reads.motion_rate(e),
            remaining: None,
        };
        let predictions = if eligible_grab {
            opponent_predictions(reads, e, status, situation, Some(true))
        } else {
            kirby_assist_core::shared::observations::gameplay::OpponentPredictions {
                motion: Some(motion), ..Default::default()
            }
        };
        // Only current grab candidates need a velocity read for startup reach.
        let velocity_x = if eligible_grab && !reads.is_stop(e) { reads.speed_x(e) } else { 0. };
        if follow == Some(id) {
            following = Some(Opponent {
                id,
                status,
                situation,
                position,
                velocity: [velocity_x, 0.],
                vulnerable: eligible_grab,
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
                velocity_x,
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
    if id == own_id
        || id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
    {
        return None;
    }
    let e = game::module_accessor(id);
    if !game::object_pointer_aligned(e) || game::battle_object_id(e) != id || !reads.hostile_to(e, reads.team(own)) {
        return None;
    }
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
    let vulnerability = game::target_vulnerability(e);
    let vulnerable = vulnerability == Some(true);
    Some(Opponent {
        id,
        status,
        situation,
        vulnerable,
        position: [reads.pos_x(e), reads.pos_y(e)],
        velocity: if reads.is_stop(e) { [0.; 2] } else { [reads.speed_x(e), reads.speed_y(e)] },
        ..Default::default()
    }.with_predictions(opponent_predictions(reads, e, status, situation, vulnerability)))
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
    if !game::is_active(id) {
        return None;
    }
    let object = game::module_accessor(id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
        return None;
    }
    let motion = MotionTiming {
        kind: reads.motion_kind(object),
        frame: reads.motion_frame(object),
        rate: reads.motion_rate(object),
        remaining: None,
    };
    let motion = (motion.kind != 0
        && motion.frame.is_finite()
        && motion.frame >= 0.0
        && motion.rate.is_finite()
        && motion.rate > 0.0)
        .then_some(motion);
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
    let (tracked, roster, preview) = {
        let state = STATE.try_lock().ok()?;
        (
            state
                .combat
                .ledge
                .policy()
                .and_then(LedgeTrap::observation_target),
            state.session_route.ledge_roster.map(|(ids, _)| ids)?,
            state
                .presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.preview_slot().is_some()),
        )
    };
    let position = [reads.pos_x(object), reads.pos_y(object)];
    let team = reads.team(object);
    let mut nearest: Option<(f32, Opponent)> = None;
    for id in roster.into_iter().flatten() {
        if id == own_id {
            continue;
        }
        if !game::is_active(id) {
            continue;
        }
        let enemy = game::module_accessor(id);
        if !game::object_pointer_aligned(enemy) || game::battle_object_id(enemy) != id || !reads.hostile_to(enemy, team) {
            continue;
        }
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
        let vulnerability = game::target_vulnerability(enemy);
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
                    rate,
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
            air_physics: if reads.situation_kind(enemy) == 2
                && !matches!(
                    status,
                    kirby_assist_core::fighters::native_states::status::CLIFF_JUMP1
                        | kirby_assist_core::fighters::native_states::status::CLIFF_JUMP2
                ) {
                native_air_physics(enemy)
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
        let dx = opponent.position[0] - position[0];
        let dy = opponent.position[1] - position[1];
        let distance = dx * dx + dy * dy;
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
) -> [Option<kirby_assist_core::policies::spot_dodge::Target>; 8] {
    let mut targets = [None; 8];
    let Some(roster) = reads.roster() else {
        return targets;
    };
    let own_position = [reads.pos_x(own), reads.pos_y(own)];
    let team = reads.team(own);
    for id in roster.into_iter().flatten() {
        // Skip if the enemy is null, the ID doesn't match, or the enemy is on the same team.
        let Some(enemy) = roster_opponent(reads, id, own_id, team) else {
            continue;
        };
        // Skip if the enemy is not in a grab state or is otherwise unavailable.
        let status = reads.status_kind(enemy);
        if !matches!(
            status,
            kirby_assist_core::fighters::native_states::CATCH
                | kirby_assist_core::fighters::native_states::CATCH_DASH
                | kirby_assist_core::fighters::native_states::CATCH_TURN
        ) || reads.capture_link(enemy)
        {
            continue;
        }
        let enemy_kind = reads.fighter_kind(enemy);
        let Some(mut grab) = kirby_assist_core::fighters::fighter_data::ordinary_grab(enemy_kind, status)
        else {
            continue;
        };
        // Use that attacker's saved reach override, never the controlled
        // fighter's reach. Release catalog locks before any native reads.
        if let Some(reach) = super::super::SEQUENCES.get().and_then(|saved| {
            saved
                .lock()
                .ok()
                .and_then(|c| c.tuning.get(&enemy_kind).and_then(|t| t.0[kirby_assist_core::fighters::fighter_tuning::GRAB_RANGE]))
        }) {
            grab.reach = Some(reach);
        }
        let Some(reach) = grab.reach else {
            continue;
        };
        let scale = game::scale(enemy);
        if !scale.is_finite() || !(0.01..=10.0).contains(&scale) {
            continue;
        }
        let reach = reach * scale;
        kirby_assist_core::shared::observations::battle_objects::insert_nearest(
            &mut targets,
            kirby_assist_core::policies::spot_dodge::Target {
                id,
                status,
                motion: reads.motion_kind(enemy),
                frame: reads.motion_frame(enemy),
                // Retain grab identity during hitstop without forecasting progress.
                rate: if reads.is_stop(enemy) { 0. } else { reads.motion_rate(enemy) },
                position: [reads.pos_x(enemy), reads.pos_y(enemy)],
                velocity: [reads.speed_x(enemy), reads.speed_y(enemy)],
                facing: reads.facing(enemy),
                first: grab.first,
                last: grab.last,
                reach,
            },
            |target| {
                kirby_assist_core::shared::observations::battle_objects::distance_squared(own_position, target.position)
            },
        );
    }
    targets
}
