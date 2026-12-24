//! Supplemental, callback-local observations. No pointer or policy payloads.
use serde::{Deserialize, Serialize};
pub mod native_params {
    /// Native ground-braking parameter key.
    pub const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
    /// Native vertical air-acceleration parameter key.
    pub const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
    /// Native stable vertical air-speed parameter key.
    pub const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
    /// Native damage-fly-top gravity parameter key.
    pub const PARAM_DAMAGE_FLY_TOP_GRAVITY: u64 = 0x1a58828323;
    /// Native damage-fly-top terminal-speed parameter key.
    pub const PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED: u64 = 0x1d71e21b0b;
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Probe {
    pub generation: u64,
    pub update: u64,
    pub local: u32,
    pub object: u32,
    pub field: Field,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Field {
    Route(i32),
    Active,
    Sources,
    Kind,
    Status,
    Situation,
    Motion,
    Frame,
    Rate,
    PositionX,
    PositionY,
    PositionZ,
    Facing,
    VelocityX,
    VelocityY,
    Scale,
    MotionEnd,
    Team,
    Stopped,
    DamageStop,
    Hitstop,
    Damage,
    Link(i32),
    Previous,
    Changing,
    Cancel,
    Passable,
    AttackActive(i32),
    Attack(i32),
    ActiveSlots,
    Hit,
    Latched,
    SearchCount,
    Vulnerability,
    Transition(i32),
    Button(i32),
    PassiveDisabled,
    Clatter,
    WorkInt(i32),
    WorkFloat(i32),
    Parameter(u64, u64),
    CancelFrame(u64),
    NormalFrame(u64),
    Cliff,
    Body,
    Grabs,
    Guard,
    Joint(u64, [f32; 3]),
    Ray([f32; 2], [f32; 2]),
    DeadArea([f32; 3]),
    ShapedAttack(i32),
    SurfaceContacts,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct AttackGeometry {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x2: f32,
    pub y2: f32,
    pub z2: f32,
    pub node: u64,
    pub power: f32,
    pub size: f32,
    pub situation: u16,
    pub shield: u8,
    pub properties_known: u8,
    pub no_scale: u8,
    pub targets: Option<bool>,
}
impl AttackGeometry {
    pub fn targets_fighter(&self) -> Option<bool> {
        self.targets
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Grab {
    pub active: bool,
    pub suppressed: bool,
    pub situation_mask: u8,
    pub geometry: Option<([f32; 3], [f32; 3], f32)>,
}
#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub count: usize,
    pub slots: [Option<Grab>; 16],
}

impl Probe {
    pub fn matches(&self, frame: crate::SnapshotId) -> bool {
        self.generation == frame.generation
            && self.update == frame.update
            && self.local == frame.local
    }
}

/// Reuse the caller's scratch storage. Reject any count that exceeds the actual reply.
pub fn decode_sources(bytes: &[u8], out: &mut Vec<crate::objects::ProjectileKey>) -> Option<()> {
    let count = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    if count > (crate::codec::MAX_BYTES - 4) / 8 || bytes.len() != 4 + count * 8 {
        return None;
    }
    out.clear();
    for pair in bytes[4..].chunks_exact(8) {
        out.push(crate::objects::ProjectileKey {
            id: u32::from_le_bytes(pair[..4].try_into().ok()?),
            generation: u32::from_le_bytes(pair[4..].try_into().ok()?),
        });
    }
    Some(())
}

pub fn encode_sources(keys: &[crate::objects::ProjectileKey], out: &mut [u8]) -> Option<usize> {
    if keys.len() > (crate::codec::MAX_BYTES - 4) / 8 {
        return None;
    }
    let size = 4 + keys.len() * 8;
    let bytes = out.get_mut(..size)?;
    bytes[..4].copy_from_slice(&(keys.len() as u32).to_le_bytes());
    for (key, pair) in keys.iter().zip(bytes[4..].chunks_exact_mut(8)) {
        pair[..4].copy_from_slice(&key.id.to_le_bytes());
        pair[4..].copy_from_slice(&key.generation.to_le_bytes());
    }
    Some(size)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_or_reassigned_probes_are_rejected() {
        let p = Probe {
            generation: 3,
            update: 9,
            local: 0,
            object: 8,
            field: Field::Active,
        };
        let id = crate::SnapshotId {
            generation: 3,
            update: 9,
            local: 0,
        };
        assert!(p.matches(id));
        assert!(!p.matches(crate::SnapshotId {
            generation: 4,
            ..id
        }));
        assert!(!p.matches(crate::SnapshotId { update: 10, ..id }));
        assert!(!p.matches(crate::SnapshotId { local: 8, ..id }));
    }
    #[test]
    fn source_exchange_never_returns_partial_or_stale_lists() {
        let keys = [crate::objects::ProjectileKey {
            id: 0x10000001,
            generation: 5,
        }];
        let mut target = vec![];
        let mut buf = [0; 12];
        assert!(encode_sources(&keys, &mut buf[..11]).is_none());
        encode_sources(&keys, &mut buf).unwrap();
        assert!(decode_sources(&buf[..11], &mut target).is_none());
        decode_sources(&buf, &mut target).unwrap();
        assert_eq!(target, keys);
        decode_sources(&[0; 4], &mut target).unwrap();
        assert!(target.is_empty());
    }
}
