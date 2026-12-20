//! Read-only counter and reflection adapters over shared bounded attack geometry.
use super::{attack_sources, frame, hitboxes};

/// Both defenses require the same observed airborne damage countdown.
unsafe fn recovery_input(own: *mut crate::game_reader::Object, status: i32, situation: i32) -> bool {
    use kirby_assist_core::fighters::native_states::{airborne_damage, airborne_damage_input, work_ids};
    let remaining = airborne_damage(status, situation).then(|| {
        crate::game_reader::work_float(own, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME)
    });
    airborne_damage_input(status, situation, remaining)
}

pub(super) mod counter {
    //! Read-only bounded live-hit scans for held defense and configured counters.
    //! Prefer live hitboxes. Startup predictions also require a measured defender,
    //! a known attack window and projected directional reach.
    use crate::game_reader as game;
    use kirby_assist_core::policies::counter as policy;
    use kirby_assist_core::policies::counter::Config;
    use kirby_assist_core::policies::counter::Context;
    use kirby_assist_core::policies::counter::Threat;
    use kirby_assist_core::shared::timing::AnimationSample;

    /// # Safety
    /// `enemy` must be a live fighter, weapon or item with valid native attack geometry.
    unsafe fn active_threat(
        reads: &super::frame::FrameReads,
        own: *mut game::Object,
        enemy: *mut game::Object,
        situation: i32,
        origin: [f32; 3],
        own_velocity: [f32; 2],
        enemy_velocity: [f32; 2],
        config: Config,
        remaining: f32,
        budget: &mut usize,
        air: [Option<kirby_assist_core::shared::observations::gameplay::AirPhysics>; 2],
    ) -> Option<f32> {
        let mut earliest: Option<f32> = None;
        let mut attacks = super::hitboxes::AttackScan::new(enemy);
        while let Some(slot) = attacks.next_damage(reads, situation, enemy_velocity, budget) {
            let super::hitboxes::DamageSlot::Hitbox(hitbox) = slot else { continue; };
            let bounds = reads.body(own, true).resolve(origin,
                [config.half_width, config.height, config.half_depth])?;
            let mut body = config;
            [body.half_width, body.height, body.half_depth] = bounds.dimensions;
            if let Some(contact) =
                policy::incoming_contact_with_air(body, bounds.origin, own_velocity, hitbox, remaining, air)
            {
                earliest = Some(earliest.map_or(contact, |old| old.min(contact)));
            }
        }
        earliest
    }

    pub(in super::super) type AttackerPoses = [Option<(u32, i32, u64, f32)>; 16];

    unsafe fn attacker_pose(
        reads: &super::frame::FrameReads, enemy: *mut game::Object, id: u32,
    ) -> Option<(u32, i32, u64, f32)> {
        let motion = reads.motion_kind(enemy);
        let frame = reads.motion_frame(enemy);
        (motion != 0 && frame.is_finite() && frame >= 0.)
            .then(|| (id, reads.status_kind(enemy), motion, frame))
    }

    /// Keep tracking rewinds even when our special cannot start.
    /// # Safety
    /// Native accessors must remain valid during this observation.
    pub(in super::super) unsafe fn attacker_poses(
        reads: &super::frame::FrameReads,
        own: *mut game::Object,
        own_id: u32,
    ) -> AttackerPoses {
        let mut poses = [None; 16];
        let team = reads.team(own);
        for (slot, id) in poses.iter_mut().zip(reads.roster().into_iter().flatten().flatten()) {
            let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
                continue;
            };
            *slot = attacker_pose(reads, enemy, id);
        }
        poses
    }

    #[cfg(test)]
    /// # Safety
    /// Native accessors must be valid for the duration of these synchronous reads.
    pub(in super::super) unsafe fn observe(
        reads: &super::frame::FrameReads,
        own: *mut game::Object,
        own_id: u32,
        kind: i32,
        config: Option<Config>,
        allowed: bool,
    ) -> Option<(Config, Context, Option<Threat>)> {
        observe_tracked(reads, own, own_id, kind, config, allowed, &mut [None; 16])
    }

    /// # Safety
    /// Native accessors must be valid for the duration of these synchronous reads.
    pub(in super::super) unsafe fn observe_tracked(
        reads: &super::frame::FrameReads,
        own: *mut game::Object,
        own_id: u32,
        kind: i32,
        config: Option<Config>,
        allowed: bool,
        poses: &mut AttackerPoses,
    ) -> Option<(Config, Context, Option<Threat>)> {
        let config = config.filter(|_| allowed && kirby_assist_core::fighters::lucina::supports(kind))?;
        let status = reads.status_kind(own);
        let situation = reads.situation_kind(own);
        let recovery_input = super::recovery_input(own, status, situation);
        if !(kirby_assist_core::fighters::lucina::input_ready(status, situation, recovery_input)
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
            && (recovery_input || kirby_assist_core::fighters::lucina::can_request(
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
        let geometry = can_special.then(|| {
            kirby_assist_core::policies::defense_response::scaled_body(config, reads.scale(own))
        }).flatten();
        let Some(geometry_config) = geometry else {
            *poses = attacker_poses(reads, own, own_id);
            return Some((config, context, None));
        };
        let origin = [reads.pos_x(own), reads.pos_y(own), game::pos_z(own)];
        let own_velocity = [reads.speed_x(own), reads.speed_y(own)];
        if !origin.iter().chain(own_velocity.iter()).all(|v| v.is_finite()) {
            *poses = attacker_poses(reads, own, own_id);
            return Some((config, context, None));
        }
        let air = (situation == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| reads.air_physics(own, false))
            .flatten();
        let team = reads.team(own);
        let mut best: Option<Threat> = None;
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
        for (slot, (_, id)) in poses.iter_mut().zip(ranked.into_iter().flatten()) {
            let Some(enemy) = reads.hostile_fighter(id, own_id, team) else {
                continue;
            };
            *slot = attacker_pose(reads, enemy, id);
            let Some((_, enemy_status, enemy_motion, enemy_frame)) = *slot else { continue; };
            let active = game::fighter_attack_active(enemy);
            let stopped = reads.is_stop(enemy);
            if active == Some(false) && (stopped || !policy::melee_status(enemy_status)) {
                continue;
            }
            let enemy_air = (!stopped && reads.situation_kind(enemy)
                == kirby_assist_core::fighters::native_states::situation::AIR)
                .then(|| reads.air_physics(enemy, false)).flatten();
            let velocity = if stopped {
                [0.; 2]
            } else {
                [reads.speed_x(enemy), reads.speed_y(enemy)]
            };
            if active == Some(false) {
                use kirby_assist_core::policies::autopilot_guard::Strike;
                use kirby_assist_core::shared::observations::{projectile_geometry::Body, trajectory::Motion};
                let Body::Measured(body) = reads.body(own, true) else { continue; };
                let player = Motion { position: [body.origin[0], body.origin[1]], velocity: own_velocity, air };
                let x = match reads.body(enemy, false) {
                    Body::Measured(bounds) => bounds.origin[0],
                    Body::Unsupported => reads.pos_x(enemy),
                    Body::Unknown | Body::Inactive => continue,
                };
                let movement = Motion { position: [x, reads.pos_y(enemy)], velocity, air: enemy_air };
                let kind = reads.fighter_kind(enemy);
                let strike = Strike {
                    kind, status: enemy_status, motion: enemy_motion, frame: enemy_frame,
                    rate: reads.motion_rate(enemy), facing: reads.facing(enemy),
                    scale: reads.scale(enemy), z: game::pos_z(enemy), movement,
                };
                if let Some(time) = strike.contact(player, body, config.horizon()) {
                    best = policy::prefer_incoming(config, best, Threat {
                        id, motion: enemy_motion, status: enemy_status, frame: enemy_frame, in_frames: time,
                    });
                }
                continue;
            }
            let horizon = policy::observed_melee_horizon(
                config,
                reads.fighter_kind(enemy),
                enemy_motion,
                enemy_frame,
                reads.motion_rate(enemy),
                stopped,
            );
            let contact = active_threat(
                reads,
                own,
                enemy,
                situation,
                origin,
                own_velocity,
                velocity,
                geometry_config,
                horizon,
                &mut geometry_budget,
                [air, enemy_air],
            );
            if let Some(in_frames) = contact {
                let attack = Threat { id, motion: enemy_motion, status: enemy_status, frame: enemy_frame, in_frames };
                best = policy::prefer_incoming(config, best, attack);
            }
        }
        // Counter admission depends on incoming hostile geometry, not owner distance.
        for source in reads.projectile_sources().into_iter().flatten() {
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
            let Some(information) = reads.projectile_information(source) else { continue; };
            if !information.hostile_to(team) || !information.projectile() { continue; }
            let velocity = if information.stopped { [0.; 2] } else { information.velocity };
            if let Some(contact) = active_threat(
                reads,
                own,
                projectile,
                situation,
                origin,
                own_velocity,
                velocity,
                geometry_config,
                config.horizon(),
                &mut geometry_budget,
                [air, None],
            ) {
                best = policy::prefer_incoming(config, best, policy::projectile_threat(source, contact));
            }
        }
        // An unreadable unrelated source must not veto a known incoming contact.
        Some((config, context, best))
    }
}

pub(super) mod reflect {
    //! Scoped read-only adapter. Reuses the existing bounded ATTACK-source ring;
    //! no roster enumeration, heap allocation, native writes or cross-frame pointers.
    //! Technical: Adapts the core projectile-reflection policy to copied native
    //! observations and bounded attack geometry reads.
    //! Plain English: This module checks nearby projectiles and prepares a reflection
    //! response without changing game state.
    use crate::game_reader as game;
    use kirby_assist_core::fighters::game_and_watch as policy;
    use kirby_assist_core::fighters::game_and_watch::Config;
    use kirby_assist_core::fighters::game_and_watch::Context;
    use kirby_assist_core::fighters::game_and_watch::Threat;
    use kirby_assist_core::shared::timing::AnimationSample;
    /// Builds a copied projectile-reflection context from live observations
    /// and bounded active-hitbox geometry.
    /// # Safety
    /// Native object pointers must remain valid for each read; the function retains none.
    pub(in super::super) unsafe fn observe(
        reads: &super::frame::FrameReads,
        own: *mut game::Object,
        own_id: u32,
        kind: i32,
        config: Option<Config>,
        targets: Option<&policy::ReflectionTargets>,
        allowed: bool,
    ) -> Option<(Config, Context, Option<Threat>)> {
        let config = config.filter(|_| allowed && policy::supports(kind))?;
        if !game::PROJECTILE_CAPABILITIES_AVAILABLE {
            return None;
        }
        let sources = reads.projectile_sources();
        let active = targets.is_some_and(|t| t.tracked.is_some());
        if !active && sources.iter().all(Option::is_none) {
            return None;
        }
        let status = reads.status_kind(own);
        let situation = reads.situation_kind(own);
        let recovery_input = super::recovery_input(own, status, situation);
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
            && (recovery_input || game::transition_enabled(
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
        let geometry_config = config.scaled_body(reads.scale(own))?;
        let origin = [reads.pos_x(own), reads.pos_y(own), game::pos_z(own)];
        let velocity = [reads.speed_x(own), reads.speed_y(own)];
        let air = (situation == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| reads.air_physics(own, false)).flatten();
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
        let mut geometry_budget = 16;
        let mut scan_incomplete = false;
        'sources: for source in sources.into_iter().flatten() {
            let id = source.id;
            // `attack_sources` admits only weapon and item IDs, so each snapshot
            // already satisfies the tracker category invariant.
            if id == own_id {
                continue;
            }
            if targets.is_some_and(|t| !t.accepts(source, recovery_input)) {
                continue;
            }
            if !game::is_active(id) {
                super::attack_sources::forget(id);
                continue;
            }
            let object = game::module_accessor(id);
            if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
                scan_incomplete = true;
                continue;
            }
            let Some(information) = reads.projectile_information(source) else {
                scan_incomplete = true;
                continue;
            };
            if !information.hostile_to(team) || information.stopped || !information.projectile() {
                continue;
            }
            let speed = information.velocity;
            let mut attacks = super::hitboxes::AttackScan::new(object);
            while let Some(attack) = attacks.next(&mut geometry_budget) {
                let data = match attack {
                    super::hitboxes::ActiveAttack::Copied(data) => data,
                    super::hitboxes::ActiveAttack::Unavailable => {
                        scan_incomplete = true;
                        continue;
                    }
                    super::hitboxes::ActiveAttack::Exhausted => {
                        scan_incomplete = true;
                        break 'sources;
                    }
                };
                let Some(mask) = super::hitboxes::situation_mask(situation) else {
                    continue;
                };
                let Some((reflectable, absorbable)) = game::attack_capabilities(&data) else {
                    scan_incomplete = true;
                    continue;
                };
                if !reflectable && !absorbable || data.situation & mask == 0 {
                    continue;
                }
                let Some(hitbox) = attacks.geometry(reads, data, speed) else {
                    scan_incomplete = true;
                    continue;
                };
                let mut body = geometry_config;
                let bounds = reads.body(own, true).resolve(origin,
                    [body.half_width, body.height, body.half_depth])?;
                [body.half_width, body.height, body.half_depth] = bounds.dimensions;
                let candidate = policy::predict_with_air(
                    body,
                    bounds.origin,
                    velocity,
                    facing,
                    id,
                    hitbox,
                    reflectable,
                    absorbable,
                    air,
                );
                if let Some(mut threat) = candidate {
                    threat.generation = source.generation;
                    // An airborne fighter cannot turn for a shot from behind.
                    // Skip it before ranking so a reachable shot still wins.
                    if situation == kirby_assist_core::fighters::native_states::situation::AIR
                        && threat.direction * facing <= 0.
                    {
                        continue;
                    }
                    if best.is_none_or(|old| threat.in_frames < old.in_frames) {
                        best = Some(threat);
                    }
                }
            }
        }
        // Missing geometry cannot invalidate a verified threat or prove safety.
        if scan_incomplete && best.is_none() {
            return None;
        }
        // Projectile progress also advances bounded delivery/hold accounting when
        // the player's idle pose has a frozen native animation frame.
        context.animation.auxiliary = best.map_or(0., |threat| threat.in_frames);
        Some((config, context, best))
    }
}
