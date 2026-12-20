//! Baseline lookups and optional lazy native reads shared by active policies. Drop this
//! at callback exit: never reuse it for a mapper poll or later game update.
//! Native accessors are validated by callers and are never stored here. Gates,
//! hit/contact flags and transitions remain live queries. Identical floor probes
//! share results only within this synchronous observation, never between frames.
use crate::game_reader as game;
use kirby_assist_core::shared::observations::projectile_geometry::Body;
use kirby_assist_core::shared::observations::observation::{
    Fact, Field, GroundSupportSnapshot, ObservationSnapshotSized, RosterSnapshot,
};
/// Reads copied baseline facts first, memoizing only optional/nonbaseline native reads.
/// Field/variant pairs keep the bounded fallback cache typed.
macro_rules! cached_reads {
    ($(
        $(#[$meta:meta])*
        $name:ident($id:tt, $object:tt) -> $ret:ty = $field:ident: $variant:ident($read:expr)
        $(=> baseline($fighter:ident => $baseline:expr))?;
    )*) => {$(
        $(#[$meta])*
        /// # Safety
        /// `object` must be a live native object for the duration of the read.
        pub unsafe fn $name(&self, object: *mut game::Object) -> $ret {
            let $id = game::battle_object_id(object);
            let $object = object;
            $(if let Some($fighter) = game::current_fighter($id) {
                return $baseline;
            })?
            match self.facts.read($id, Field::$field, || Fact::$variant($read)) {
                Fact::$variant(value) => value,
                _ => unreachable!("snapshot field type"),
            }
        }
    )*};
}

/// Holds short-lived caches shared by policies during one accepted
/// native observation; never persists a native accessor pointer.
#[derive(Default)]
pub(super) struct FrameReads {
    projectiles: kirby_assist_core::shared::observations::projectiles::ProjectileSnapshot,
    /// Optional facts and nonbaseline actors only; baseline facts are never memoized here.
    facts: ObservationSnapshotSized<16>,
    /// Per-observation cache of swept ground-support probes.
    ground: GroundSupportSnapshot,
    /// Per-observation cache of copied fighter-roster IDs.
    roster: RosterSnapshot<16>,
    /// Lazily cached reserved damage launch vector for one object.
    damage_launch: std::cell::Cell<Option<(u32, [f32; 2])>>,
    /// Lazily cached validated ground-brake parameter for one object.
    ground_brake: std::cell::Cell<Option<(u32, Option<f32>)>>,
    // Reserve the first slot for defense, even when targeting runs first.
    bodies: [std::cell::Cell<Option<(u32, Body)>>; 3],
    guard_threat: std::cell::Cell<Option<([u32; 12], kirby_assist_core::policies::autopilot_guard::IncomingAssessment)>>,
}
impl FrameReads {
    #[cfg(test)]
    pub fn set_defender(&self, id: u32, body: Body) {
        self.bodies[0].set(Some((id, body)));
    }

    pub unsafe fn body(&self, object: *mut game::Object, local: bool) -> Body {
        let id = game::battle_object_id(object);
        let slots = if local { &self.bodies[..1] } else { &self.bodies[1..] };
        for slot in slots {
            if let Some((cached, body)) = slot.get() {
                if cached == id { return body; }
            } else {
                #[cfg(not(test))]
                let body = game::queries::fighter_body(object, self.scale(object));
                #[cfg(test)]
                let body = Body::Unsupported;
                slot.set(Some((id, body)));
                return body;
            }
        }
        Body::Unknown
    }

    pub unsafe fn position(&self, object: *mut game::Object) -> [f32; 2] {
        [self.pos_x(object), self.pos_y(object)]
    }

    /// A stopped fighter retains kinetic speed, but does not travel this frame.
    pub unsafe fn movement_velocity(&self, object: *mut game::Object, stopped: bool) -> [f32; 2] {
        if stopped { [0.; 2] } else { [self.speed_x(object), self.speed_y(object)] }
    }

    pub unsafe fn target_position(&self, object: *mut game::Object) -> [f32; 2] {
        // Reach charts use floor-relative heights. Preserve the movement anchor on Y.
        let x = match self.body(object, false) {
            Body::Measured(bounds) => bounds.origin[0],
            _ => self.pos_x(object),
        };
        [x, self.pos_y(object)]
    }

    pub fn projectile_sources(&self) -> [Option<kirby_assist_core::shared::observations::projectiles::ProjectileKey>; 32] {
        self.projectiles.sources(super::attack_sources::projectiles)
    }

    /// Validate identity before and after copying; missing evidence never proves safety.
    pub unsafe fn projectile_information(
        &self,
        key: kirby_assist_core::shared::observations::projectiles::ProjectileKey,
    ) -> Option<kirby_assist_core::shared::observations::projectiles::ProjectileInformation> {
        use kirby_assist_core::shared::observations::projectiles::ProjectileInformation;
        self.projectiles.read(key, || {
            let id = key.id;
            if !matches!(id >> 28, 1 | 4) || !game::is_active(id) {
                super::attack_sources::forget(id);
                return None;
            }
            let object = game::module_accessor(id);
            if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
                return None;
            }
            let value = ProjectileInformation {
                key,
                kind: self.fighter_kind(object),
                status: self.status_kind(object),
                team: self.team(object),
                stopped: self.is_stop(object),
                position: self.position(object),
                velocity: [self.speed_x(object), self.speed_y(object)],
            };
            (game::is_active(id) && game::module_accessor(id) == object
                && game::battle_object_id(object) == id).then_some(value)
        })
    }

    /// Share base opponent evidence only during this synchronous observation.
    pub fn opponent_information(
        &self,
        id: u32,
        read: impl FnOnce() -> kirby_assist_core::shared::observations::observation::OpponentInformation,
    ) -> kirby_assist_core::shared::observations::observation::OpponentInformation {
        self.facts.opponent(id, read)
    }

    /// A failed native team read uses u64::MAX and cannot establish hostility.
    pub unsafe fn hostile_to(&self, object: *mut game::Object, own_team: u64) -> bool {
        let team = self.team(object);
        own_team != u64::MAX && team != u64::MAX && team != own_team
    }

    /// Resolve a hostile fighter from this observation before reading combat facts.
    pub unsafe fn hostile_fighter(
        &self,
        id: u32,
        own_id: u32,
        team: u64,
    ) -> Option<*mut game::Object> {
        use kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER;

        if id == own_id || id >> 28 != OBJECT_CATEGORY_FIGHTER || !game::is_active(id) {
            return None;
        }
        let fighter = game::module_accessor(id);
        if !game::object_pointer_aligned(fighter)
            || game::battle_object_id(fighter) != id
            || !self.hostile_to(fighter, team)
        {
            return None;
        }
        Some(fighter)
    }

    /// Reuse the entire bounded attack scan only inside this observation.
    #[cfg(test)]
    pub fn guard_threat(
        &self,
        own: u32,
        position: [f32; 2],
        velocity: [f32; 2],
        e: kirby_assist_core::policies::autopilot_guard::Envelope,
        scan: impl FnOnce() -> bool,
    ) -> bool {
        use kirby_assist_core::policies::autopilot_guard::IncomingAssessment;
        self.guard_assessment(own, position, velocity, e, || {
            if scan() { IncomingAssessment::WarningOnly { source: None, requires_guard: true } }
            else { IncomingAssessment::Clear }
        }).requires_guard()
    }

    pub fn guard_assessment(
        &self,
        own: u32,
        position: [f32; 2],
        velocity: [f32; 2],
        e: kirby_assist_core::policies::autopilot_guard::Envelope,
        scan: impl FnOnce() -> kirby_assist_core::policies::autopilot_guard::IncomingAssessment,
    ) -> kirby_assist_core::policies::autopilot_guard::IncomingAssessment {
        let key = [own, position[0].to_bits(), position[1].to_bits(),
            velocity[0].to_bits(), velocity[1].to_bits(), e.recovery_depth.to_bits(),
            e.warning_x.to_bits(), e.warning_y.to_bits(),
            e.half_width.to_bits(), e.height.to_bits(), e.half_depth.to_bits(), e.forecast.to_bits()];
        if let Some((previous, result)) = self.guard_threat.get() {
            if previous == key { return result; }
        }
        let result = scan();
        self.guard_threat.set(Some((key, result)));
        result
    }

    cached_reads! {
        /// Caches whether either capture-related link slot is active.
        ///
        /// Slots 0 and 2 are LINK_NO_CAPTURE and LINK_NO_CAPTURE_STOP. The
        /// latter also covers a captor-side stop link; IC partner/article
        /// links are different slots.
        capture_link(_id, object) -> bool =
            CaptureLink: Bool(game::is_link(object, 0) || game::is_link(object, 2)) => baseline(fighter => fighter.capture_links.into_iter().any(|linked| linked));
    }
    /// Copy lifecycle statuses directly; do not duplicate the baseline in the lazy cache.
    pub fn known_statuses(&self) -> [Option<(u32, i32)>; 16] {
        game::with_current(|sample, _| std::array::from_fn(|index| {
            sample.fighters[index].as_ref().map(|fighter| (fighter.id, fighter.status))
        })).unwrap_or_else(|| self.facts.known_statuses())
    }

    /// Copy an advancing source clock without seeding a second fact snapshot.
    pub fn known_guard_clock(
        &self,
        own: u32,
        source: Option<u32>,
    ) -> Option<(u32, kirby_assist_core::policies::autopilot_guard::GuardClock)> {
        use kirby_assist_core::fighters::native_states::status;
        let clock = game::with_current(|sample, _| {
            sample.fighters.iter().flatten().find_map(|fighter| {
                if fighter.id == own || source.is_some_and(|id| id != fighter.id)
                    || !fighter.has_combat_state() || fighter.stopped
                    || matches!(fighter.status, status::GUARD_ON | status::GUARD
                        | status::CLIFF_WAIT | status::OTTOTTO | status::OTTOTTO_WAIT)
                    || !kirby_assist_core::shared::timing::clock_known(
                        fighter.motion, fighter.frame, fighter.rate,
                    )
                {
                    return None;
                }
                Some((fighter.id, fighter.status, fighter.motion, fighter.frame, fighter.rate))
            })
        }).unwrap_or_else(|| self.facts.known_progress_clock_for(own, source));
        clock.map(|(id, status, motion, frame, rate)| (id,
            kirby_assist_core::policies::autopilot_guard::GuardClock {
                status, motion, frame, rate, stopped: false,
            },
        ))
    }
    /// Targets must have combat state in the current observation. Consumers
    /// still revalidate native object identity and team before reading accessors.
    pub fn roster(&self) -> Option<kirby_assist_core::shared::observations::battle_objects::FightersInGame> {
        if let Some(roster) = game::with_current(|sample, now| sample.combat_roster(now)) {
            return roster;
        }
        self.roster.read(|| {
            super::STATE
                .try_lock()
                .ok()
                .and_then(|s| s.session_route.ledge_roster.map(|r| r.0))
        })
    }
    /// Both sequence entry points use the same fighter braking parameter.
    /// Lazy and local to this observation; no extra reads for Drift-only tapes.
    /// Reads and validates the fighter ground-brake parameter once per object.
    /// # Safety
    /// `object` must be a live native object for the duration of this read.
    pub unsafe fn ground_brake(&self, object: *mut game::Object) -> Option<f32> {
        let id = game::battle_object_id(object);
        if let Some((_, value)) = self.ground_brake.get().filter(|(cached, _)| *cached == id) {
            return value;
        }
        let brake = game::param_float(object, super::native_params::PARAM_GROUND_BRAKE, 0);
        let value = (brake.is_finite() && (0.001..=3.).contains(&brake)).then_some(brake);
        self.ground_brake.set(Some((id, value)));
        value
    }
    /// Read the common walk/dash thresholds only for held ground spacing.
    pub unsafe fn walk_limits(&self, object: *mut game::Object) -> Option<(f32, f32)> {
        use kirby_assist_core::shared::timing::motion_hash;
        const COMMON: u64 = motion_hash("common");
        const WALK_STICK_X: u64 = motion_hash("walk_stick_x");
        const DASH_STICK_X: u64 = motion_hash("dash_stick_x");
        let walk = game::param_float(object, COMMON, WALK_STICK_X);
        let dash = game::param_float(object, COMMON, DASH_STICK_X);
        if walk <= 0. { return None; }
        let max = kirby_assist_core::shared::native_input::fastest_walk_stick(walk, dash)?;
        Some(((walk * 120.).ceil() / 127., max))
    }

    /// Average horizontal speed over a short input delay. Only native braking
    /// states decelerate here. Never project past rest or reverse direction.
    pub unsafe fn projected_speed_x(&self, object: *mut game::Object, frames: f32) -> f32 {
        use kirby_assist_core::fighters::native_states::{situation, status};
        let vx = self.speed_x(object);
        if frames <= 0. || vx == 0. || self.situation_kind(object) != situation::GROUND
            || !matches!(self.status_kind(object), status::WALK_BRAKE | status::RUN_BRAKE | status::TURN_RUN_BRAKE)
        {
            return vx;
        }
        let Some(brake) = self.ground_brake(object) else { return vx; };
        let moving = frames.min(vx.abs() / brake);
        (vx - vx.signum() * 0.5 * brake * moving) * (moving / frames)
    }

    /// Reads the native air regime once per fighter in this observation,
    /// including an unavailable result. Steep launch kinetics have their own key.
    /// # Safety
    /// `object` must be a live native fighter.
    pub unsafe fn air_physics(
        &self,
        object: *mut game::Object,
        steep_launch: bool,
    ) -> Option<kirby_assist_core::shared::observations::gameplay::AirPhysics> {
        use kirby_assist_core::shared::observations::gameplay::AirPhysics;
        use super::native_params::*;
        let (field, gravity, terminal) = if steep_launch {
            (Field::SteepAirPhysics, PARAM_DAMAGE_FLY_TOP_GRAVITY, PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED)
        } else {
            (Field::AirPhysics, PARAM_AIR_ACCEL_Y, PARAM_AIR_SPEED_Y_STABLE)
        };
        let id = game::battle_object_id(object);
        match self.facts.read(id, field, || Fact::AirPhysics(AirPhysics::new(
            game::param_float(object, gravity, 0),
            game::param_float(object, terminal, 0),
        ))) {
            Fact::AirPhysics(value) => value,
            _ => unreachable!("snapshot field type"),
        }
    }
    /// Reserved launch vector during victim hitstop for directional influence.
    /// Caches the native reserved X/Y damage speeds for this observation.
    /// # Safety
    /// `object` must be a live native object for the duration of this read.
    pub unsafe fn damage_launch(&self, object: *mut game::Object) -> [f32; 2] {
        let id = game::battle_object_id(object);
        if let Some((_, velocity)) = self.damage_launch.get().filter(|(cached, _)| *cached == id) {
            return velocity;
        }
        let velocity = [
            game::work_float(
                object,
                kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X,
            ),
            game::work_float(
                object,
                kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y,
            ),
        ];
        self.damage_launch.set(Some((id, velocity)));
        velocity
    }
    /// Caches and returns the two swept support results for the supplied path.
    /// # Safety
    /// `object` must be a live native object for the duration of the probe.
    pub unsafe fn ground_support(
        &self,
        object: *mut game::Object,
        position: [f32; 2],
        vx: f32,
    ) -> [bool; 2] {
        let id = game::battle_object_id(object);
        self.ground.read(id, position, vx, || {
            super::observations::ground_support(object, position, vx)
        })
    }
    cached_reads! {
        /// Reads or reuses the native fighter-kind fact for this object.
        fighter_kind(id, _object) -> i32 = Kind: Int(game::fighter_kind(id)) => baseline(fighter => fighter.kind);
        /// Reads or reuses the object's native status ID.
        status_kind(_id, object) -> i32 = Status: Int(game::status_kind(object)) => baseline(fighter => fighter.status);
        /// Reads or reuses the object's native situation ID.
        situation_kind(_id, object) -> i32 = Situation: Int(game::situation_kind(object)) => baseline(fighter => fighter.situation);
        /// Reads or reuses the native motion hash.
        motion_kind(_id, object) -> u64 = Motion: Motion(game::motion_kind(object)) => baseline(fighter => fighter.motion);
        /// Reads or reuses the fractional frame within the native motion.
        motion_frame(_id, object) -> f32 = Frame: Float(game::motion_frame(object)) => baseline(fighter => fighter.frame);
        /// Reads or reuses the native motion playback rate.
        motion_rate(_id, object) -> f32 = Rate: Float(game::motion_rate(object)) => baseline(fighter => fighter.rate);
        /// Reads or reuses the object's horizontal position.
        pos_x(_id, object) -> f32 = X: Float(game::pos_x(object)) => baseline(fighter => fighter.position[0]);
        /// Reads or reuses the object's vertical position.
        pos_y(_id, object) -> f32 = Y: Float(game::pos_y(object)) => baseline(fighter => fighter.position[1]);
        /// Reads or reuses the fighter's native model scale.
        scale(_id, object) -> f32 = Scale: Float(game::scale(object)) => baseline(fighter => fighter.additional.battle.map_or(f32::NAN, |battle| battle.scale));
        /// Reads or reuses the object's facing direction.
        facing(_id, object) -> f32 = Facing: Float(game::facing(object)) => baseline(fighter => fighter.facing);
        /// Reads or reuses the object's native team identifier.
        team(_id, object) -> u64 = Team: Motion(game::team(object)) => baseline(fighter => fighter.team);
        /// Reads or reuses the object's native stop flag.
        is_stop(_id, object) -> bool = Stop: Bool(game::is_stop(object)) => baseline(fighter => fighter.stopped);
        /// Reads or reuses the native end frame for the current motion.
        motion_end_frame(_id, object) -> f32 = EndFrame: Float(game::motion_end_frame(object)) => baseline(fighter => fighter.additional.battle.map_or(f32::NAN, |battle| battle.motion_end));
        /// Reads or reuses horizontal speed across all kinetic reserves.
        speed_x(_id, object) -> f32 =
            Vx: Float(game::speed_x(object, game::ALL_KINETIC_ENERGY_RESERVES)) => baseline(fighter => fighter.velocity[0]);
        /// Reads or reuses vertical speed across all kinetic reserves.
        speed_y(_id, object) -> f32 =
            Vy: Float(game::speed_y(object, game::ALL_KINETIC_ENERGY_RESERVES)) => baseline(fighter => fighter.velocity[1]);
    }
    /// Reads a requested previous status, caching the latest-history entry.
    /// # Safety
    /// `object` must be a live native object for the duration of the read.
    pub unsafe fn previous_status(&self, object: *mut game::Object, history: u32) -> i32 {
        if history != 0 {
            return game::previous_status(object, history);
        }
        let id = game::battle_object_id(object);
        if let Some(fighter) = game::current_fighter(id) {
            return fighter.previous_status;
        }
        match self.facts.read(id, Field::PreviousStatus, || {
            Fact::Int(game::previous_status(
                object,
                game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX,
            ))
        }) {
            Fact::Int(value) => value,
            _ => unreachable!("snapshot field type"),
        }
    }
}
