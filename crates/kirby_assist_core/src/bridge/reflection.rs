//! Reserved ABI v2 reflection fields. No input policy uses these payloads.
use crate::shared::timing::AnimationSample;
use crate::shared::observations::projectiles::ProjectileKey;

const ATTEMPT_MEMORY: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Config {
    pub startup: f32,
    pub margin: f32,
    pub input_delay: u8,
    pub half_width: f32,
    pub height: f32,
    pub half_depth: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Threat {
    pub id: u32,
    pub generation: u32,
    pub in_frames: f32,
    pub direction: f32,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Context {
    pub kind: i32,
    pub situation: i32,
    pub facing: f32,
    pub can_special: bool,
    pub gauge: f32,
    pub stopped: bool,
    pub animation: AnimationSample,
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct ReflectionTargets {
    pub tracked: Option<ProjectileKey>,
    attempted: [Option<ProjectileKey>; ATTEMPT_MEMORY],
    recovering: bool,
}
