//! World-space geometry copied from native collision volumes.
/// Bottom center and [half width, height, half depth] in world units.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BodyBounds {
    pub origin: [f32; 3],
    pub dimensions: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Body {
    Measured(BodyBounds),
    Unsupported,
    Inactive,
    Unknown,
}

impl Body {
    pub fn resolve(self, origin: [f32; 3], dimensions: [f32; 3]) -> Option<BodyBounds> {
        match self {
            Self::Measured(bounds) => Some(bounds),
            Self::Unsupported => Some(BodyBounds { origin, dimensions }),
            Self::Inactive | Self::Unknown => None,
        }
    }
}

/// World-space hitbox geometry shared by attack and projectile threat checks.
#[derive(Clone, Copy, Debug)]
pub struct Hitbox {
    /// First endpoint of the world-space hitbox segment.
    pub start: [f32; 3],
    /// Second endpoint of the world-space hitbox segment.
    pub end: [f32; 3],
    /// Hitbox radius in world units.
    pub radius: f32,
    /// Source world velocity in units/game frame; the sweep subtracts defender velocity.
    pub velocity: [f32; 2],
}

/// World coordinates supplied by native joint transforms; radius remains unscaled.
#[derive(Clone, Copy, Debug)]
pub struct NativeAttackWorldFacts {
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub unscaled_radius: f32,
    pub scale: f32,
    pub velocity: [f32; 2],
}

impl NativeAttackWorldFacts {
    /// Applies the existing radius scaling and validation; performs no game reads.
    pub fn derived_hitbox(self) -> Option<Hitbox> {
        let radius = self.unscaled_radius * self.scale;
        (self
            .start
            .iter()
            .chain(self.end.iter())
            .chain(self.velocity.iter())
            .all(|v| v.is_finite())
            && self.unscaled_radius.is_finite()
            && self.unscaled_radius > 0.
            && self.scale.is_finite()
            && (0.01..=10.).contains(&self.scale)
            && radius.is_finite()
            && radius > 0.
            && radius <= 100.)
            .then_some(Hitbox {
                start: self.start,
                end: self.end,
                radius,
                velocity: self.velocity,
            })
    }
}

/// The held guard is centered in world space. Expand the attack capsule
/// by the bubble radius, then sweep it against the moving center point.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GuardBubble {
    pub center: [f32; 3],
    pub radius: f32,
}
