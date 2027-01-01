//! Shared current-attack conversion. No native pointers survive this call.
//! The verified shape selects endpoints; a joint origin is a valid capsule endpoint.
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

/// One active slot's acquisition result. Missing reads are not misses.
pub(super) enum ActiveAttack {
    Copied(game::AttackGeometry),
    Unavailable,
}

/// Keep misses distinct from unreadable slots so guard can retain a warning.
pub(super) enum DamageSlot {
    Hitbox { shape: Hitbox, shieldable: bool },
    Miss,
    Unknown,
}

/// Bounded synchronous acquisition for one validated source; retains no native data.
pub(super) struct AttackScan {
    object: game::Handle,
    slot: i32,
    scale: Option<f32>,
}

impl AttackScan {
    /// The caller must keep this validated accessor live throughout the scan.
    pub(super) fn new(object: game::Handle) -> Self {
        Self { object, slot: 0, scale: None }
    }

    pub(super) fn current_slot(&self) -> usize {
        (self.slot - 1) as usize
    }

    /// Acquires the next active slot.
    /// # Safety
    /// The source accessor must still match its validated identity.
    pub(super) unsafe fn next(&mut self) -> Option<ActiveAttack> {
        while self.slot < 8 {
            let slot = self.slot;
            self.slot += 1;
            if !game::attack_active(self.object, slot, false) {
                continue;
            }
            return Some(match game::copied_attack_geometry(self.object, slot, false) {
                Some(data) => ActiveAttack::Copied(data),
                None => ActiveAttack::Unavailable,
            });
        }
        None
    }

    /// Keep the shield flag with each damaging slot. Counter can read body
    /// contact even when a normal guard would be bypassed.
    /// # Safety
    /// The source accessor must still match its validated identity.
    pub(super) unsafe fn next_damage(
        &mut self,
        reads: &super::frame::FrameReads,
        situation: i32,
        velocity: [f32; 2],
        guarding: bool,
    ) -> Option<DamageSlot> {
        let ActiveAttack::Copied(data) = self.next()? else {
            return Some(DamageSlot::Unknown);
        };
        let Some(mask) = situation_mask(situation) else { return Some(DamageSlot::Unknown); };
        let Some(targets) = data.targets_fighter() else { return Some(DamageSlot::Unknown); };
        Some(if !data.power.is_finite() {
            DamageSlot::Unknown
        } else if !targets || guarding && data.shield == 0 || data.power <= 0. || data.situation & mask == 0 {
            DamageSlot::Miss
        } else {
            self.geometry(reads, data, velocity).map_or(DamageSlot::Unknown, |shape| {
                DamageSlot::Hitbox { shape, shieldable: data.shield != 0 }
            })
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
    object: game::Handle,
    data: game::AttackGeometry,
    scale: f32,
    velocity: [f32; 2],
) -> Option<Hitbox> {
    let scale = if data.properties_known == 1 && data.no_scale == 1 { 1. } else { scale };
    let first = [data.x, data.y, data.z];
    let second = match data.shape {
        0 => first,
        2 => [data.x2, data.y2, data.z2],
        _ => return None, // A box cannot be swept as a capsule.
    };
    if data.properties_known != 1 || data.node >> 40 != 0 || !(0.01..=10.).contains(&scale)
        || !first.iter().chain(&second).chain(&velocity).all(|v| v.is_finite())
        || !data.size.is_finite() || data.size <= 0.
    {
        return None;
    }
    let transform = |local: game::Vector3| {
        let mut world = game::Vector3 { x: f32::NAN, y: f32::NAN, z: f32::NAN };
        game::joint_position(object, data.node, &local, &mut world, true);
        [world.x, world.y, world.z]
    };
    let start = transform(game::Vector3 { x: data.x, y: data.y, z: data.z });
    let end = if second == first { start } else {
        transform(game::Vector3 { x: second[0], y: second[1], z: second[2] })
    };
    kirby_assist_core::shared::observations::NativeAttackWorldFacts {
        start,
        end,
        unscaled_radius: data.size,
        scale,
        velocity,
    }.derived_hitbox()
}
