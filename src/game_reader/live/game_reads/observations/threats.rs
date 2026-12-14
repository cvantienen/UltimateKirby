//! Incoming attack geometry and threat assessment.
use super::*;
use kirby_assist_core::policies::autopilot_guard::IncomingAssessment;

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

/// Tests whether a target is within the attack scan range based on position, velocity, and envelope.
fn is_within_attack_scan_range(
    position: [f32; 2],
    velocity: [f32; 2],
    target: [f32; 2],
    target_velocity: [f32; 2],
    envelope: kirby_assist_core::policies::autopilot_guard::Envelope,
) -> bool {
    // Early exit if the position or velocity data is not finite.
    if !target
        .iter()
        .chain(target_velocity.iter())
        .all(|value| value.is_finite())
    {
        return false;
    }

    let x_limit = envelope.scan_x.max(envelope.warning_x)
        + (target_velocity[0] - velocity[0]).abs() * envelope.forecast;
    let y_limit = envelope.scan_y.max(envelope.warning_y)
        + (target_velocity[1] - velocity[1]).abs() * envelope.forecast;

    (target[0] - position[0]).abs() <= x_limit && (target[1] - position[1]).abs() <= y_limit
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
    unsafe { game::battle_object_id(enemy) != id || reads.team(enemy) == team }
}

/// Checks one object's active hitboxes, sharing the scan budget and own-depth cache.
/// An exhausted geometry budget conservatively reports a threat.
struct HitboxScan<'a> {
    own: *mut game::Object,
    position: [f32; 2],
    velocity: [f32; 2],
    situation: i32,
    envelope: kirby_assist_core::policies::autopilot_guard::Envelope,
    geometry_budget: &'a mut usize,
    own_z: &'a mut Option<f32>,
    own_scale: &'a mut Option<f32>,
    nearby_warning: bool,
    observed_active: &'a mut bool,
}

/// # Safety
/// `own` and `enemy` must point to live game objects with native APIs available.
unsafe fn object_has_active_hitbox_threat(
    enemy: *mut game::Object,
    target_velocity: [f32; 2],
    scan: &mut HitboxScan<'_>,
) -> IncomingAssessment {
    let mut scale = None;
    let mut result = IncomingAssessment::Clear;
    let warning = |requires_guard| IncomingAssessment::WarningOnly { source: None, requires_guard };
    for slot in 0..8 {
        if !game::attack_active(enemy, slot, false) {
            continue;
        }
        *scan.observed_active = true;
        if *scan.geometry_budget == 0 {
            return warning(scan.nearby_warning);
        }
        *scan.geometry_budget -= 1;
        let Some(data) = game::copied_attack_geometry(enemy, slot, false) else {
            result = warning(scan.nearby_warning);
            if result.requires_guard() { return result; }
            continue;
        };
        let Some(mask) = super::super::hitboxes::situation_mask(scan.situation) else {
            return warning(scan.nearby_warning);
        };
        if data.situation & mask == 0 {
            if matches!(result, IncomingAssessment::Clear) {
                result = IncomingAssessment::ObservedGeometry { source: None, time: None, hit: false };
            }
            continue;
        }
        let own_scale = *scan.own_scale.get_or_insert_with(|| game::scale(scan.own));
        let Some(envelope) = scan.envelope.scaled_body(own_scale) else {
            return warning(true);
        };
        let scale = *scale.get_or_insert_with(|| game::scale(enemy));
        let Some(hitbox) = super::super::hitboxes::world_geometry(enemy, data, scale, target_velocity)
        else {
            result = warning(scan.nearby_warning);
            if result.requires_guard() { return result; }
            continue;
        };
        let z = *scan.own_z.get_or_insert_with(|| game::pos_z(scan.own));
        if !z.is_finite() || !scan.position.iter().chain(scan.velocity.iter()).all(|v| v.is_finite()) {
            return warning(true);
        }
        if let Some(contact) = kirby_assist_core::policies::autopilot_guard::active_hitbox_contact(
            [scan.position[0], scan.position[1], z], scan.velocity, hitbox, envelope,
        ) {
            return IncomingAssessment::ObservedGeometry { source: None, time: Some(contact.in_frames), hit: true };
        }
        if matches!(result, IncomingAssessment::Clear) {
            result = IncomingAssessment::ObservedGeometry { source: None, time: None, hit: false };
        }
    }
    result
}

/// L shield defense uses the cached roster and bounded remembered weapon/item sources.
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

/// Copied evidence shares the same demand-driven scan as the boolean guard facade.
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
    let velocity = if reads.is_stop(own) {
        [0.; 2]
    } else {
        velocity
    };
    let mut geometry_budget = ATTACK_GEOMETRY_SCAN_BUDGET;
    let mut own_z = None;
    let mut own_scale = None;

    let mut result = IncomingAssessment::Clear;
    // Iterate over all potential attack sources.
    for id in roster
        .into_iter()
        .chain(super::super::attack_sources::sources())
        .flatten()
    {
        if unsafe { should_skip_attack_source_id(id, own_id) } {
            continue;
        }
        let enemy = game::module_accessor(id);
        if unsafe { should_skip_attack_source(reads, enemy, id, team) } {
            continue;
        }
        // Skip targets that are outside the attack scan range.
        let target = [reads.pos_x(enemy), reads.pos_y(enemy)];
        let stopped = reads.is_stop(enemy);
        let target_velocity = if stopped {
            [0.; 2]
        } else {
            [reads.speed_x(enemy), reads.speed_y(enemy)]
        };
        let mut active_envelope = envelope;
        if id >> 28 == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER && !stopped {
            if let Some(remaining) = kirby_assist_core::fighters::auto_counter::active_remaining(
                reads.fighter_kind(enemy), reads.motion_kind(enemy), reads.motion_frame(enemy), reads.motion_rate(enemy),
            ) {
                active_envelope.forecast = active_envelope.forecast.min(remaining);
            }
        }
        // Active geometry may be far from its owner's root (disjoints/articles).
        let mut observed_active = false;
        let observed = object_has_active_hitbox_threat(
            enemy,
            target_velocity,
            &mut HitboxScan {
                own,
                position,
                velocity,
                situation: reads.situation_kind(own),
                envelope: active_envelope,
                geometry_budget: &mut geometry_budget,
                own_z: &mut own_z,
                own_scale: &mut own_scale,
                observed_active: &mut observed_active,
                nearby_warning: kirby_assist_core::policies::autopilot_guard::approaching_active_attack_with(
                    position, velocity, target, target_velocity, active_envelope,
                ),
            },
        );
        let observed = match observed {
            IncomingAssessment::ObservedGeometry { time, hit, .. } => IncomingAssessment::ObservedGeometry { source: Some(id), time, hit },
            IncomingAssessment::WarningOnly { requires_guard, .. } => IncomingAssessment::WarningOnly { source: Some(id), requires_guard },
            other => other,
        };
        if observed.requires_guard() { return observed; }
        // Do not replace a measured active miss with a root-only startup guess.
        if observed_active {
            if matches!(result, IncomingAssessment::Clear) { result = observed; }
            continue;
        }
        // Root cutoffs apply only to estimated startup/recovery warnings.
        if !is_within_attack_scan_range(position, velocity, target, target_velocity, envelope) {
            continue;
        }
        // Will the opponent’s root position enter the warning rectangle soon?
        let near = kirby_assist_core::policies::autopilot_guard::approaching_active_attack_with(
            position,
            velocity,
            target,
            target_velocity,
            envelope,
        );
        // check for incoming up-special recovery attacks
        let fighter = id >> 28 == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER;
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
                    return IncomingAssessment::WarningOnly { source: Some(id), requires_guard: true };
                }
            }
        }
        // Startup tables use fighter-kind IDs only. Active geometry takes
        // precedence over a root-only warning, without proving future contact.
        if !near
            || !fighter
            || stopped
        {
            continue;
        }
        // Check for imminent attacks from nearby opponents.
        // determine if the opponent is about to perform an imminent
        // attack based on their motion and envelope.
        let kind = reads.fighter_kind(enemy);
        let motion = reads.motion_kind(enemy);
        let frame = reads.motion_frame(enemy);
        let rate = reads.motion_rate(enemy);
        // Catalog startup warning only; no future hitbox shape is observed.
        let imminent = kirby_assist_core::policies::autopilot_guard::referenced_attack_approaches(
            position, velocity, target, target_velocity,
            kind, motion, frame, rate, envelope,
        );
        if imminent {
            return IncomingAssessment::CatalogEstimate { source: Some(id), time: None };
        }
        if near && reads.status_kind(enemy) == kirby_assist_core::fighters::native_states::status::SPECIAL_S {
            return IncomingAssessment::WarningOnly { source: Some(id), requires_guard: true };
        }
    }
    result
}
