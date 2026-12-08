//! Scoped read-only adapter. Reuses the existing bounded ATTACK-source ring;
//! no roster enumeration, heap allocation, native writes or cross-frame pointers.
//! Technical: Adapts the core projectile-reflection policy to copied native
//! observations and bounded attack geometry reads.
//! Plain English: This module checks nearby projectiles and prepares a reflection
//! response without changing game state.
use crate::game_ffi as game;
use kirby_assist_core::fighters::game_and_watch as policy;
use kirby_assist_core::fighters::game_and_watch::Config;
use kirby_assist_core::fighters::game_and_watch::Context;
use kirby_assist_core::fighters::game_and_watch::Threat;
use kirby_assist_core::shared::timing::AnimationSample;
/// Builds a copied projectile-reflection context from live observations
/// and bounded active-hitbox geometry.
/// # Safety
/// Native object pointers must remain valid for each read; the function retains none.
pub(super) unsafe fn observe(
    reads: &super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    kind: i32,
    config: Option<Config>,
    tracked: Option<policy::ProjectileKey>,
    allowed: bool,
) -> Option<(Config, Context, Option<Threat>)> {
    let config = config.filter(|_| allowed && policy::supports(kind))?;
    let sources = super::attack_sources::projectiles();
    if tracked.is_none() && sources.iter().all(Option::is_none) {
        return None;
    }
    let active = tracked.is_some();
    let status = reads.status_kind(own);
    let situation = reads.situation_kind(own);
    let recovery_input = kirby_assist_core::fighters::native_states::airborne_damage_input(
        status,
        situation,
        (situation == kirby_assist_core::fighters::native_states::situation::AIR
            && (kirby_assist_core::fighters::native_states::status::DAMAGE_AIR
                ..=kirby_assist_core::fighters::native_states::status::DAMAGE_FALL).contains(&status))
        .then(|| game::work_float(own,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME)),
    );
    if !(policy::input_ready(status, situation, recovery_input) || active && policy::bucket(status))
    {
        return None;
    }
    if reads.capture_link(own) {
        return None;
    }
    // Verified FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE.
    // Full bucket would be Oil Panic's attack, never automatic projectile defense.
    let gauge = game::work_float(
        own,
        kirby_assist_core::fighters::native_states::work_ids::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE,
    );
    if !gauge.is_finite() || !(0.0..3.0).contains(&gauge) {
        return None;
    }
    let stopped = reads.is_stop(own);
    // Shield stays excluded by movable. Ground movement can accept manual
    // Down+B even when CONT_SPECIAL_LW has not yet become enabled.
    let can_special = !stopped
        && policy::input_ready(status, situation, recovery_input)
        && (recovery_input || reads.transition_enabled(
            own,
            kirby_assist_core::fighters::native_states::transition_terms::CONT_SPECIAL_LW,
        ) || kirby_assist_core::fighters::native_states::moving_down_special_input(status, situation)
            || situation == kirby_assist_core::fighters::native_states::situation::AIR
                && kirby_assist_core::fighters::native_states::jump_or_fall(status));
    if !active && !can_special {
        return None;
    }
    let facing = reads.facing(own);
    let mut context = Context {
        kind,
        situation,
        facing,
        can_special,
        gauge,
        stopped,
        animation: AnimationSample {
            object: own_id,
            status,
            kind: reads.motion_kind(own),
            frame: reads.motion_frame(own),
            auxiliary: 0.,
        },
    };
    if stopped {
        return Some((config, context, None));
    }
    if sources.iter().all(Option::is_none) {
        return Some((config, context, None));
    }
    if !(0.99..=1.01).contains(&game::scale(own)) {
        return None;
    }
    let origin = [reads.pos_x(own), reads.pos_y(own), game::pos_z(own)];
    let velocity = [reads.speed_x(own), reads.speed_y(own)];
    if !origin
        .iter()
        .chain(velocity.iter())
        .chain([&facing])
        .all(|v| v.is_finite())
    {
        return None;
    }
    let team = reads.team(own);
    let mut best: Option<Threat> = None;
    let mut geometry_reads = 0;
    let mut scan_incomplete = false;
    'sources: for source in sources.into_iter().flatten() {
        let id = source.id;
        // `attack_sources` admits only weapon and item IDs, so each snapshot
        // already satisfies the tracker category invariant.
        if id == own_id {
            continue;
        }
        if tracked.is_some_and(|key| key.id == id && key != source) {
            continue;
        }
        if !game::is_active(id) {
            super::attack_sources::forget(id);
            continue;
        }
        let object = game::module_accessor(id);
        if object.is_null() || game::battle_object_id(object) != id {
            scan_incomplete = true;
            continue;
        }
        if reads.team(object) == team || reads.is_stop(object) {
            continue;
        }
        let speed = [reads.speed_x(object), reads.speed_y(object)];
        if !speed.iter().all(|v| v.is_finite()) {
            scan_incomplete = true;
            continue;
        }
        if id >> 28 == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_WEAPON {
            // Only consider weapons that are projectiles.
            let source_kind = reads.fighter_kind(object);
            // Determine the status of the source based on its kind.
            // Pikmin have a special status that needs to be checked to determine if they are projectiles.
            let source_status =
                if source_kind == kirby_assist_core::shared::observations::battle_objects::WEAPON_KIND_PIKMIN_PIKMIN {
                    reads.status_kind(object)
                } else {
                    // For non-Pikmin weapons, the source status is set to 0.
                    // Non-Pikmin weapons do not have a special status for projectile determination.
                    // Using 0 is appropriate because the special status is only relevant for Pikmin weapons.
                    0
                };
            if !kirby_assist_core::shared::observations::battle_objects::is_projectile(id, source_kind, source_status) {
                continue;
            }
        }
        let mut scale = None;
        for slot in 0..8 {
            if !game::attack_active(object, slot, false) {
                continue;
            }
            // Bound expensive native geometry even with many overlapping articles.
            if geometry_reads >= 16 {
                scan_incomplete = true;
                break 'sources;
            }
            geometry_reads += 1;
            let data = game::attack_geometry(object, slot, false);
            if data.is_null() || !data.is_aligned() {
                scan_incomplete = true;
                continue;
            }
            let data = data.read();
            kirby_assist_core::shared::observations::diagnostics::record(
                None,
                kirby_assist_core::shared::observations::diagnostics::Key::AttackPower(slot),
                kirby_assist_core::shared::observations::observation::Fact::Float(data.power),
            );
            kirby_assist_core::shared::observations::diagnostics::record(
                None,
                kirby_assist_core::shared::observations::diagnostics::Key::AttackAngle(slot),
                kirby_assist_core::shared::observations::observation::Fact::Int(data.angle),
            );
            let Some(mask) = super::hitboxes::situation_mask(situation) else {
                continue;
            };
            if data.direct > 1 || data.reflectable > 1 || data.absorbable > 1 {
                scan_incomplete = true;
                continue;
            }
            if data.direct != 0
                || data.reflectable != 1 && data.absorbable != 1
                || data.situation & mask == 0
            {
                continue;
            }
            let scale = *scale.get_or_insert_with(|| game::scale(object));
            let Some(hitbox) = super::hitboxes::world_geometry(object, data, scale, speed) else {
                scan_incomplete = true;
                continue;
            };
            let candidate = policy::predict(
                config,
                origin,
                velocity,
                facing,
                id,
                hitbox,
                data.reflectable == 1,
                data.absorbable == 1,
            );
            if let Some(mut threat) = candidate {
                threat.generation = source.generation;
                if tracked.is_none_or(|key| key == source)
                    && best.is_none_or(|old| threat.in_frames < old.in_frames)
                {
                    best = Some(threat);
                }
            }
        }
    }
    if scan_incomplete {
        best = None;
    }
    // Projectile progress also advances bounded delivery/hold accounting when
    // the player's idle pose has a frozen native animation frame.
    context.animation.auxiliary = best.map_or(0., |threat| threat.in_frames);
    Some((config, context, best))
}
