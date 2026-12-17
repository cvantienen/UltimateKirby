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

#[derive(Default)]
struct AttackScan {
    active: bool,
    contact: Option<f32>,
}

/// # Safety
/// `enemy` must be a live fighter, weapon or item with valid native attack geometry.
unsafe fn active_threat(
    reads: &super::frame::FrameReads,
    enemy: *mut game::Object,
    situation: i32,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    enemy_velocity: [f32; 2],
    config: Config,
    remaining: f32,
    budget: &mut usize,
    air: [Option<kirby_assist_core::shared::observations::gameplay::AirPhysics>; 2],
) -> AttackScan {
    let mut scan = AttackScan::default();
    let Some(mask) = super::hitboxes::situation_mask(situation) else {
        return scan;
    };
    let mut scale = None;
    for slot in 0..8 {
        if !game::attack_active(enemy, slot, false) {
            continue;
        }
        scan.active = true;
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let Some(data) = game::copied_attack_geometry(enemy, slot, false) else {
            continue;
        };
        if !data.power.is_finite() {
            continue;
        }
        if data.situation & mask == 0 || data.power <= 0.0 {
            continue;
        }
        // Hostile source identity and damaging geometry establish an incoming
        // attack. Do not gate specials on the unverified native `direct` byte.
        let scale = *scale.get_or_insert_with(|| reads.scale(enemy));
        let Some(hitbox) = super::hitboxes::world_geometry(enemy, data, scale, enemy_velocity)
        else {
            continue;
        };
        if let Some(contact) =
            policy::incoming_contact_with_air(config, origin, own_velocity, hitbox, remaining, air)
        {
            scan.contact = Some(scan.contact.map_or(contact, |old| old.min(contact)));
        }
    }
    scan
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
    for (slot, id) in poses.iter_mut().zip(reads.roster().into_iter().flatten().flatten()) {
        let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
            continue;
        };
        let pose = (id, reads.status_kind(enemy), reads.motion_kind(enemy), reads.motion_frame(enemy));
        if pose.2 != 0 && pose.3.is_finite() && pose.3 >= 0. {
            *slot = Some(pose);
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
    let Some(geometry_config) = kirby_assist_core::policies::defense_response::scaled_body(config, reads.scale(own)) else {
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
        .then(|| reads.air_physics(own, false))
        .flatten();
    let team = reads.team(own);
    let mut best: Option<Threat> = None;
    let mut estimated: Option<Threat> = None;
    // Bound expensive transforms/contact solves even in crowded multihit scenes.
    let mut geometry_budget = 64;
    let roster = reads
        .roster()
        .unwrap_or([None; kirby_assist_core::shared::observations::battle_objects::FIGHTER_CAPACITY]);
    let mut ranked = roster.map(|id| id.map(|id| (0., id)));
    // A duel fits in the geometry budget without reading either fighter's root
    // for admission. In crowded fights, read likely contacts early enough to
    // inspect their slots before reaching the cap.
    if roster.iter().flatten().count() > 8 {
        ranked = roster.map(|id| {
            let id = id?;
            let enemy = reads.hostile_fighter(id, own_id, team)?;
            let distance = kirby_assist_core::shared::observations::battle_objects::distance_squared(
                [origin[0], origin[1]], [reads.pos_x(enemy), reads.pos_y(enemy)],
            );
            Some((if distance.is_finite() { distance } else { f32::INFINITY }, id))
        });
        ranked.sort_unstable_by(|a, b| {
            let (a_distance, a_id) = a.unwrap_or((f32::INFINITY, u32::MAX));
            let (b_distance, b_id) = b.unwrap_or((f32::INFINITY, u32::MAX));
            a_distance.total_cmp(&b_distance).then_with(|| a_id.cmp(&b_id))
        });
    }
    for (_, id) in ranked.into_iter().flatten() {
        let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
            continue;
        };
        let enemy_motion = reads.motion_kind(enemy);
        let enemy_status = reads.status_kind(enemy);
        let enemy_frame = reads.motion_frame(enemy);
        let stopped = reads.is_stop(enemy);
        let enemy_air = (!stopped && reads.situation_kind(enemy)
            == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| reads.air_physics(enemy, false)).flatten();
        let velocity = if stopped {
            [0.; 2]
        } else {
            [reads.speed_x(enemy), reads.speed_y(enemy)]
        };
        let horizon = policy::observed_melee_horizon(
            config,
            reads.fighter_kind(enemy),
            enemy_motion,
            enemy_frame,
            reads.motion_rate(enemy),
            stopped,
        );
        let scan = if game::fighter_attack_active(enemy) == Some(false) {
            AttackScan::default()
        } else { active_threat(
            reads,
            enemy,
            situation,
            origin,
            own_velocity,
            velocity,
            geometry_config,
            horizon,
            &mut geometry_budget,
            [air, enemy_air],
        ) };
        if let Some(in_frames) = scan.contact {
            let attack = Threat { id, motion: enemy_motion, status: enemy_status, frame: enemy_frame, in_frames };
            best = policy::prefer_incoming(config, best, attack);
        } else if !stopped && !scan.active {
            // Keep startup estimates available only if no live capsule threatens.
            if let Some(attack) = policy::predicted_attack_with_air(geometry_config, origin, own_velocity,
                [reads.pos_x(enemy), reads.pos_y(enemy), game::pos_z(enemy)], velocity,
                reads.fighter_kind(enemy), id, enemy_motion, enemy_status, enemy_frame,
                reads.motion_rate(enemy), [air, enemy_air]) {
                estimated = policy::prefer_incoming(config, estimated, attack);
            }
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
            continue;
        }
        if !reads.hostile_to(projectile, team) {
            continue;
        }
        if !super::hitboxes::projectile_source(reads, projectile, source.id) {
            continue;
        }
        let stopped = reads.is_stop(projectile);
        let velocity = if stopped {
            [0.; 2]
        } else {
            [reads.speed_x(projectile), reads.speed_y(projectile)]
        };
        if let Some(contact) = active_threat(
            reads,
            projectile,
            situation,
            origin,
            own_velocity,
            velocity,
            geometry_config,
            config.horizon(),
            &mut geometry_budget,
            [air, None],
        ).contact {
            best = policy::prefer_incoming(config, best, policy::projectile_threat(source, contact));
        }
    }
    // An unreadable unrelated source must not veto a known incoming contact.
    Some((config, context, best.or(estimated)))
}
