//! Fixed-size menu evidence, independent of text diagnostics and controller policy.
use crate::action_owner::Owner;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Indicators {
    pub available: bool,
    pub assistance_enabled: bool,
    pub selected: Option<Owner>,
    pub proposed: u32,
    pub safety: u8,
    pub delivered: bool,
    pub recipe: [u8; 32],
}

#[derive(Clone, Copy, Default)]
pub struct Page {
    pub enabled: bool,
    pub current: Indicators,
    pub transitions: [Option<Indicators>; 4],
}

static GENERATION: AtomicU64 = AtomicU64::new(0);
static PAGE: Mutex<Page> = Mutex::new(Page {
    enabled: false,
    current: Indicators {
        available: false,
        assistance_enabled: false,
        selected: None,
        proposed: 0,
        safety: 0,
        delivered: false,
        recipe: [0; 32],
    },
    transitions: [None; 4],
});

pub fn session() -> u64 {
    let generation = GENERATION.load(Ordering::Acquire);
    if generation & 1 != 0 {
        generation
    } else {
        0
    }
}

pub fn enabled() -> bool {
    session() != 0
}

pub fn toggle() -> bool {
    let Ok(mut page) = PAGE.try_lock() else {
        return false;
    };
    let generation = GENERATION.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
    *page = Page {
        enabled: generation & 1 != 0,
        ..Page::default()
    };
    true
}

pub fn publish(ticket: u64, indicators: Indicators) {
    if ticket == 0 || ticket != session() {
        return;
    }
    let Ok(mut page) = PAGE.try_lock() else {
        return;
    };
    if ticket != session() || page.current == indicators {
        return;
    }
    if (
        page.current.available,
        page.current.selected,
        page.current.safety,
        page.current.recipe,
    ) != (
        indicators.available,
        indicators.selected,
        indicators.safety,
        indicators.recipe,
    ) {
        page.transitions.rotate_right(1);
        page.transitions[0] = Some(indicators);
    }
    page.current = indicators;
}

pub fn clear() {
    if !enabled() {
        return;
    }
    if let Ok(mut page) = PAGE.try_lock() {
        if !enabled() {
            return;
        }
        GENERATION.fetch_add(2, Ordering::AcqRel);
        page.current = Indicators::default();
        page.transitions = [None; 4];
    }
}

pub fn page() -> Option<Page> {
    PAGE.try_lock().ok().map(|page| *page)
}

pub fn recipe_label(name: &str) -> [u8; 32] {
    let mut label = [0; 32];
    let mut end = name.len().min(31);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    for (out, byte) in label.iter_mut().zip(name.as_bytes()[..end].iter()) {
        *out = if *byte == 0 { b' ' } else { *byte };
    }
    label
}

pub fn mapped_delivery(
    requested: u32,
    stick: Option<[f32; 2]>,
    buttons: u32,
    left: [i8; 2],
) -> bool {
    use crate::native_input::*;
    let checks = [
        (MAPPER_A, MAPPED_ATTACK),
        (MAPPER_B, MAPPED_SPECIAL),
        (MAPPER_X | MAPPER_Y, MAPPED_JUMP),
        (MAPPER_R, MAPPED_CATCH),
        (MAPPER_ZL | MAPPER_ZR, MAPPED_GUARD | MAPPED_GUARD_HOLD),
    ];
    let known = checks.iter().fold(0, |mask, (raw, _)| mask | raw);
    if requested & !known != 0 {
        return false;
    }
    let button_match = requested != 0
        && checks
            .iter()
            .all(|(raw, native)| requested & raw == 0 || buttons & native != 0);
    let axis_match = stick.is_none_or(|desired| {
        desired.iter().zip(left).all(|(desired, actual)| {
            desired.is_finite() && (desired * 127.0 - actual as f32).abs() <= 2.0
        })
    });
    axis_match
        && (button_match
            || requested == 0
                && stick.is_some_and(|desired| desired.iter().any(|value| value.abs() > 0.08)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delivery_requires_matching_requested_buttons_and_axes() {
        use crate::native_input::*;
        assert!(!mapped_delivery(MAPPER_R, None, MAPPED_GUARD, [0, 0]));
        assert!(mapped_delivery(MAPPER_R, None, MAPPED_CATCH, [0, 0]));
        assert!(!mapped_delivery(
            MAPPER_A,
            Some([1.0, 0.0]),
            MAPPED_ATTACK,
            [0, 0]
        ));
        assert!(mapped_delivery(
            MAPPER_A,
            Some([1.0, 0.0]),
            MAPPED_ATTACK,
            [127, 0]
        ));
        assert!(!mapped_delivery(0, None, MAPPED_ATTACK, [0, 0]));
        assert!(!mapped_delivery(0, Some([f32::NAN, 0.0]), 0, [0, 0]));
        assert!(mapped_delivery(0, Some([-1.0, 0.0]), 0, [-127, 0]));
    }

    #[test]
    fn opt_in_bounded_transitions_and_stale_receipts() {
        assert!(!enabled());
        publish(
            0,
            Indicators {
                available: true,
                ..Indicators::default()
            },
        );
        assert!(!page().unwrap().current.available);
        toggle();
        let ticket = session();
        for selected in [
            Owner::Ledge,
            Owner::Counter,
            Owner::Reflect,
            Owner::Trip,
            Owner::Fair,
        ] {
            publish(
                ticket,
                Indicators {
                    available: true,
                    selected: Some(selected),
                    ..Indicators::default()
                },
            );
        }
        let before = page().unwrap();
        assert_eq!(before.transitions.iter().flatten().count(), 4);
        publish(
            ticket,
            Indicators {
                delivered: true,
                ..before.current
            },
        );
        assert_eq!(page().unwrap().transitions, before.transitions);
        toggle();
        assert_eq!(page().unwrap().current, Indicators::default());
        assert!(page().unwrap().transitions.iter().all(Option::is_none));
        toggle();
        publish(ticket, before.current);
        assert_eq!(page().unwrap().current, Indicators::default());
        let reset_ticket = session();
        clear();
        publish(reset_ticket, before.current);
        assert_eq!(page().unwrap().current, Indicators::default());
        toggle();
    }
}
