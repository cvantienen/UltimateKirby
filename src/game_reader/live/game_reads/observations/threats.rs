//! Incoming attack geometry and threat assessment.
use super::*;
use kirby_assist_core::policies::autopilot_guard::IncomingAssessment;
use kirby_assist_core::shared::observations::gameplay::AirPhysics;

/// Rejects self, unsupported object categories, and inactive attack sources.
/// # Safety
/// The native game API must be available when this function is called.
unsafe fn should_skip_attack_source_id(id: u32, own_id: u32) -> bool {
    if id == own_id
        || !matches!(
            id >> 28,
            kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
                | kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_WEAPON
                | kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_ITEM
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
    reads: &super::super::frame::FrameReads,
    enemy: *mut game::Object,
    id: u32,
    team: u64,
) -> bool {
    if !game::object_pointer_aligned(enemy) {
        return true;
    }
    // SAFETY: the caller guarantees a non-null pointer refers to a live object.
    // determine if the enemy should be skipped based on its ID and team
    unsafe { game::battle_object_id(enemy) != id || !reads.hostile_to(enemy, team) }
}

/// Checks one object's active hitboxes, sharing the scan budget and own-depth cache.
/// An exhausted geometry budget conservatively reports a threat.
struct HitboxScan<'a> {
    reads: &'a super::super::frame::FrameReads,
    own: *mut game::Object,
    position: [f32; 2],
    velocity: [f32; 2],
    situation: i32,
    envelope: kirby_assist_core::policies::autopilot_guard::Envelope,
    geometry_budget: &'a mut usize,
    own_z: &'a mut Option<f32>,
    own_scale: &'a mut Option<f32>,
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
    while let Some(attack) = attacks.next(scan.geometry_budget) {
        *scan.observed_active = true;
        let data = match attack {
            super::super::hitboxes::ActiveAttack::Copied(data) => data,
            super::super::hitboxes::ActiveAttack::Unavailable => {
                result = result.merge(warning(scan.nearby_warning));
                continue;
            }
            super::super::hitboxes::ActiveAttack::Exhausted => {
                return result.merge(warning(scan.nearby_warning));
            }
        };
        // Wind and search volumes can overlap the fighter without a damaging
        // strike. Keep scanning other slots, but do not arm shield from these.
        if !data.power.is_finite() || data.power <= 0. {
            continue;
        }
        let Some(mask) = super::super::hitboxes::situation_mask(scan.situation) else {
            return warning(scan.nearby_warning);
        };
        if data.situation & mask == 0 {
            if matches!(result, IncomingAssessment::Clear) {
                result = IncomingAssessment::ObservedGeometry { source: None, time: None, hit: false };
            }
            continue;
        }
        let own_scale = *scan.own_scale.get_or_insert_with(|| scan.reads.scale(scan.own));
        let Some(envelope) = scan.envelope.scaled_body(own_scale) else {
            return warning(true);
        };
        let Some(hitbox) = attacks.geometry(scan.reads, data, target_velocity)
        else {
            result = result.merge(warning(scan.nearby_warning));
            continue;
        };
        let z = *scan.own_z.get_or_insert_with(|| game::pos_z(scan.own));
        if !z.is_finite() || !scan.position.iter().chain(scan.velocity.iter()).all(|v| v.is_finite()) {
            return result.merge(warning(true));
        }
        if let Some(contact) = kirby_assist_core::policies::autopilot_guard::active_hitbox_contact_with_air(
            [scan.position[0], scan.position[1], z], scan.velocity, hitbox, envelope, scan.air,
        ) {
            result = result.merge(IncomingAssessment::ObservedGeometry { source: None, time: Some(contact.in_frames), hit: true });
        }
        if matches!(result, IncomingAssessment::Clear) {
            result = IncomingAssessment::ObservedGeometry { source: None, time: None, hit: false };
        }
    }
    result
}

#[cfg(test)]
pub(in super::super) unsafe fn incoming_fighter_attack(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    position: [f32; 2],
    velocity: [f32; 2],
    envelope: kirby_assist_core::policies::autopilot_guard::Envelope,
) -> bool {
    incoming_fighter_assessment(reads, own, own_id, position, velocity, envelope).requires_guard()
}

/// Shield defense shares one scan of the roster and remembered weapon/item sources.
pub(in super::super) unsafe fn incoming_fighter_assessment(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    position: [f32; 2],
    velocity: [f32; 2],
    envelope: kirby_assist_core::policies::autopilot_guard::Envelope,
) -> IncomingAssessment {
    reads.guard_assessment(own_id, position, velocity, envelope, || unsafe {
        scan_incoming_fighter_attack(reads, own, own_id, position, velocity, envelope)
    })
}

unsafe fn scan_incoming_fighter_attack(
    reads: &super::super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    position: [f32; 2],
    velocity: [f32; 2],
    envelope: kirby_assist_core::policies::autopilot_guard::Envelope,
) -> IncomingAssessment {
    let roster = reads.roster();
    let roster = roster.unwrap_or([None; kirby_assist_core::shared::observations::battle_objects::FIGHTER_CAPACITY]);
    let team = reads.team(own);
    let own_situation = reads.situation_kind(own);
    let own_stopped = reads.is_stop(own);
    let own_air = (!own_stopped && own_situation == kirby_assist_core::fighters::native_states::situation::AIR)
        .then(|| reads.air_physics(own, false)).flatten();
    let velocity = if own_stopped {
        [0.; 2]
    } else {
        velocity
    };
    let mut geometry_budget = ATTACK_GEOMETRY_SCAN_BUDGET;
    let mut own_z = None;
    let mut own_scale = None;

    let mut result = IncomingAssessment::Clear;
    let projectiles = reads.projectile_sources();
    // Fighter roster and bounded ATTACK-observed projectiles are distinct scopes.
    for id in roster
        .into_iter()
        .chain(projectiles.map(|key| key.map(|key| key.id)))
        .flatten()
    {
        if unsafe { should_skip_attack_source_id(id, own_id) } {
            continue;
        }
        let enemy = game::module_accessor(id);
        if unsafe { should_skip_attack_source(reads, enemy, id, team) } {
            continue;
        }
        let fighter = id >> 28 == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER;
        let (target, stopped, speed) = if fighter {
            ([reads.pos_x(enemy), reads.pos_y(enemy)], reads.is_stop(enemy),
                [reads.speed_x(enemy), reads.speed_y(enemy)])
        } else {
            let Some(key) = projectiles.iter().flatten().find(|key| key.id == id) else { continue; };
            let Some(information) = reads.projectile_information(*key) else {
                result = result.merge(IncomingAssessment::WarningOnly { source: Some(id), requires_guard: true });
                continue;
            };
            if !information.hostile_to(team) { continue; }
            (information.position, information.stopped, information.velocity)
        };
        let target_velocity = if stopped { [0.; 2] } else { speed };
        let enemy_air = (fighter && !stopped && reads.situation_kind(enemy)
            == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| reads.air_physics(enemy, false)).flatten();
        use kirby_assist_core::shared::observations::trajectory::Motion;
        let player = Motion { position, velocity, air: own_air };
        let attacker = Motion { position: target, velocity: target_velocity, air: enemy_air };
        let mut active_envelope = envelope;
        if fighter && !stopped {
            if let Some(window) = kirby_assist_core::fighters::auto_counter::observed_active_window(
                reads.fighter_kind(enemy), reads.motion_kind(enemy), reads.motion_frame(enemy), reads.motion_rate(enemy),
            ) {
                active_envelope.forecast = active_envelope.forecast.min(window.remaining);
            }
        }
        // Active geometry may be far from its owner's root (disjoints/articles).
        let mut observed_active = false;
        let observed = if fighter && game::fighter_attack_active(enemy) == Some(false) {
            IncomingAssessment::Clear
        } else { object_has_active_hitbox_threat(
            enemy,
            target_velocity,
            &mut HitboxScan {
                reads,
                own,
                position,
                velocity,
                situation: own_situation,
                envelope: active_envelope,
                geometry_budget: &mut geometry_budget,
                own_z: &mut own_z,
                own_scale: &mut own_scale,
                observed_active: &mut observed_active,
                air: [own_air, enemy_air],
                nearby_warning: kirby_assist_core::policies::autopilot_guard::nearby_contact(
                    player, attacker, active_envelope,
                ).is_some(),
            },
        ) };
        let observed = match observed {
            IncomingAssessment::ObservedGeometry { time, hit, .. } => IncomingAssessment::ObservedGeometry { source: Some(id), time, hit },
            IncomingAssessment::WarningOnly { requires_guard, .. } => IncomingAssessment::WarningOnly { source: Some(id), requires_guard },
            other => other,
        };
        result = result.merge(observed);
        // Do not replace a measured active miss with a root-only startup guess.
        if observed_active {
            continue;
        }
        // check for incoming up-special recovery attacks
        if fighter && !stopped {
            let status = reads.status_kind(enemy);
            if status >= kirby_assist_core::fighters::native_states::status::SPECIAL_HI {
                let previous = if status >= kirby_assist_core::fighters::native_states::status::FINAL {
                    reads.previous_status(enemy, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX)
                } else {
                    0
                };
                // Is a recognized Up-B recovery potentially approaching?
                if kirby_assist_core::policies::autopilot_guard::recovery_warning(
                    reads.fighter_kind(enemy),
                    status,
                    previous,
                    position,
                    velocity,
                    target,
                    target_velocity,
                    envelope,
                ) {
                    result = result.merge(IncomingAssessment::WarningOnly { source: Some(id), requires_guard: true });
                    continue;
                }
            }
        }
        // Startup tables use fighter-kind IDs only. Active geometry takes
        // precedence over a root-only warning, without proving future contact.
        if !fighter || stopped {
            continue;
        }
        if let Some(time) = kirby_assist_core::policies::autopilot_guard::startup_contact(
            player, attacker, reads.fighter_kind(enemy), reads.motion_kind(enemy),
            reads.motion_frame(enemy), reads.motion_rate(enemy), envelope,
        ) {
            result = result.merge(IncomingAssessment::CatalogEstimate {
                source: Some(id), time: Some(time),
            });
        }
    }
    result
}
