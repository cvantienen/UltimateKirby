//! The native controller-memory layout and four-word button-history helpers.
//!
//! `repr(C)`, padding, field order and offset checks describe Smash's ABI (the
//! memory contract with the game). Treat them differently from ordinary Rust
//! structs: moving this code does not permit changing that layout.
//! This reader only copies the physical fields and the game's mapped output.
use game_reader_api::input::{local_player_for_npad, MAPPER_SLOT_COUNT};
use std::ffi::c_void;
#[cfg(not(test))]
pub(crate) use game_reader_api::controller_layout::CallbackGuard;

/// Byte offset of the controller pointer inside the mapper wrapper.
const CONTROLLER_POINTER_OFFSET_BYTES: usize = 0x10;
pub(crate) use game_reader_api::{controller_layout::Controller, MappedInputs};

/// Loads the controller pointer stored at the wrapper's pinned offset.
/// # Safety
/// `wrapper` must point to a readable native wrapper using the documented layout.
pub(crate) unsafe fn controller_from_wrapper(wrapper: *mut c_void) -> *mut Controller {
    wrapper.cast::<u8>().add(CONTROLLER_POINTER_OFFSET_BYTES).cast::<*mut Controller>().read()
}

/// Checks the local controller against the configured player-to-mapper route.
/// # Safety
/// `wrapper` must point to a readable native wrapper for the pinned game ABI.
pub(crate) unsafe fn selected_controller(
    wrapper: *mut c_void,
    index: i32,
    player_index: u32,
) -> Option<*mut Controller> {
    let (controller, player) = local_controller(wrapper, index)?;
    (player == player_index).then_some(controller)
}

/// Returns the physical pad and its local player number without assigning a fighter.
/// # Safety
/// The callback must supply a readable wrapper for the pinned mapper ABI.
pub(crate) unsafe fn local_controller(wrapper: *mut c_void, index: i32) -> Option<(*mut Controller, u32)> {
    if wrapper.is_null()
        || !wrapper.cast::<*mut Controller>().is_aligned()
        || !(0..MAPPER_SLOT_COUNT).contains(&index)
    {
        return None;
    }
    #[cfg(target_os = "switch")]
    if !super::memory::readable(wrapper as usize, CONTROLLER_POINTER_OFFSET_BYTES + size_of::<usize>()) {
        return None;
    }
    let controller = controller_from_wrapper(wrapper);
    if controller.is_null() || !controller.is_aligned() {
        return None;
    }
    #[cfg(target_os = "switch")]
    if !super::memory::query(controller as usize).is_some_and(|m| {
        m.permissions == 3 && m.contains(controller as usize, size_of::<Controller>())
    }) {
        return None;
    }
    Some((controller, local_player_for_npad((*controller).npad)?))
}

const _: () = {
    assert!(std::mem::size_of::<MappedInputs>() == 8);
    assert!(std::mem::offset_of!(MappedInputs, buttons) == 0);
};

pub(crate) fn valid_output(output: *const c_void) -> bool {
    if output.is_null() || !output.cast::<MappedInputs>().is_aligned() {
        return false;
    }
    #[cfg(target_os = "switch")]
    if !super::memory::readable(output as usize, size_of::<MappedInputs>()) {
        return false;
    }
    true
}

/// Reads the native connection byte without changing its interpretation.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn connected(controller: *mut Controller) -> u8 {
    (*controller).connected
}

/// Copies the current native mapper result without retaining a native borrow.
/// # Safety
/// `output` must point to a readable, aligned native mapper result during the copy.
pub(crate) unsafe fn mapped_inputs(output: *const c_void) -> MappedInputs {
    *output.cast::<MappedInputs>()
}
