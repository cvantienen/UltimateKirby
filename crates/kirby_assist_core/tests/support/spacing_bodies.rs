//! Supply measured poses to the same first-use spacing path used in gameplay.
use kirby_assist_core::shared::observations::{
    gameplay::{GameplayContext, Opponent}, projectile_geometry::BodyBounds,
};

pub fn measured(mut own: GameplayContext, target: Opponent) -> GameplayContext {
    let body = |[x, y]: [f32; 2], width| BodyBounds { origin: [x, y, 0.], dimensions: [width, 12., 2.] };
    own.grab_scale = Some(1.);
    own.spacing_self = Some(body(own.position, 6.5));
    own.spacing_body = Some((target.id, body(target.position, 5.), 0.));
    own
}
