//! Opponent acquisition and interpreted timing.
use super::super::frame::FrameReads;
use super::*;
use crate::grab_forecast::Forecast;
use kirby_assist_core::fighters::{fighter_data, native_states::{self, situation, status, work_ids}};
use kirby_assist_core::assistance::reaction_rules;
use kirby_assist_core::shared::observations::{battle_objects::{self, FightersInGame}, gameplay};

/// Preserve the occupied roster slot for grab tracking. Filter a known source
/// before accessing any other fighter's native object.
unsafe fn opponents(
    reads: &FrameReads,
    roster: FightersInGame,
    own: game::Handle,
    own_id: u32,
    source: Option<u32>,
) -> impl Iterator<Item = (usize, u32, game::Handle)> + '_ {
    let team = reads.team(own);
    roster.into_iter().enumerate().filter_map(move |(slot, id)| {
        let id = id?;
        if source.is_some_and(|target| target != id) {
            return None;
        }
        let enemy = reads.hostile_fighter(id, own_id, team)?;
        Some((slot, id, enemy))
    })
}

unsafe fn observed_cliff_position(
    reads: &FrameReads,
    object: game::Handle,
    status: i32,
) -> Option<[f32; 2]> {
    if status != status::CLIFF_WAIT {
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
    reads: &FrameReads,
    own: game::Handle,
    own_id: u32,
    input_delay: f32,
    check_overlap: bool,
) -> (Option<[f32; 2]>, bool) {
    use kirby_assist_core::shared::observations::projectile_geometry::Body;
    let Some(roster) = reads.roster() else { return (None, false); };
    let mut overlap = false;
    let frames = input_delay.clamp(0., 4.);
    use kirby_assist_core::shared::observations::trajectory::Motion;
    let movement = |object, position| {
        let moving = frames > 0. && !reads.is_stop(object);
        Some(Motion {
            position,
            velocity: if moving { [reads.projected_speed_x(object, frames), reads.speed_y(object)] } else { [0.; 2] },
            air: if moving && reads.situation_kind(object) == situation::AIR {
                Some(reads.air_physics(object, false)?)
            } else { None },
        })
    };
    let Some(player) = movement(own, reads.position(own)) else { return (None, false) };
    let mut nearest: Option<(f32, u32, [f32; 2])> = None;
    for (_, id, enemy) in opponents(reads, roster, own, own_id, None) {
        let status = reads.status_kind(enemy);
        if !reaction_rules::automatic_target_available(status)
            || status >= status::FINAL && native_states::fighter_noncombat(reads.fighter_kind(enemy), status)
        {
            continue;
        }
        let Some(position) = reads.target_position(enemy) else { continue; };
        let Some(target) = movement(enemy, position) else { continue };
        let Some(offset) = player.offset_to(target, frames) else { continue; };
        // Turning only needs a direction; crouch requires two measured volumes.
        if check_overlap && !overlap {
            if let (Body::Measured(a), Body::Measured(b)) = (reads.body(own, false), reads.body(enemy, false)) {
                let own_body = Motion { position: [a.origin[0], a.origin[1]], ..player };
                let enemy_body = Motion { position: [b.origin[0], b.origin[1]], ..target };
                overlap = own_body.offset_to(enemy_body, frames).is_some_and(|[dx, dy]| {
                    dx.abs() <= a.dimensions[0] + b.dimensions[0]
                        && (-b.dimensions[1]..=a.dimensions[1]).contains(&dy)
                        && (a.origin[2] - b.origin[2]).abs() <= a.dimensions[2] + b.dimensions[2]
                });
            }
        }
        let distance = offset[0] * offset[0] + offset[1] * offset[1];
        if distance.is_finite() && nearest.is_none_or(|(old_distance, old_id, _)| {
            (distance, id) < (old_distance, old_id)
        }) {
            nearest = Some((distance, id, offset));
        }
    }
    (nearest.map(|(_, _, offset)| offset), overlap)
}

/// Preserve animation identity during hitstop without exposing a running clock.
unsafe fn opponent_motion(reads: &FrameReads, enemy: game::Handle, stopped: bool) -> MotionTiming {
    MotionTiming {
        kind: reads.motion_kind(enemy),
        frame: reads.motion_frame(enemy),
        rate: if stopped { 0. } else { reads.motion_rate(enemy) },
        remaining: None,
    }
}

unsafe fn target_vulnerability(reads: &FrameReads, enemy: game::Handle) -> Option<bool> {
    use kirby_assist_core::shared::observations::projectile_geometry::Body;
    if !game::target_vulnerability(enemy)? {
        return Some(false);
    }
    match reads.body(enemy, false) {
        Body::Measured(_) | Body::Unsupported => Some(true),
        Body::Inactive => Some(false),
        Body::Unknown => None,
    }
}

unsafe fn opponent_information(
    reads: &FrameReads,
    enemy: game::Handle,
    status: i32,
    situation: i32,
) -> kirby_assist_core::shared::observations::observation::OpponentInformation {
    reads.opponent_information(game::battle_object_id(enemy), || {
        let vulnerability = target_vulnerability(reads, enemy);
        kirby_assist_core::shared::observations::observation::OpponentInformation {
            vulnerability,
            predictions: opponent_predictions(reads, enemy, status, situation, vulnerability),
        }
    })
}

// A ground dodge begins on a hittable frame. Its two native countdowns
// run consecutively, even when stale rolls change the animation rate.
// Use the post-dodge opening so a startup cannot land inside intangibility.
unsafe fn dodge_opening(
    enemy: game::Handle,
    status: i32,
    vulnerable: Option<bool>,
) -> Option<f32> {
    if game::status_changing(enemy) || game::status_kind(enemy) != status {
        return None;
    }
    let before = game::work_int(enemy, work_ids::DODGE_XLU_FRAME);
    let remaining = game::work_int(enemy, work_ids::DODGE_NORMAL_FRAME);
    if !(0..=120).contains(&before) || !(0..=120).contains(&remaining)
        || before + remaining > 120 || before > 0 && remaining == 0
        || vulnerable? != (before > 0 || remaining == 0)
    {
        return None;
    }
    Some((before + remaining) as f32)
}

unsafe fn opponent_predictions(
    reads: &FrameReads,
    enemy: game::Handle,
    status: i32,
    situation: i32,
    vulnerability: Option<bool>,
) -> gameplay::OpponentPredictions {
    let stopped = reads.is_stop(enemy);
    let mut timing = opponent_motion(reads, enemy, stopped);
    let MotionTiming { kind, frame, rate, .. } = timing;
    let running = kirby_assist_core::shared::timing::clock_known(kind, frame, rate);
    if running {
        let cancel = game::cancel_frame(enemy, kind, false);
        timing.remaining = gameplay::recovery_frames(frame, reads.motion_end_frame(enemy), cancel, rate);
    }
    let motion = (running || stopped && kind != 0 && frame.is_finite() && frame >= 0.).then_some(timing);
    let native_recovery = if (status::DAMAGE..=status::DAMAGE_FALL).contains(&status) {
        Some(game::work_float(enemy, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME))
    } else if status == status::GUARD_DAMAGE {
        Some(game::work_int(enemy, work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME) as f32)
    } else {
        None
    };
    let actionable_in = if stopped {
        None
    } else if let Some(remaining) = native_recovery {
        // Reaction and shieldstun clocks are independent of animation duration.
        (remaining.is_finite() && (0.0..=120.0).contains(&remaining)).then_some(remaining)
    } else if game::cancel_enabled(enemy)
        || native_states::jump_or_fall(status)
        || reaction_rules::automatic_start_status(status)
            && !matches!(status, status::LANDING..=status::LANDING_LIGHT)
    {
        Some(0.0)
    } else {
        // An active search can outlast a move's hitboxes. Its remaining
        // animation is not a verified opening for a punish or a grab.
        motion.and_then(|m| m.remaining).filter(|_| game::search_active_part_count(enemy) == 0)
    };
    gameplay::OpponentPredictions {
        motion,
        actionable_in,
        vulnerable_in: if matches!(status, status::ESCAPE | status::ESCAPE_F | status::ESCAPE_B) {
            if stopped || situation != situation::GROUND || !running { None }
            else { dodge_opening(enemy, status, vulnerability) }
        } else if vulnerability == Some(true) { Some(0.0) } else if vulnerability == Some(false) && !stopped && motion.is_some() {
            frames_until(frame, game::normal_hit_frame(enemy, kind, false), rate)
        } else { None },
        air_physics: (!stopped && situation == situation::AIR)
            .then(|| reads.air_physics(enemy, false)).flatten(),
    }
}

pub(in super::super) unsafe fn spacing_opponent_ranked(
    reads: &FrameReads,
    own: game::Handle,
    own_id: u32,
    incoming_source: Option<u32>,
) -> Option<Opponent> {
    use kirby_assist_core::shared::observations::battle_objects::distance_squared;

    let roster = reads.roster()?;
    let own_position = reads.position(own);
    let mut nearest: Option<(f32, Opponent)> = None;
    for (_, id, enemy) in opponents(reads, roster, own, own_id, incoming_source) {
        let status = reads.status_kind(enemy);
        let situation = reads.situation_kind(enemy);
        if !matches!(situation, situation::GROUND | situation::AIR)
            || !reaction_rules::automatic_target_available(status)
            || native_states::fighter_noncombat(reads.fighter_kind(enemy), status)
            || reads.capture_link(enemy)
        {
            continue;
        }
        let Some(position) = reads.target_position(enemy) else { continue; };
        let information = opponent_information(reads, enemy, status, situation);
        let vulnerable = information.vulnerability == Some(true);
        let stopped = reads.is_stop(enemy);
        let mut predictions = information.predictions;
        // A gap before the first or between successive hits is not recovery.
        // Withhold the spacing opening until the final known active frame ends.
        if matches!(status, status::ATTACK..=status::ATTACK_AIR | status::CATCH | status::CATCH_DASH | status::CATCH_TURN) {
            let kind = reads.fighter_kind(enemy);
            predictions.actionable_in = predictions.motion.and_then(|motion| {
                let remaining = predictions.actionable_in?;
                if remaining <= 0. || motion.rate <= 0. { return None; }
                let (last, total) = if status >= status::CATCH {
                    let grab = fighter_data::ordinary_grab(kind, status)?;
                    (u16::from(grab.last), None)
                } else {
                    let data = fighter_data::spacing_attack(kind, status, motion.kind)?;
                    // A jab can chain and an aerial can land before its animation ends.
                    if !data.whiff_eligible { return None; }
                    (data.last_active()?, data.total)
                };
                // The inclusive one-based last frame is the exclusive native end.
                if motion.frame < f32::from(last) { return None; }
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
            position,
            velocity: reads.movement_velocity(enemy, stopped),
            ..Default::default()
        }.with_predictions(predictions);
        let distance = distance_squared(own_position, target.position);
        if !distance.is_finite() || !target.velocity.iter().all(|v| v.is_finite()) {
            continue;
        }
        if incoming_source.is_some() {
            return Some(target);
        }
        // Without verified move geometry, rank current positions, not projected hits.
        if nearest.is_none_or(|(previous, old)| {
            distance < previous || distance == previous && target.id < old.id
        }) {
            nearest = Some((distance, target));
        }
    }
    nearest.map(|(_, target)| target)
}

/// Builds the bounded target snapshot used by combat policies.
/// # Safety
/// Native fighter IDs must be revalidated by this function before each accessor read.
pub(in super::super) unsafe fn combat_targets(
    reads: &FrameReads,
    own: game::Handle,
    own_id: u32,
    watch_trip: bool,
    watch_sdi: bool,
) -> (TripTargets, f32) {
    let roster = reads.roster();
    let [own_x, own_y] = reads.position(own);
    let own_entry = if watch_trip { game_entry_id(own_id) } else { -1 };
    // The victim can enter SLIP after the one-update contact pulse. The
    // status latch is valid only while Kirby is still in the same tilt.
    let in_tilt = watch_trip && matches!(reads.status_kind(own), status::ATTACK_LW3 | status::ATTACK_S3);
    let trip_hit = watch_trip && (game::attack_infliction_now(own, game::COLLISION_KIND_MASK_HIT)
        || in_tilt && game::contact_latched(own, game::COLLISION_KIND_MASK_HIT));
    let mut outward = 0.0;
    let mut opposing_count = 0;
    let mut sole_opponent_direction = 0.0;
    let mut attacker_found = false;
    let mut attacker_direction = battle_objects::EntryDirection::default();
    let mut targets = TripTargets::default();
    let Some(roster) = roster else {
        return (targets, outward);
    };
    let attacker_entry = if watch_sdi {
        game::work_int(own, work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID)
    } else {
        -1
    };
    for (_, id, enemy) in opponents(reads, roster, own, own_id, None) {
        if watch_sdi {
            let dx = own_x - reads.pos_x(enemy);
            let direction = if dx.is_finite() && dx.abs() > 0.5 { dx.signum() } else { 0.0 };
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
                let status = reads.status_kind(enemy);
                let Some([x, y]) = reads.target_position(enemy) else { continue; };
                let hit_confirmed = if trip_hit && (0..8).contains(&own_entry) {
                    let attacker = game::work_int(enemy,
                        work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID);
                    // In 13.0.5 SLIP_DAMAGE can retain the victim's own entry.
                    // Only accept this alongside Kirby's tilt HIT in a fully
                    // resolved duel. Core requires a new, nearby grounded slip.
                    kirby_assist_core::fighters::kirby::trip_hit_confirmed(true, own_entry, || attacker)
                        || in_tilt && (status::SLIP..status::SLIP_WAIT).contains(&status)
                            && (0..8).contains(&attacker) && attacker == game_entry_id(id)
                            && game::with_current(|sample, now| {
                                sample.identity().local == own_id && sample.roster(now).is_some()
                                    && sample.duel_opponent_id() == Some(id)
                            }) == Some(true)
                } else {
                    false
                };
                *slot = Some(TripTarget {
                    id,
                    status,
                    relative_position: [x - own_x, y - own_y],
                    body_half_width: match reads.body(enemy, false) {
                        kirby_assist_core::shared::observations::projectile_geometry::Body::Measured(bounds) =>
                            bounds.dimensions[0],
                        _ => 0.,
                    },
                    grounded: reads.situation_kind(enemy) == situation::GROUND,
                    hit_confirmed,
                });
            }
        }
    }
    if watch_sdi && !attacker_found && opposing_count == 1
        && game::with_current(|sample, _| {
            sample.unresolved() == 0 && sample.roster_ids == roster
        }).unwrap_or(false)
    {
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
    reads: &FrameReads,
    own: game::Handle,
    own_id: u32,
    query: RuleTargetQuery,
) -> ([Option<gameplay::ObservedOpponent>; 8], Option<Opponent>) {
    let RuleTargetQuery { follow, watch_shield_punish, watch_events, sequence_follow } = query;
    let mut targets = [None; 8];
    let mut following = None;
    // During recovery, only visit the locked fighter. No new event can
    // claim the response and no local position or event timing is needed.
    let follow_only = !watch_events && !watch_shield_punish;
    if follow_only && follow.is_none() {
        return (targets, None);
    }
    let Some(roster) = reads.roster() else { return (targets, None) };
    let source = if follow_only { follow } else { None };
    let own_position = (!follow_only).then(|| reads.position(own));
    for (_, id, enemy) in opponents(reads, roster, own, own_id, source) {
        let status = reads.status_kind(enemy);
        if status >= status::FINAL && native_states::fighter_noncombat(reads.fighter_kind(enemy), status) {
            continue;
        }
        let available = reaction_rules::automatic_target_available(status);
        let retained_follow = sequence_follow
            && follow == Some(id)
            && reaction_rules::automatic_follow_target_available(status);
        if !(available || retained_follow) {
            continue;
        }
        let event = reaction_rules::simple_event_for_status(status);
        let watch_event = available && watch_events && event.is_some();
        let grab = available && watch_shield_punish
            && kirby_assist_core::assistance::out_of_shield::automatic_shield_target_status(status);
        if (!grab && !watch_event && follow != Some(id)) || reads.capture_link(enemy) {
            continue;
        }
        let situation = reads.situation_kind(enemy);
        let from_ledge = grab && event.is_some()
            && (status::CLIFF_CATCH_MOVE..=status::CLIFF_JUMP3)
                .contains(&reads.previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX));
        let eligible_event = watch_event && if matches!(status, status::ESCAPE_AIR | status::ESCAPE_AIR_SLIDE) {
            situation == situation::AIR
        } else {
            situation == situation::GROUND
        };
        let watch_punish = grab && !from_ledge
            && matches!(situation, situation::GROUND | situation::AIR);
        if !eligible_event && !watch_punish && follow != Some(id) {
            continue;
        }
        // Dodges are identified by native status and fighter-root range.
        // Their hurtboxes can disappear or shift as invincibility begins.
        let position = if eligible_event {
            let root = reads.position(enemy);
            if !root.into_iter().all(f32::is_finite) { continue; }
            root
        } else {
            let Some(position) = reads.target_position(enemy) else { continue; };
            position
        };
        let stopped = reads.is_stop(enemy);
        let tracked = follow == Some(id);
        let information = opponent_information(reads, enemy, status, situation);
        let vulnerability = information.vulnerability;
        let predictions = information.predictions;
        let eligible_grab = watch_punish && predictions.vulnerable_in.is_some();
        let velocity = reads.movement_velocity(enemy, stopped);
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
        let Some(own_position) = own_position else { break };
        if !eligible_event && !eligible_grab {
            continue;
        }
        let motion = predictions.motion.unwrap_or_else(|| opponent_motion(reads, enemy, stopped));
        battle_objects::insert_nearest(
            &mut targets,
            gameplay::ObservedOpponent {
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
                battle_objects::distance_squared(own_position, target.position)
            },
        );
    }
    (targets, following)
}

/// Clock-only observation for a committed literal tape whose own pose has zero
/// motion rate or a held edge-balancing pose. Read the already locked actor; no roster scan, hitbox/physics
/// lookup, ray query or action-readiness query. Never retain its native pointer.
/// Reads animation timing for an already selected ledge target without rescanning the roster.
pub(in super::super) unsafe fn tracked_ledge_clock(reads: &FrameReads, tracked: Option<u32>) -> Option<Opponent> {
    let id = tracked?;
    if !reads.roster()?.contains(&Some(id)) || !game::is_active(id) {
        return None;
    }
    let object = super::super::frame::checked_accessor(id)?;
    let motion = opponent_motion(reads, object, reads.is_stop(object));
    let motion = kirby_assist_core::shared::timing::clock_known(motion.kind, motion.frame, motion.rate)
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
        vulnerable: (kirby_assist_core::assistance::ledge_trap::CLIFF_CATCH_MOVE
            ..=kirby_assist_core::assistance::ledge_trap::CLIFF_WAIT)
            .contains(&status)
            && game::target_vulnerability(object) == Some(true),
        position: reads.position(object),
        ..Opponent::default()
    }.with_predictions(gameplay::OpponentPredictions {
        motion, ..Default::default()
    }))
}

/// Selects the nearest valid opponent relevant to the current ledge observation.
/// # Safety
/// Native object accessors are only valid during the current observation.
pub(in super::super) unsafe fn nearest_ledge_opponent(
    reads: &FrameReads,
    object: game::Handle,
    own_id: u32,
    settings: kirby_assist_core::bridge::api::LedgeFilter,
    tracked: Option<u32>,
    preview: bool,
) -> Option<Opponent> {
    let roster = reads.roster()?;
    let position = reads.position(object);
    let mut nearest: Option<(bool, f32, Opponent)> = None;
    for (_, id, enemy) in opponents(reads, roster, object, own_id, tracked) {
        let status = reads.status_kind(enemy);
        let previous_status = reads.previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX);
        let on_ledge = (CLIFF_CATCH_MOVE..=CLIFF_JUMP3).contains(&status);
        let drop = !on_ledge && settings.drop_defense
            && (CLIFF_CATCH_MOVE..=status::CLIFF_WAIT).contains(&previous_status)
            && reads.situation_kind(enemy) == situation::AIR;
        if !preview && !on_ledge && !drop && tracked != Some(id) {
            continue;
        }
        let vulnerability = target_vulnerability(reads, enemy);
        let vulnerable = vulnerability == Some(true);
        let cliff_position = observed_cliff_position(reads, enemy, status);
        let frame = reads.motion_frame(enemy);
        let rate = reads.motion_rate(enemy);
        let kind = reads.motion_kind(enemy);
        let cancel = if ((status::CLIFF_ATTACK..=status::CLIFF_JUMP3).contains(&status)
            || matches!(
                status,
                status::ATTACK_AIR | native_states::ESCAPE_AIR..=native_states::ESCAPE_AIR_SLIDE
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
                    remaining: (!stopped).then(|| gameplay::recovery_frames(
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
            && (status::CLIFF_ATTACK..=status::CLIFF_JUMP3).contains(&status)
        {
            frames_until(frame, game::normal_hit_frame(enemy, kind, false), rate).or_else(|| {
                // Grounded ledge options keep an instance-specific normal-hit
                // deadline in their shared cliff status work. Never read this
                // status-local slot from jump/fall, which use different work.
                if (status::CLIFF_ATTACK
                    ..=status::CLIFF_ESCAPE)
                    .contains(&status)
                {
                    frames_until(frame, game::work_float(enemy, work_ids::FIGHTER_STATUS_CLIFF_WORK_FLOAT_HIT_NORMAL_FRAME), rate)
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
            position: reads.position(enemy),
            vulnerable,
            velocity: reads.movement_velocity(enemy, stopped),
            cliff_position,
            attack_active: game::fighter_attack_active(enemy),
            ..Opponent::default()
        }.with_predictions(gameplay::OpponentPredictions {
            vulnerable_in,
            motion,
            air_physics: if !stopped
                && reads.situation_kind(enemy) == 2
                && !matches!(status, status::CLIFF_JUMP1 | status::CLIFF_JUMP2)
            {
                reads.air_physics(enemy, false)
            } else {
                None
            },
            actionable_in: if stopped {
                None
            } else if status == status::CLIFF_JUMP3 && cancel.is_finite() && cancel > 0.0 {
                if cancel <= frame {
                    Some(0.0)
                } else {
                    frames_until(frame, cancel, rate)
                }
            } else if matches!(status, status::CLIFF_ATTACK..=status::CLIFF_ESCAPE) {
                motion.and_then(|motion| motion.remaining)
            } else if native_states::jump_or_fall(status) {
                Some(0.0)
            } else if matches!(
                status,
                status::ATTACK_AIR | native_states::ESCAPE_AIR..=native_states::ESCAPE_AIR_SLIDE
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
        let distance = battle_objects::distance_squared(position, anchor);
        if !distance.is_finite() || !opponent.velocity.iter().all(|value| value.is_finite()) {
            continue;
        }
        if tracked == Some(id) {
            return Some(opponent);
        }
        // An idle hang must not mask another fighter's selected getup.
        // Only an already playing timeline locks a target.
        let slot = kirby_assist_core::assistance::ledge_trap::option_slot(status)
            .or_else(|| drop.then_some(kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot::Drop));
        let responding = !preview && slot.is_some_and(|slot| settings.slots[slot as usize]);
        if nearest.as_ref().is_none_or(|(active, best, _)| {
            if responding == *active { distance < *best } else { responding }
        }) {
            nearest = Some((responding, distance, opponent));
        }
    }
    nearest.map(|(_, _, opponent)| opponent)
}

/// Ordinary startup uses a verified inactive slot table. Live catch geometry
/// takes precedence, including misses. Specials require a current overlap.
pub(in super::super) unsafe fn grab_targets(
    reads: &FrameReads,
    own: game::Handle,
    own_id: u32,
) -> kirby_assist_core::assistance::spot_dodge::GrabTargets {
    use kirby_assist_core::assistance::spot_dodge::GrabTargets;

    let mut targets = GrabTargets::default();
    let Some(roster) = reads.roster() else {
        return targets;
    };
    for (slot, id, enemy) in opponents(reads, roster, own, own_id, None) {
        let status = reads.status_kind(enemy);
        let ordinary = matches!(status, native_states::CATCH | native_states::CATCH_DASH | native_states::CATCH_TURN);
        let situation = reads.situation_kind(enemy);
        if !(ordinary && situation == situation::GROUND
            || status >= status::SPECIAL_N && matches!(situation, situation::GROUND | situation::AIR))
            || reads.capture_link(enemy)
        {
            continue;
        }
        let kind = reads.fighter_kind(enemy);
        if !ordinary && native_states::fighter_noncombat(kind, status) { continue; }
        let grab = fighter_data::ordinary_grab(kind, status);
        use kirby_assist_core::assistance::spot_dodge::GrabForecast;
        let stopped = reads.is_stop(enemy);
        let frame = reads.motion_frame(enemy);
        let velocity = reads.movement_velocity(enemy, stopped);
        let mut target = kirby_assist_core::assistance::spot_dodge::Target {
            id,
            status,
            motion: reads.motion_kind(enemy),
            frame,
            forecast: GrabForecast::NoContact,
            // Retain grab identity during hitstop without forecasting progress.
            rate: if stopped { 0. } else { reads.motion_rate(enemy) },
            position: reads.position(enemy),
            velocity,
            facing: reads.facing(enemy),
            first: grab.map_or(0, |g| g.first),
            last: grab.map_or(0, |g| g.last),
        };
        if let Ok(snapshot) = game::queries::fighter_grabs(enemy) {
            use kirby_assist_core::shared::observations::projectile_geometry::Body;
            let defender = || {
                let Body::Measured(bounds) = reads.body(own, true) else { return None };
                Some((bounds, reads.movement_velocity(own, reads.is_stop(own))))
            };
            target.forecast = if snapshot.confirmed_inactive() {
                let startup = || {
                    let data = grab?;
                    let scale = reads.scale(enemy);
                    if !kirby_assist_core::shared::timing::clock_known(target.motion, frame, target.rate)
                        || reads.is_stop(own) || !(0.01..=10.).contains(&scale)
                        || frame >= f32::from(data.first) - 1. { return None; }
                    let Body::Measured(body) = reads.body(enemy, false) else { return None };
                    let (own_body, mut speed) = defender()?;
                    let start = (f32::from(data.first) - 1. - frame) / target.rate;
                    speed[0] = reads.projected_speed_x(own, start);
                    target.startup_contact(data.reach.map(|r| r * scale),
                        (body, game::pos_z(enemy)), (own_body, speed))
                };
                startup().map_or(GrabForecast::NoContact, GrabForecast::Contact)
            } else {
                snapshot.forecast(velocity, defender)
            };
        }
        if grab.is_none() && target.forecast != GrabForecast::Contact(0.) { continue; }
        targets[slot] = Some(target);
    }
    targets
}
