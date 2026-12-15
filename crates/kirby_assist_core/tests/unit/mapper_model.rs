//! Historical mapped-packet expectations for host regression tests only.
//! These fixtures cannot be imported by either production crate.
#![allow(dead_code)]
use super::core_api;
use core_api::manual_controls::{DPAD_SIDES, DPAD_UP};
use core_api::shared::native_input::*;
use core_api::shared::survival::tech_input::TechOutput;

const MAPPED_CSTICK_BUTTON: u32 = 0x80;

fn bits_if(condition: bool, bits: u32) -> u32 {
    if condition {
        bits
    } else {
        0
    }
}

pub fn mapped_sequence_cstick(buttons: u32, right: [f32; 2]) -> u32 {
    if right.map(mapped_stick_axis) == [0; 2] {
        buttons & !MAPPED_CSTICK_BUTTON
    } else {
        buttons
    }
}

pub fn mapped_automatic_actions(buttons: u32, requested: u32) -> u32 {
    let mut result = buttons;
    if requested & SEQUENCE_JUMP_BUTTONS != 0 {
        result = (result & !MAPPED_JUMP_MINI) | MAPPED_JUMP;
    } else {
        result &= !(MAPPED_JUMP | MAPPED_JUMP_MINI);
    }
    if requested & SEQUENCE_GUARD_INPUTS == 0 {
        result &= !(MAPPED_GUARD | MAPPED_GUARD_HOLD);
    }
    result
}

pub fn mapped_short_hop(buttons: u32, requested: bool) -> u32 {
    if requested && buttons & MAPPED_JUMP != 0 {
        buttons | MAPPED_JUMP_MINI
    } else {
        buttons
    }
}

pub fn mapped_attack_hold(buttons: u32, requested: bool) -> u32 {
    if requested {
        buttons | MAPPED_ATTACK_HOLD_BITS
    } else {
        buttons
    }
}

pub fn mapped_spacing_attack(buttons: u32, attack: bool, cstick: bool) -> u32 {
    let clean = buttons
        & !(MAPPED_ATTACK_HOLD_BITS
            | MAPPED_CSTICK_BUTTON
            | MAPPED_SPECIAL
            | MAPPED_GUARD
            | MAPPED_GUARD_HOLD
            | MAPPED_CATCH);
    mapped_attack_hold(clean, attack) | bits_if(attack && cstick, MAPPED_CSTICK_BUTTON)
}

pub fn mapped_spacing_input(
    buttons: u32,
    attack: bool,
    left: [f32; 2],
    right: [f32; 2],
) -> (u32, [f32; 2], [f32; 2]) {
    let attack = attack && buttons & (MAPPED_JUMP | MAPPED_JUMP_MINI) == 0;
    let cstick =
        attack && right.iter().all(|v| v.is_finite()) && right.iter().any(|v| v.abs() > 0.5);

    let left = if cstick {
        [right[0] * 0.5, right[1] * 0.5]
    } else {
        left
    };
    (
        mapped_spacing_attack(buttons, attack, cstick),
        left,
        if cstick { right } else { [0.; 2] },
    )
}

pub fn mapped_guard_release(buttons: u32) -> u32 {
    buttons & !(MAPPED_GUARD | MAPPED_GUARD_HOLD)
}

pub fn mapped_literal_buttons(buttons: u32, requested: u32) -> u32 {
    let mut mapped = buttons;

    if requested & MAPPER_A == 0 {
        mapped &= !MAPPED_ATTACK_HOLD_BITS;
    }
    if requested & MAPPER_B == 0 {
        mapped &= !MAPPED_SPECIAL;
    }

    if requested & SEQUENCE_GUARD_INPUTS == 0 {
        mapped &= !(MAPPED_GUARD | MAPPED_GUARD_HOLD);
    }

    let catch =
        requested & MAPPER_R != 0 || requested & (MAPPER_A | MAPPER_ZR) == (MAPPER_A | MAPPER_ZR);
    if !catch {
        mapped &= !MAPPED_CATCH;
    }
    mapped_attack_hold(mapped, requested & MAPPER_A != 0)
        | bits_if(requested & MAPPER_B != 0, MAPPED_SPECIAL)
        | bits_if(requested & MAPPER_R != 0, MAPPED_CATCH | MAPPED_GUARD)
        | bits_if(requested & MAPPER_ZR != 0, MAPPED_GUARD)
}

pub fn sequence_taunt_reservation(consumed: u32, requested: u32, owned: u32) -> u32 {
    let intentional = requested & owned & core_api::shared::native_input::MAPPER_DPAD_BUTTONS;
    let sides = if intentional & DPAD_SIDES != 0 {
        DPAD_SIDES
    } else {
        0
    };
    consumed & !(intentional | sides)
}

pub fn suppress_reserved_taunts(mapped_buttons: u32, consumed: u32) -> u32 {
    use core_api::shared::native_input::{MAPPED_TAUNT_DOWN, MAPPED_TAUNT_SIDES, MAPPED_TAUNT_UP};
    mapped_buttons
        & !(bits_if(consumed & DPAD_SIDES != 0, MAPPED_TAUNT_SIDES)
            | bits_if(
                consumed & core_api::policies::ledge_trap::DPAD_DOWN != 0,
                MAPPED_TAUNT_DOWN,
            )
            | bits_if(consumed & DPAD_UP != 0, MAPPED_TAUNT_UP))
}

pub fn mapped_guard(buttons: u32, output: TechOutput) -> u32 {
    use core_api::shared::native_input::{MAPPED_CATCH, MAPPED_GUARD, MAPPED_GUARD_HOLD};
    let buttons = if output.owns_guard {
        buttons & !(MAPPED_GUARD | MAPPED_GUARD_HOLD | MAPPED_CATCH)
    } else {
        buttons
    };
    if output.press {
        buttons | MAPPED_GUARD
    } else {
        buttons
    }
}
