use crate::grabs::Snapshot;
use kirby_assist_core::assistance::spot_dodge::GrabForecast;
use kirby_assist_core::shared::observations::projectile_geometry::BodyBounds;

pub trait Forecast {
    fn confirmed_inactive(&self) -> bool;
    fn forecast(
        &self,
        velocity: [f32; 2],
        defender: impl FnOnce() -> Option<(BodyBounds, [f32; 2])>,
    ) -> GrabForecast;
}

impl Forecast for Snapshot {
    fn confirmed_inactive(&self) -> bool {
        self.count > 0 && self.slots.get(..self.count).is_some_and(|slots| {
            slots.iter().all(|slot| slot.is_some_and(|grab| !grab.active && !grab.suppressed))
        })
    }

    /// Grab collision endpoints and radius are already in world units.
    fn forecast(
        &self,
        velocity: [f32; 2],
        defender: impl FnOnce() -> Option<(
            kirby_assist_core::shared::observations::projectile_geometry::BodyBounds,
            [f32; 2],
        )>,
    ) -> kirby_assist_core::assistance::spot_dodge::GrabForecast {
        use kirby_assist_core::assistance::spot_dodge::GrabForecast::*;
        use kirby_assist_core::shared::observations::projectile_geometry::{body_contact, Hitbox};
        let Some(slots) = self.slots.get(..self.count) else { return NoContact };
        if slots.iter().flatten().any(|g| g.suppressed) {
            return NoContact;
        }
        if !slots.iter().flatten().any(|g| g.active) {
            return NoContact;
        }
        let Some((body, own_velocity)) = defender() else {
            return NoContact;
        };
        let mut earliest: Option<f32> = None;
        for grab in slots
            .iter()
            .flatten()
            .filter(|g| g.active && g.situation_mask & 1 != 0)
        {
            let Some((start, end, radius)) = grab.geometry else {
                continue;
            };
            let hit = Hitbox {
                start,
                end,
                radius,
                velocity,
            };
            if let Some(time) = body_contact(
                hit,
                body.origin,
                own_velocity,
                body.dimensions,
                kirby_assist_core::config::fighter::MAX_GRAB_DODGE_LOOKAHEAD_FRAMES,
                [None; 2],
            ) {
                earliest = Some(earliest.map_or(time, |old| old.min(time)));
            }
        }
        earliest.map_or(NoContact, Contact)
    }
}
