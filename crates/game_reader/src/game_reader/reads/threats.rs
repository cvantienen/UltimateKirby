//! Incoming attack geometry and threat assessment.
use super::super::frame::FrameReads;
use super::*;
use kirby_assist_core::fighters::native_states::situation;
use kirby_assist_core::assistance::autopilot_guard::{Envelope, IncomingAssessment};
use kirby_assist_core::assistance::attack_forecast;
use kirby_assist_core::shared::observations::battle_objects;
use kirby_assist_core::shared::observations::gameplay::AirPhysics;
use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds, GuardBubble, body_contact};

/// Checks one object's active hitboxes against shared defender bounds.
struct HitboxScan<'a> {
    reads: &'a FrameReads,
    own: *mut game::Object,
    velocity: [f32; 2],
    situation: i32,
    envelope: Envelope,
    bounds: &'a mut Option<BodyBounds>,
    shield: Option<GuardBubble>,
    air: [Option<AirPhysics>; 2],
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
    use super::super::hitboxes::DamageSlot;
    while let Some(slot) =
        attacks.next_damage(scan.reads, scan.situation, target_velocity, true)
    {
        let hitbox = match slot {
            DamageSlot::Hitbox(hitbox) => hitbox,
            DamageSlot::Unknown => continue,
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
            return result;
        }
        let envelope = scan.envelope;
        if scan.bounds.is_none() {
            if let Body::Measured(body) = scan.reads.body(scan.own, true) {
                *scan.bounds = Some(body);
            } else if scan.shield.is_none() {
                return result;
            }
        }
        // Check both shapes separately. A shrinking or tilted guard can expose
        // a hurtbox, and a projectile can strike the bubble before the body.
        let body_time = scan.bounds.and_then(|target| body_contact(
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
        scan_incoming_fighter_attack(reads, own, own_id, velocity, envelope)
    })
}

unsafe fn scan_incoming_fighter_attack(
    reads: &FrameReads,
    own: *mut game::Object,
    own_id: u32,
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
    let mut bounds = None;
    let shield = kirby_assist_core::assistance::out_of_shield::shielding(reads.status_kind(own))
        .then(|| game::queries::guard_bubble(own)).flatten();

    let mut result = IncomingAssessment::Clear;
    // Preserve both roster order and the generation observed for each projectile.
    let fighters = roster.into_iter().flatten().map(|id| (id, None));
    let projectiles = reads.projectile_sources().iter().copied().map(|key| (key.id, Some(key)));
    for (id, key) in fighters.chain(projectiles) {
        let Some(enemy) = reads.hostile_source(id, own_id, team) else { continue };
        let fighter = id >> 28 == battle_objects::OBJECT_CATEGORY_FIGHTER;
        let (stopped, speed) = if fighter {
            (
                reads.is_stop(enemy),
                [reads.speed_x(enemy), reads.speed_y(enemy)],
            )
        } else {
            let Some(key) = key else { continue };
            let Some(information) = reads.projectile_information(key) else {
                continue;
            };
            if !information.hostile_to(team) {
                continue;
            }
            (information.stopped, information.velocity)
        };
        let target_velocity = if stopped { [0.; 2] } else { speed };
        let enemy_air = (fighter && !stopped && reads.situation_kind(enemy) == situation::AIR)
            .then(|| reads.air_physics(enemy, false))
            .flatten();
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
            if let Some(window) = attack_forecast::observed_active_window(kind, motion, frame, rate) {
                // Geometry includes its endpoint, but the first inactive frame does not count.
                active_envelope.forecast = active_envelope.forecast.min(window.remaining.next_down().max(0.));
            }
        }
        // Active geometry may be far from its owner's root (disjoints/articles).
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
                    velocity,
                    situation: own_situation,
                    envelope: active_envelope,
                    bounds: &mut bounds,
                    shield,
                    air: [own_air, enemy_air],
                },
            )
        };
        let observed = match observed {
            IncomingAssessment::ObservedGeometry { time, hit, .. } => {
                IncomingAssessment::ObservedGeometry { source: Some(id), time, hit }
            }
            other => other,
        };
        result = result.merge(observed);
    }
    result
}
