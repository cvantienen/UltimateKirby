/// Runtime Smash data carried by `LedgeSpot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeSpot {
    pub edge: [f32; 2],
    pub inward: f32,
}
