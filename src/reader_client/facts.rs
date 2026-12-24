//! Consumer view. Handles are copied battle IDs, never addresses. A failed probe
//! invalidates the entire lease before any proposal can be published.
pub(crate) use super::complete;
use crate::api::{
    self,
    facts::{Field, Probe},
    objects::ProjectileKey,
};
#[derive(Clone, Copy)]
pub struct AttackGeometry {
    data: api::facts::AttackGeometry,
    pub shape: u32,
}
impl std::ops::Deref for AttackGeometry {
    type Target = api::facts::AttackGeometry;
    fn deref(&self) -> &Self::Target { &self.data }
}

pub fn copied_attack_geometry(id: Handle, slot: i32, _: bool) -> Option<AttackGeometry> {
    let (data, shape) = read::<Option<_>>(id, Field::ShapedAttack(slot))??;
    Some(AttackGeometry { data, shape })
}

pub fn surface_contacts(id: Handle) -> Option<[bool; 4]> {
    read(id, Field::SurfaceContacts)
}

use kirby_assist_core::shared::observations::gameplay::{MotionTiming, Opponent};
use std::time::Instant;
pub mod grabs {
    pub use crate::api::facts::Snapshot;
}
pub type Handle = u32;
pub const ALL_KINETIC_ENERGY_RESERVES: i32 = -1;
pub const LATEST_PREVIOUS_STATUS_HISTORY_INDEX: u32 = 0;
pub const COLLISION_KIND_MASK_HIT: i32 = 2;

fn read<T: kirby_assist_core::bridge::serde::de::DeserializeOwned>(
    object: u32,
    field: Field,
) -> Option<T> {
    probe(object, field, api::codec::decode)
}
fn probe<T>(object: u32, field: Field, decode: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    let probe = super::with_current(|s, _| Probe {
        generation: s.generation,
        update: s.update,
        local: s.local,
        object,
        field,
    })?;
    let value = super::exchange(api::FACT, &probe, decode);
    if value.is_none() {
        super::invalidate();
    }
    value
}
fn local() -> u32 {
    super::with_current(|b, _| b.local).unwrap_or(u32::MAX)
}
pub fn local_accessor(id: u32, index: i32) -> Option<Handle> {
    read::<bool>(id, Field::Route(index))?.then_some(id)
}
pub fn projectiles(out: &mut Vec<ProjectileKey>) {
    out.clear();
    let _ = probe(local(), Field::Sources, |bytes| {
        api::facts::decode_sources(bytes, out)
    });
}
pub fn supported_spacing_version() -> bool {
    super::with_current(|s, _| s.verified_layout == 1) == Some(true)
}
pub fn is_active(id: u32) -> bool {
    read(id, Field::Active).unwrap_or(false)
}
pub fn game_entry_id(id: u32) -> i32 {
    current_fighter(id).map_or(-1, |a| a.entry)
}
pub fn battle_object_id(id: Handle) -> u32 {
    id
}

pub struct Sample<'a> {
    pub local: u32,
    pub generation: u64,
    pub update: u64,
    pub roster_ids: [Option<u32>; 16],
    pub fighters: [Option<&'a api::Actor>; 16],
    pub unresolved_entries: u64,
}
impl Sample<'_> {
    pub fn unresolved(&self) -> u64 {
        self.unresolved_entries
    }
    pub fn stamp(&self) -> api::SnapshotId {
        api::SnapshotId {
            generation: self.generation,
            update: self.update,
            local: self.local,
        }
    }
    pub fn fighter(&self, id: u32, _: Instant) -> Option<&api::Actor> {
        self.fighters.iter().flatten().copied().find(|a| a.id == id)
    }
    pub fn roster(&self, _: Instant) -> Option<[Option<u32>; 16]> {
        Some(self.roster_ids)
    }
    pub fn combat_roster(&self, _: Instant) -> Option<[Option<u32>; 16]> {
        if !self.roster_ids.contains(&Some(self.local)) {
            return None;
        }
        Some(std::array::from_fn(|i| {
            self.roster_ids[i]
                .filter(|id| self.fighters[i].is_some_and(|a| a.id == *id && a.pose_valid == 1))
        }))
    }
    pub fn duel_opponent_id(&self) -> Option<u32> {
        let mut ids = self.roster_ids.iter().flatten().copied();
        let (a, b) = (ids.next()?, ids.next()?);
        if self.unresolved_entries != 0 || ids.next().is_some() || a == b {
            return None;
        }
        if a == self.local {
            Some(b)
        } else if b == self.local {
            Some(a)
        } else {
            None
        }
    }
    pub fn opponent_clock(&self, target: Option<u32>) -> Option<Opponent> {
        let id = target.or_else(|| self.duel_opponent_id())?;
        if id == self.local
            || [self.local, id]
                .iter()
                .any(|v| self.roster_ids.iter().flatten().filter(|x| *x == v).count() != 1)
        {
            return None;
        }
        let own = self.fighter(self.local, Instant::now())?;
        let enemy = self.fighter(id, Instant::now())?;
        if [own, enemy]
            .iter()
            .any(|a| a.pose_valid != 1 || a.stopped != 0 || a.team == u64::MAX)
            || own.team == enemy.team
            || !kirby_assist_core::shared::timing::clock_known(
                enemy.motion,
                enemy.frame,
                enemy.rate,
            )
        {
            return None;
        }
        Some(Opponent {
            id,
            status: enemy.status,
            motion: Some(MotionTiming {
                kind: enemy.motion,
                frame: enemy.frame,
                rate: enemy.rate,
                remaining: None,
            }),
            ..Default::default()
        })
    }
}
pub fn with_current<T>(f: impl FnOnce(&Sample<'_>, Instant) -> T) -> Option<T> {
    super::with_current(|s, t| {
        f(
            &Sample {
                local: s.local,
                generation: s.generation,
                update: s.update,
                roster_ids: s.roster.map(|id| (id != u32::MAX).then_some(id)),
                fighters: s.actors.each_ref().map(|a| (a.present == 1).then_some(a)),
                unresolved_entries: s.unresolved,
            },
            t,
        )
    })
}
pub fn current_fighter(id: u32) -> Option<api::Actor> {
    super::with_current(|s, _| {
        s.actors
            .iter()
            .find(|a| a.present == 1 && a.pose_valid == 1 && a.id == id)
            .copied()
    })
    .flatten()
}
macro_rules! scalar {($($name:ident($($arg:ident:$ty:ty),*) -> $out:ty = $field:expr,$missing:expr;)*)=>{$(
    pub fn $name(id:Handle,$($arg:$ty),*)->$out{read(id,$field).unwrap_or($missing)}
)*}}
scalar! {
    fighter_kind()->i32=Field::Kind,-1;
    status_kind()->i32=Field::Status,-1;
    situation_kind()->i32=Field::Situation,-1;
    motion_kind()->u64=Field::Motion,0;
    motion_frame()->f32=Field::Frame,f32::NAN;
    motion_rate()->f32=Field::Rate,f32::NAN;
    motion_end_frame()->f32=Field::MotionEnd,f32::NAN;
    pos_x()->f32=Field::PositionX,f32::NAN;
    pos_y()->f32=Field::PositionY,f32::NAN;
    pos_z()->f32=Field::PositionZ,f32::NAN;
    speed_x(_reserve:i32)->f32=Field::VelocityX,f32::NAN;
    speed_y(_reserve:i32)->f32=Field::VelocityY,f32::NAN;
    scale()->f32=Field::Scale,f32::NAN;
    facing()->f32=Field::Facing,f32::NAN;
    team()->u64=Field::Team,u64::MAX;
    previous_status(_history:u32)->i32=Field::Previous,-1;
    is_stop()->bool=Field::Stopped,true;
    is_damage_stop()->bool=Field::DamageStop,false;
    hitstop_remaining()->u64=Field::Hitstop,0;
    damage_percent(_slot:i32)->f32=Field::Damage,f32::NAN;
    is_link(slot:i32)->bool=Field::Link(slot),true;
    status_changing()->bool=Field::Changing,true;
    cancel_enabled()->bool=Field::Cancel,false;
    passable_ground()->bool=Field::Passable,false;
    attack_active(slot:i32,_secondary:bool)->bool=Field::AttackActive(slot),false;
    fighter_attack_active()->Option<bool> =Field::ActiveSlots,None;
    attack_infliction_now(_mask:i32)->bool=Field::Hit,false;
    contact_latched(_mask:i32)->bool=Field::Latched,false;
    search_active_part_count()->u64=Field::SearchCount,u64::MAX;
    target_vulnerability()->Option<bool> =Field::Vulnerability,None;
    transition_enabled(term:i32)->bool=Field::Transition(term),false;
    check_button_on(button:i32)->bool=Field::Button(button),false;
    is_flag(_key:i32)->bool=Field::PassiveDisabled,true;
    clatter_time(_kind:i32)->f32=Field::Clatter,f32::NAN;
    work_int(key:i32)->i32=Field::WorkInt(key),i32::MAX;
    work_float(key:i32)->f32=Field::WorkFloat(key),f32::NAN;
    param_float(table:u64,key:u64)->f32=Field::Parameter(table,key),f32::NAN;
    cancel_frame(m:u64,_alternate:bool)->f32=Field::CancelFrame(m),f32::NAN;
    normal_hit_frame(m:u64,_alternate:bool)->f32=Field::NormalFrame(m),f32::NAN;
}
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
impl From<[f32; 3]> for Vector3 {
    fn from([x, y, z]: [f32; 3]) -> Self {
        Self { x, y, z }
    }
}
pub fn cliff_position(id: Handle) -> Vector3 {
    read(id, Field::Cliff).unwrap_or([f32::NAN; 3]).into()
}
pub fn joint_position(id: Handle, node: u64, v: &Vector3, out: &mut Vector3, _transform: bool) {
    *out = read(id, Field::Joint(node, [v.x, v.y, v.z]))
        .unwrap_or([f32::NAN; 3])
        .into()
}
pub fn check_dead_area(v: &Vector3) -> i32 {
    read(local(), Field::DeadArea([v.x, v.y, v.z])).unwrap_or(-1)
}
pub fn ray_check(id: Handle, a: &Vector2, b: &Vector2, _passable: bool) -> u64 {
    read(id, Field::Ray([a.x, a.y], [b.x, b.y])).unwrap_or(0)
}
pub mod queries {
    use super::*;
    use api::geometry::{Body, GuardBubble};
    pub fn fighter_body(id: Handle, _scale: f32) -> Body {
        read(id, Field::Body).unwrap_or(Body::Unknown)
    }
    pub fn fighter_grabs(id: Handle) -> Result<grabs::Snapshot, ()> {
        read::<Option<grabs::Snapshot>>(id, Field::Grabs)
            .flatten()
            .ok_or(())
    }
    pub fn guard_bubble(id: Handle) -> Option<GuardBubble> {
        read(id, Field::Guard).flatten()
    }
}
