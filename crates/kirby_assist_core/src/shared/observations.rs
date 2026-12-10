//! Observation contracts passed from the game adapter to policies.

pub mod battle_objects;

pub mod gameplay;
pub mod observation;
pub(crate) mod projectile_geometry;
pub use projectile_geometry::NativeAttackWorldFacts;
pub mod state;
