//! Read-only bounded live-hit scans for held defense and configured counters.
//! Melee uses estimated contact geometry, not fighter-root distance. Projectile
//! contact admits universal defense; configured counters also use validated
//! incoming projectile contact. Counter fighter admission remains separate from
//! the shared contact solver: universal defense is not Lucina-only.
use crate::game_reader as game;
use kirby_assist_core::fighters::auto_counter as policy;
use kirby_assist_core::fighters::auto_counter::Config;
use kirby_assist_core::fighters::auto_counter::Context;
use kirby_assist_core::fighters::auto_counter::Threat;
use kirby_assist_core::shared::timing::AnimationSample;

/// # Safety
/// `enemy` must be a live fighter, weapon or item with valid native attack geometry.
unsafe fn active_threat(
    enemy: *mut game::Object,
    situation: i32,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    enemy_velocity: [f32; 2],
    config: Config,
    remaining: f32,
    budget: &mut usize,
    exhausted: &mut bool,
    air: Option<kirby_assist_core::shared::observations::gameplay::AirPhysics>,
) -> Option<f32> {
    let mut scale = None;
    let mut earliest: Option<f32> = None;
    for slot in 0..8 {
        if !game::attack_active(enemy, slot, false) {
            continue;
        }
        if *budget == 0 {
            *exhausted = true;
            break;
        }
        *budget -= 1;
        let data = game::attack_geometry(enemy, slot, false);
        if data.is_null() || !data.is_aligned() {
            *exhausted = true;
            continue;
        }
        let data = game::copy_attack_geometry(data);
        let mask = super::hitboxes::situation_mask(situation)?;
        if !data.power.is_finite() {
            *exhausted = true;
            continue;
        }
        if data.situation & mask == 0 || data.power <= 0.0 {
            continue;
        }
        // Hostile source identity and damaging geometry establish an incoming
        // attack. Do not gate specials on the unverified native `direct` byte.
        let scale = *scale.get_or_insert_with(|| game::scale(enemy));
        let Some(hitbox) = super::hitboxes::world_geometry(enemy, data, scale, enemy_velocity)
        else {
            *exhausted = true;
            continue;
        };
        if let Some(contact) =
            policy::incoming_contact(config, origin, own_velocity, hitbox, remaining, air)
        {
            earliest = Some(earliest.map_or(contact, |old| old.min(contact)));
        }
    }
    earliest
}

/// Copy opponent motion identities independently of hitboxes and our readiness.
/// # Safety
/// Native accessors must remain valid during this observation.
pub(super) unsafe fn attacker_poses(
    reads: &super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
) -> [Option<(u32, i32, u64, f32)>; 16] {
    let mut poses = [None; 16];
    let team = reads.team(own);
    for (slot, id) in reads.roster().into_iter().flatten().flatten().enumerate() {
        if slot >= poses.len() {
            break;
        }
        if id == own_id
            || id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
            || !game::is_active(id)
        {
            continue;
        }
        let enemy = game::module_accessor(id);
        if !game::object_pointer_aligned(enemy) || game::battle_object_id(enemy) != id || reads.team(enemy) == team {
            continue;
        }
        let pose = (id, reads.status_kind(enemy), reads.motion_kind(enemy), reads.motion_frame(enemy));
        if pose.2 != 0 && pose.3.is_finite() && pose.3 >= 0. {
            poses[slot] = Some(pose);
        }
    }
    poses
}

/// # Safety
/// Native accessors must be valid for the duration of these synchronous reads.
pub(super) unsafe fn observe(
    reads: &super::frame::FrameReads,
    own: *mut game::Object,
    own_id: u32,
    kind: i32,
    config: Option<Config>,
    allowed: bool,
) -> Option<(Config, Context, Option<Threat>)> {
    let config = config.filter(|_| allowed && policy::supports(kind))?;
    let status = reads.status_kind(own);
    let situation = reads.situation_kind(own);
    let recovery_input = kirby_assist_core::fighters::native_states::airborne_damage_input(
        status, situation,
        (situation == kirby_assist_core::fighters::native_states::situation::AIR
            && (kirby_assist_core::fighters::native_states::status::DAMAGE_AIR
                ..=kirby_assist_core::fighters::native_states::status::DAMAGE_FALL).contains(&status))
        .then(|| game::work_float(own,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME)));
    if !(policy::input_ready(status, situation, recovery_input)
        || status == kirby_assist_core::fighters::native_states::status::SPECIAL_LW)
        || !recovery_input
            && kirby_assist_core::fighters::native_states::fighter_sequence_interrupted(kind, status)
        || reads.capture_link(own)
    {
        return None;
    }
    let stopped = reads.is_stop(own);
    let can_special = !stopped
        && status != kirby_assist_core::fighters::native_states::status::SPECIAL_LW
        && (recovery_input || policy::can_request(
            status,
            situation,
            game::transition_enabled(
                own,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_SPECIAL_LW,
            ),
        ));
    let context = Context {
        kind,
        situation,
        recovery_input,
        can_special,
        stopped,
        animation: AnimationSample {
            object: own_id,
            status,
            kind: reads.motion_kind(own),
            frame: reads.motion_frame(own),
            auxiliary: 0.0,
        },
    };
    if !can_special {
        return Some((config, context, None));
    }
    let Some(geometry_config) = kirby_assist_core::policies::defense_response::scaled_body(config, game::scale(own)) else {
        return Some((config, context, None));
    };
    let origin = [reads.pos_x(own), reads.pos_y(own), game::pos_z(own)];
    let own_velocity = [reads.speed_x(own), reads.speed_y(own)];
    if !origin
        .iter()
        .chain(own_velocity.iter())
        .all(|v| v.is_finite())
    {
        return Some((config, context, None));
    }
    let air = (situation == kirby_assist_core::fighters::native_states::situation::AIR)
        .then(|| super::observations::native_air_physics(own))
        .flatten();
    let team = reads.team(own);
    let mut best: Option<Threat> = None;
    // Bound expensive transforms/contact solves even in crowded multihit scenes.
    let mut geometry_budget = 64;
    let mut exhausted = false;
    let roster = reads
        .roster()
        .unwrap_or([None; kirby_assist_core::shared::observations::battle_objects::FIGHTER_CAPACITY]);
    let distance = |id: Option<u32>| -> f32 {
        let Some(id) = id.filter(|id| *id != own_id && game::is_active(*id)) else {
            return f32::INFINITY;
        };
        let object = game::module_accessor(id);
        if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
            return f32::INFINITY;
        }
        let dx = reads.pos_x(object) - origin[0];
        let dy = reads.pos_y(object) - origin[1];
        let distance = dx * dx + dy * dy;
        if distance.is_finite() { distance } else { f32::INFINITY }
    };
    let mut ranked = roster.map(|id| (distance(id), id));
    ranked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    for id in ranked.into_iter().filter_map(|(_, id)| id) {
        if id == own_id
            || id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
            || !game::is_active(id)
        {
            continue;
        }
        let enemy = game::module_accessor(id);
        if !game::object_pointer_aligned(enemy) || game::battle_object_id(enemy) != id {
            exhausted = true;
            continue;
        }
        if reads.team(enemy) == team {
            continue;
        }
        let enemy_motion = reads.motion_kind(enemy);
        let enemy_status = reads.status_kind(enemy);
        let enemy_frame = reads.motion_frame(enemy);
        let stopped = reads.is_stop(enemy);
        let velocity = if stopped {
            [0.; 2]
        } else {
            [reads.speed_x(enemy), reads.speed_y(enemy)]
        };
        let remaining = policy::active_remaining(
            reads.fighter_kind(enemy),
            enemy_motion,
            enemy_frame,
            reads.motion_rate(enemy),
        );
        let attack = active_threat(
            enemy,
            situation,
            origin,
            own_velocity,
            velocity,
            geometry_config,
            if stopped { config.horizon() } else { policy::forecast_horizon(config, remaining) },
            &mut geometry_budget,
            &mut exhausted,
            air,
        );
        let attack = attack.map(|in_frames| Threat {
            id,
            motion: enemy_motion,
            status: enemy_status,
            frame: enemy_frame,
            in_frames,
        }).or_else(|| {
            // Frozen animation cannot advance toward a catalog startup. Active
            // geometry remains observable, including our motion into a frozen hit.
            if stopped || (0..8).any(|slot| game::attack_active(enemy, slot, false)) {
                return None;
            }
            policy::predicted_attack(geometry_config, origin, own_velocity,
                [reads.pos_x(enemy), reads.pos_y(enemy), game::pos_z(enemy)], velocity,
                reads.fighter_kind(enemy), id, enemy_motion, enemy_status, enemy_frame,
                reads.motion_rate(enemy))
        });
        if let Some(threat) = attack {
            best = policy::prefer_incoming(config, best, threat);
        }
    }
    // Counter admission depends on incoming hostile geometry, not owner distance.
    for source in super::attack_sources::projectiles().into_iter().flatten() {
        if !matches!(
            source.id >> 28,
            kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_WEAPON
                | kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_ITEM
        ) {
            continue;
        }
        if !game::is_active(source.id) {
            super::attack_sources::forget(source.id);
            continue;
        }
        let projectile = game::module_accessor(source.id);
        if !game::object_pointer_aligned(projectile) || game::battle_object_id(projectile) != source.id {
            exhausted = true;
            continue;
        }
        if reads.team(projectile) == team {
            continue;
        }
        if !kirby_assist_core::shared::observations::battle_objects::is_projectile(
            source.id,
            reads.fighter_kind(projectile),
            reads.status_kind(projectile),
        ) {
            continue;
        }
        let stopped = reads.is_stop(projectile);
        let velocity = if stopped {
            [0.; 2]
        } else {
            [reads.speed_x(projectile), reads.speed_y(projectile)]
        };
        if let Some(contact) = active_threat(
            projectile,
            situation,
            origin,
            own_velocity,
            velocity,
            geometry_config,
            config.horizon(),
            &mut geometry_budget,
            &mut exhausted,
            air,
        ) {
            best = policy::prefer_incoming(config, best, policy::projectile_threat(source, contact));
        }
    }
    // An unreadable unrelated source must not veto a known incoming contact.
    Some((config, context, best))
}
