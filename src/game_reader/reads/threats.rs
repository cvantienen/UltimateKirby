//! Incoming attack geometry and threat assessment.
use super::super::frame::FrameReads;
use super::*;
use kirby_assist_core::fighters::native_states::{situation, status};
use kirby_assist_core::policies::autopilot_guard::{self, Envelope, IncomingAssessment};
use kirby_assist_core::policies::counter;
use kirby_assist_core::shared::observations::battle_objects;
use kirby_assist_core::shared::observations::gameplay::AirPhysics;
use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds, GuardBubble, body_contact};
use kirby_assist_core::shared::observations::trajectory::Motion;

/// Rejects self, unsupported object categories, and inactive attack sources.
/// # Safety
/// The native game API must be available when this function is called.
unsafe fn should_skip_attack_source_id(id: u32, own_id: u32) -> bool {
    if id == own_id
        || !matches!(
            id >> 28,
            battle_objects::OBJECT_CATEGORY_FIGHTER
                | battle_objects::OBJECT_CATEGORY_WEAPON
                | battle_objects::OBJECT_CATEGORY_ITEM
        )
    {
        return true;
    }

    // SAFETY: The caller guarantees that the native game API is available.
    unsafe { !game::is_active(id) }
}

/// Rejects missing, recycled, or friendly attack-source accessors.
/// # Safety
/// If `enemy` is non-null, it must point to a live game object for these reads.
unsafe fn should_skip_attack_source(
    reads: &FrameReads,
    enemy: *mut game::Object,
    id: u32,
    team: u64,
) -> bool {
    if !game::object_pointer_aligned(enemy) {
        return true;
    }
    // SAFETY: the caller guarantees a non-null pointer refers to a live object.
    unsafe { game::battle_object_id(enemy) != id || !reads.hostile_to(enemy, team) }
}

unsafe fn defender_bounds(
    reads: &FrameReads,
    own: *mut game::Object,
    position: [f32; 2],
    envelope: Envelope,
) -> Result<BodyBounds, IncomingAssessment> {
    match reads.body(own, true) {
        Body::Measured(bounds) => Ok(bounds),
        Body::Inactive | Body::Unknown => {
            Err(IncomingAssessment::WarningOnly { source: None, requires_guard: false })
        }
        Body::Unsupported => envelope
            .fallback_bounds([position[0], position[1], game::pos_z(own)], reads.scale(own))
            .ok_or(IncomingAssessment::WarningOnly { source: None, requires_guard: true }),
    }
}

/// Checks one object's active hitboxes against shared defender bounds.
struct HitboxScan<'a> {
    reads: &'a FrameReads,
    own: *mut game::Object,
    position: [f32; 2],
    velocity: [f32; 2],
    situation: i32,
    envelope: Envelope,
    bounds: &'a mut Option<BodyBounds>,
    shield: Option<GuardBubble>,
    nearby_warning: bool,
    air: [Option<AirPhysics>; 2],
    observed_active: &'a mut bool,
}

/// # Safety
/// `own` and `enemy` must point to live game objects with native APIs available.
unsafe fn object_has_active_hitbox_threat(
    enemy: *mut game::Object,
    target_velocity: [f32; 2],
    scan: &mut HitboxScan<'_>,
) -> IncomingAssessment {
    let mut attacks = super::super::hitboxes::AttackScan::new(enemy);
    let mut result = IncomingAssessment::Clear;
    let warning = |requires_guard| IncomingAssessment::WarningOnly { source: None, requires_guard };
    use super::super::hitboxes::DamageSlot;
    while let Some(slot) =
        attacks.next_damage(scan.reads, scan.situation, target_velocity, true)
    {
        *scan.observed_active = true;
        let hitbox = match slot {
            DamageSlot::Hitbox(hitbox) => hitbox,
            DamageSlot::Unknown => {
                result = result.merge(warning(scan.nearby_warning));
                continue;
            }
            DamageSlot::Miss => {
                result = result.merge(IncomingAssessment::ObservedGeometry {
                    source: None,
                    time: None,
                    hit: false,
                });
                continue;
            }
        };
        if !scan.velocity.iter().all(|v| v.is_finite()) {
            return result.merge(warning(true));
        }
        let envelope = scan.envelope;
        let bounds = match scan
            .bounds
            .map(Ok)
            .unwrap_or_else(|| defender_bounds(scan.reads, scan.own, scan.position, envelope))
        {
            Ok(bounds) => {
                *scan.bounds = Some(bounds);
                Some(bounds)
            }
            Err(warning) => {
                result = result.merge(warning);
                if scan.shield.is_none() { return result; }
                None
            }
        };
        // Check both shapes separately. A shrinking or tilted guard can expose
        // a hurtbox, and a projectile can strike the bubble before the body.
        let body_time = bounds.and_then(|target| body_contact(
            hitbox, target.origin, scan.velocity, target.dimensions, envelope.forecast, scan.air,
        ));
        let shield_time = scan.shield.and_then(|shield| {
            shield.contact(hitbox, scan.velocity, envelope.forecast, scan.air)
        });
        if let Some(time) = body_time.into_iter().chain(shield_time).reduce(f32::min) {
            result = result.merge(IncomingAssessment::ObservedGeometry {
                source: None,
                time: Some(time),
                hit: true,
            });
        }
        if matches!(result, IncomingAssessment::Clear) {
            result = IncomingAssessment::ObservedGeometry { source: None, time: None, hit: false };
        }
    }
    result
}

#[cfg(test)]
pub(in super::super) unsafe fn incoming_fighter_attack(
    reads: &FrameReads,
    own: *mut game::Object,
    own_id: u32,
    position: [f32; 2],
    velocity: [f32; 2],
    envelope: Envelope,
) -> bool {
    incoming_fighter_assessment(reads, own, own_id, position, velocity, envelope).requires_guard()
}

/// Shield defense shares one scan of the roster and remembered weapon/item sources.
pub(in super::super) unsafe fn incoming_fighter_assessment(
    reads: &FrameReads,
    own: *mut game::Object,
    own_id: u32,
    position: [f32; 2],
    velocity: [f32; 2],
    envelope: Envelope,
) -> IncomingAssessment {
    reads.guard_assessment(own_id, position, velocity, envelope, || unsafe {
        scan_incoming_fighter_attack(reads, own, own_id, position, velocity, envelope)
    })
}

unsafe fn scan_incoming_fighter_attack(
    reads: &FrameReads,
    own: *mut game::Object,
    own_id: u32,
    position: [f32; 2],
    velocity: [f32; 2],
    envelope: Envelope,
) -> IncomingAssessment {
    let roster = reads.roster().unwrap_or([None; battle_objects::FIGHTER_CAPACITY]);
    let team = reads.team(own);
    let own_situation = reads.situation_kind(own);
    let own_stopped = reads.is_stop(own);
    let own_air =
        (!own_stopped && own_situation == situation::AIR).then(|| reads.air_physics(own, false)).flatten();
    let velocity = if own_stopped { [0.; 2] } else { velocity };
    let player = Motion { position, velocity, air: own_air };
    let mut bounds = None;
    let shield = kirby_assist_core::policies::out_of_shield::shielding(reads.status_kind(own))
        .then(|| game::queries::guard_bubble(own)).flatten();

    let mut result = IncomingAssessment::Clear;
    // Preserve both roster order and the generation observed for each projectile.
    let fighters = roster.into_iter().flatten().map(|id| (id, None));
    let projectiles = reads.projectile_sources().iter().copied().map(|key| (key.id, Some(key)));
    for (id, key) in fighters.chain(projectiles) {
        if unsafe { should_skip_attack_source_id(id, own_id) } {
            continue;
        }
        let enemy = game::module_accessor(id);
        if unsafe { should_skip_attack_source(reads, enemy, id, team) } {
            continue;
        }
        let fighter = id >> 28 == battle_objects::OBJECT_CATEGORY_FIGHTER;
        let (target, stopped, speed) = if fighter {
            (
                [reads.pos_x(enemy), reads.pos_y(enemy)],
                reads.is_stop(enemy),
                [reads.speed_x(enemy), reads.speed_y(enemy)],
            )
        } else {
            let Some(key) = key else { continue };
            let Some(information) = reads.projectile_information(key) else {
                result =
                    result.merge(IncomingAssessment::WarningOnly { source: Some(id), requires_guard: true });
                continue;
            };
            if !information.hostile_to(team) {
                continue;
            }
            (information.position, information.stopped, information.velocity)
        };
        let target_velocity = if stopped { [0.; 2] } else { speed };
        let enemy_air = (fighter && !stopped && reads.situation_kind(enemy) == situation::AIR)
            .then(|| reads.air_physics(enemy, false))
            .flatten();
        let attacker = Motion { position: target, velocity: target_velocity, air: enemy_air };
        // Reuse the same sampled animation clock for live geometry and startup estimates.
        let clock = (fighter && !stopped).then(|| {
            (
                reads.fighter_kind(enemy),
                reads.motion_kind(enemy),
                reads.motion_frame(enemy),
                reads.motion_rate(enemy),
            )
        });
        let mut active_envelope = envelope;
        if let Some((kind, motion, frame, rate)) = clock {
            if let Some(window) = counter::observed_active_window(kind, motion, frame, rate) {
                active_envelope.forecast = active_envelope.forecast.min(window.remaining);
            }
        }
        // Active geometry may be far from its owner's root (disjoints/articles).
        let mut observed_active = false;
        let inactive = fighter && game::fighter_attack_active(enemy) == Some(false);
        let observed = if inactive {
            IncomingAssessment::Clear
        } else {
            object_has_active_hitbox_threat(
                enemy,
                target_velocity,
                &mut HitboxScan {
                    reads,
                    own,
                    position,
                    velocity,
                    situation: own_situation,
                    envelope: active_envelope,
                    bounds: &mut bounds,
                    shield,
                    observed_active: &mut observed_active,
                    air: [own_air, enemy_air],
                    nearby_warning: autopilot_guard::nearby_contact(player, attacker, active_envelope)
                        .is_some(),
                },
            )
        };
        let observed = match observed {
            IncomingAssessment::ObservedGeometry { time, hit, .. } => {
                IncomingAssessment::ObservedGeometry { source: Some(id), time, hit }
            }
            IncomingAssessment::WarningOnly { requires_guard, .. } => {
                IncomingAssessment::WarningOnly { source: Some(id), requires_guard }
            }
            other => other,
        };
        result = result.merge(observed);
        // Do not replace a measured active miss with a root-only startup guess.
        if observed_active {
            continue;
        }
        let Some((kind, motion, frame, rate)) = clock else { continue };
        let status = reads.status_kind(enemy);
        if status >= status::SPECIAL_HI {
            let previous = if status >= status::FINAL {
                reads.previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX)
            } else {
                0
            };
            if autopilot_guard::recovery_warning(
                kind,
                status,
                previous,
                position,
                velocity,
                target,
                target_velocity,
                envelope,
            ) {
                result =
                    result.merge(IncomingAssessment::WarningOnly { source: Some(id), requires_guard: true });
                continue;
            }
        }
        if inactive && !own_stopped && counter::melee_status(status) {
            if let Some(body) = bounds.or_else(|| defender_bounds(reads, own, position, envelope).ok()) {
                bounds = Some(body);
                let Some(position) = reads.target_position(enemy) else { continue; };
                let strike = autopilot_guard::Strike {
                    kind,
                    status,
                    motion,
                    frame,
                    rate,
                    facing: reads.facing(enemy),
                    scale: reads.scale(enemy),
                    z: game::pos_z(enemy),
                    movement: Motion { position, ..attacker },
                };
                if let Some(time) = strike.contact(player, body, envelope.forecast) {
                    result = result.merge(IncomingAssessment::PredictedStrike { source: id, time });
                    continue;
                }
            }
        }
        if let Some(time) =
            autopilot_guard::startup_contact(player, attacker, kind, motion, frame, rate, envelope)
        {
            result = result.merge(IncomingAssessment::CatalogEstimate { source: Some(id), time: Some(time) });
        }
    }
    result
}
