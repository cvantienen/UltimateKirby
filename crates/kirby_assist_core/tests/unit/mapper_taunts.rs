use super::core_api;
use core_api::manual_controls::{DPAD_SIDES, DPAD_UP};

pub fn suppress_reserved_taunts(mapped_buttons: u32, consumed: u32) -> u32 {
    use core_api::shared::native_input::{MAPPED_TAUNT_DOWN, MAPPED_TAUNT_SIDES, MAPPED_TAUNT_UP};
    let bits_if = |condition: bool, bits| if condition { bits } else { 0 };
    mapped_buttons
        & !(bits_if(consumed & DPAD_SIDES != 0, MAPPED_TAUNT_SIDES)
            | bits_if(
                consumed & core_api::assistance::ledge_trap::DPAD_DOWN != 0,
                MAPPED_TAUNT_DOWN,
            )
            | bits_if(consumed & DPAD_UP != 0, MAPPED_TAUNT_UP))
}
