//! Shared current-attack conversion. No native pointers survive this call.
//! Endpoint presence and radius scaling retain the existing ABI assumptions;
//! see docs/OBSERVATIONS_AND_TIMING.md for their verification limits.
use crate::game_reader as game;
use kirby_assist_core::shared::observations::projectile_geometry::Hitbox;
use kirby_assist_core::fighters::native_states::situation;

pub(super) fn situation_mask(value: i32) -> Option<u16> {
    match value {
        situation::GROUND => Some(situation::ATTACK_GROUND_MASK),
        situation::AIR => Some(situation::ATTACK_AIR_MASK),
        _ => None,
    }
}

/// One active slot's acquisition result. Missing and exhausted reads are not misses.
pub(super) enum ActiveAttack {
    Copied(game::AttackGeometry),
    Unavailable,
    Exhausted,
}

/// Keep misses distinct from unreadable slots so guard can retain a warning.
pub(super) enum DamageSlot {
    Hitbox(Hitbox),
    Miss,
    Unknown,
}

/// Bounded synchronous acquisition for one validated source; retains no native data.
pub(super) struct AttackScan {
    object: *mut game::Object,
    slot: i32,
    scale: Option<f32>,
}

impl AttackScan {
    /// The caller must keep this validated accessor live throughout the scan.
    pub(super) fn new(object: *mut game::Object) -> Self {
        Self { object, slot: 0, scale: None }
    }

    /// Acquires the next active slot, charging even unreadable geometry to the budget.
    /// # Safety
    /// The source accessor must still match its validated identity.
    pub(super) unsafe fn next(&mut self, budget: &mut usize) -> Option<ActiveAttack> {
        while self.slot < 8 {
            let slot = self.slot;
            self.slot += 1;
            if !game::attack_active(self.object, slot, false) {
                continue;
            }
            if *budget == 0 {
                self.slot = 8;
                return Some(ActiveAttack::Exhausted);
            }
            *budget -= 1;
            return Some(match game::copied_attack_geometry(self.object, slot, false) {
                Some(data) => ActiveAttack::Copied(data),
                None => ActiveAttack::Unavailable,
            });
        }
        None
    }

    /// Guard and counter use the same damaging slots. Reflectors also require
    /// projectile capability flags and inspect the copied slot directly.
    /// # Safety
    /// The source accessor must still match its validated identity.
    pub(super) unsafe fn next_damage(
        &mut self,
        reads: &super::frame::FrameReads,
        situation: i32,
        velocity: [f32; 2],
        budget: &mut usize,
    ) -> Option<DamageSlot> {
        let ActiveAttack::Copied(data) = self.next(budget)? else {
            return Some(DamageSlot::Unknown);
        };
        let Some(mask) = situation_mask(situation) else { return Some(DamageSlot::Unknown); };
        Some(if !data.power.is_finite() {
            DamageSlot::Unknown
        } else if data.power <= 0. || data.situation & mask == 0 {
            DamageSlot::Miss
        } else {
            self.geometry(reads, data, velocity).map_or(DamageSlot::Unknown, DamageSlot::Hitbox)
        })
    }

    /// Lazily caches source scale after policy-specific admission of copied geometry.
    /// # Safety
    /// The source accessor must still match the copied attack's identity.
    pub(super) unsafe fn geometry(
        &mut self,
        reads: &super::frame::FrameReads,
        data: game::AttackGeometry,
        velocity: [f32; 2],
    ) -> Option<Hitbox> {
        let scale = *self.scale.get_or_insert_with(|| reads.scale(self.object));
        world_geometry(self.object, data, scale, velocity)
    }
}

/// `data` must already be copied before any further native call.
/// # Safety
/// `object` must be a live accessor matching the copied attack's identity.
pub(super) unsafe fn world_geometry(
    object: *mut game::Object,
    data: game::AttackGeometry,
    scale: f32,
    velocity: [f32; 2],
) -> Option<Hitbox> {
    if !scale.is_finite()
        || !(0.01..=10.).contains(&scale)
        || ![data.x, data.y, data.z, data.x2, data.y2, data.z2, data.size]
            .iter()
            .chain(velocity.iter())
            .all(|v| v.is_finite())
        || data.size <= 0.
    {
        return None;
    }
    let transform = |local: game::Vector3| {
        let mut world = game::Vector3 {
            x: f32::NAN,
            y: f32::NAN,
            z: f32::NAN,
        };
        game::joint_position(object, data.node, &local, &mut world, true);
        [world.x, world.y, world.z]
    };
    let start = transform(game::Vector3 {
        x: data.x,
        y: data.y,
        z: data.z,
    });
    // The pinned prefix has no verified endpoint-presence flag. Keep the
    // existing zero sentinel; do not read opaque padding as a shape flag.
    let second = [data.x2, data.y2, data.z2];
    let end = if second != [0.; 3] && second != [data.x, data.y, data.z] {
        transform(game::Vector3 {
            x: data.x2,
            y: data.y2,
            z: data.z2,
        })
    } else {
        start
    };
    kirby_assist_core::shared::observations::NativeAttackWorldFacts {
        start,
        end,
        unscaled_radius: data.size,
        scale,
        velocity,
    }.derived_hitbox()
}
