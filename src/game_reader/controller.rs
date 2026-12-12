//! The native controller-memory layout and four-word button-history helpers.
//!
//! `repr(C)`, padding, field order and offset checks describe Smash's ABI (the
//! memory contract with the game). Treat them differently from ordinary Rust
//! structs: moving this code does not permit changing that layout.
//! The mapper hook saves these fields, temporarily overlays them, and restores
//! them after native mapping. This file does not decide which tool wins.
//! Technical: Models the pinned controller prefix and copies/restores input data
//! around the native mapping call.
//! Plain English: It temporarily applies assistance while keeping the player's
//! actual controller state intact.
use kirby_assist_core::shared::native_input::selected_controller_mapper;
use kirby_assist_core::shared::native_input::ButtonTrace;
use kirby_assist_core::shared::native_input::MAPPER_SLOT_COUNT;
use std::{
    ffi::c_void,
    sync::atomic::{AtomicBool, Ordering},
};

/// Prevents nested native callbacks from entering shared policy state.
pub(crate) struct CallbackGuard<'a>(&'a AtomicBool);

impl<'a> CallbackGuard<'a> {
    pub(crate) fn acquire(busy: &'a AtomicBool) -> Option<Self> {
        busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self(busy))
    }
}

impl Drop for CallbackGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(crate) fn apply_output_adjustments(
    mapped: &mut MappedInputs,
    adjustments: &kirby_assist_core::shared::native_input::MapperOutputAdjustments,
) {
    let (buttons, left, right) = adjustments.apply(
        mapped.buttons,
        [mapped.left_x, mapped.left_y],
        [mapped.right_x, mapped.right_y],
    );
    mapped.buttons = buttons;
    [mapped.left_x, mapped.left_y] = left;
    [mapped.right_x, mapped.right_y] = right;
}

/// Byte offset of the controller pointer inside the mapper wrapper.
const CONTROLLER_POINTER_OFFSET_BYTES: usize = 0x10;
/// Size of the opaque native gyro/repeat prefix.
const CONTROLLER_GYRO_REPEAT_BYTES: usize = 0x58;
/// Size of the native controller color/flag byte group.
const CONTROLLER_COLOR_FLAGS_BYTES: usize = 0x17;
/// Number of trailing native flag bytes before the NPad ID.
const CONTROLLER_TRAILING_FLAGS_BYTES: usize = 8;
/// Number of auto-repeat words represented by the native prefix.
const CONTROLLER_AUTOREPEAT_WORDS: usize = 3;
/// Expected byte offset of the current held-button word.
const CONTROLLER_CURRENT_BUTTONS_OFFSET_BYTES: usize = 8;
/// Expected byte offset of the previous held-button word.
const CONTROLLER_PREVIOUS_BUTTONS_OFFSET_BYTES: usize = 0xc;
/// Expected byte offset of the left-stick X value.
const CONTROLLER_LEFT_STICK_X_OFFSET_BYTES: usize = 0x10;
/// Expected byte offset of the left-stick Y value.
const CONTROLLER_LEFT_STICK_Y_OFFSET_BYTES: usize = 0x14;
/// Expected byte offset of the left-trigger value.
const CONTROLLER_LEFT_TRIGGER_OFFSET_BYTES: usize = 0x18;
/// Expected byte offset of the right-stick X value.
const CONTROLLER_RIGHT_STICK_X_OFFSET_BYTES: usize = 0x20;
/// Expected byte offset of the right-stick Y value.
const CONTROLLER_RIGHT_STICK_Y_OFFSET_BYTES: usize = 0x24;
/// Expected byte offset of the right-trigger value.
const CONTROLLER_RIGHT_TRIGGER_OFFSET_BYTES: usize = 0x28;
/// Expected byte offset of the native just-pressed mask.
const CONTROLLER_JUST_DOWN_OFFSET_BYTES: usize = 0x88;
/// Expected byte offset of the native just-released mask.
const CONTROLLER_JUST_RELEASE_OFFSET_BYTES: usize = 0x8c;
/// Expected byte offset of native auto-repeat history.
const CONTROLLER_AUTOREPEAT_OFFSET_BYTES: usize = 0x90;
/// Expected byte offset of the native controller-style field.
const CONTROLLER_STYLE_OFFSET_BYTES: usize = 0x9c;
/// Expected byte offset of the native connection flag.
const CONTROLLER_CONNECTED_OFFSET_BYTES: usize = 0xbb;
/// Expected byte offset of the native NPad identifier.
const CONTROLLER_NPAD_OFFSET_BYTES: usize = 0xc4;
/// Expected native result size for `MappedInputs`.
const MAPPED_INPUTS_SIZE_BYTES: usize = 8;
/// Expected byte offset of mapped button bits.
const MAPPED_INPUTS_BUTTONS_OFFSET_BYTES: usize = 0;

/// Pinned Controller prefix: overlay button words, stick floats, and affected
/// repeat flags as requested by the active tool. Restore them after mapping.
#[repr(C)]
/// Padding fields are intentional: they preserve offsets of later native fields.
/// Do not remove padding or reorder fields as a normal Rust refactor would.
/// Native controller memory prefix pinned to the game ABI.
pub(crate) struct Controller {
    /// Native vtable pointer at byte offset zero.
    pub(crate) vtable: usize,
    /// Current held-button bitfield.
    pub(crate) current_buttons: u32,
    /// Previous poll's held-button bitfield.
    pub(crate) previous_buttons: u32,
    /// Left-stick horizontal axis in the native controller layout.
    pub(crate) left_stick_x: f32,
    /// Left-stick vertical axis in the native controller layout.
    pub(crate) left_stick_y: f32,
    /// Left analog-trigger value.
    pub(crate) left_trigger: f32,
    /// Padding word preserving the pinned right-stick offset.
    pub(crate) left_padding: u32,
    /// Right-stick horizontal axis in the native controller layout.
    pub(crate) right_stick_x: f32,
    /// Right-stick vertical axis in the native controller layout.
    pub(crate) right_stick_y: f32,
    /// Right analog-trigger value.
    pub(crate) right_trigger: f32,
    /// Padding word preserving the pinned native field offsets.
    pub(crate) right_padding: u32,
    // Rest of the native gyro/repeat prefix remains untouched.
    /// Opaque native gyro/repeat bytes between analog inputs and edge history.
    pub(crate) sticks_gyro_repeat: [u8; CONTROLLER_GYRO_REPEAT_BYTES],
    /// Buttons newly pressed in the current poll.
    pub(crate) just_down: u32,
    /// Buttons released in the current poll.
    pub(crate) just_release: u32,
    /// Native auto-repeat history words.
    pub(crate) autorepeat: [u32; CONTROLLER_AUTOREPEAT_WORDS],
    /// Native controller style identifier.
    pub(crate) style: u32,
    /// Native controller/player ID value.
    pub(crate) controller_id: u32,
    /// Opaque native color and flag bytes.
    pub(crate) colors_and_flags: [u8; CONTROLLER_COLOR_FLAGS_BYTES],
    /// Native connected-state byte.
    pub(crate) connected: u8,
    /// Opaque trailing flag bytes before the NPad identifier.
    pub(crate) trailing_flags: [u8; CONTROLLER_TRAILING_FLAGS_BYTES],
    /// Native NPad identifier used to validate the controller route.
    pub(crate) npad: u32,
}
// Compile-time checks catch mistakes in OUR declared layout. They cannot prove
// that an unknown/new game executable uses that same layout.
const _: () = {
    assert!(
        std::mem::offset_of!(Controller, current_buttons)
            == CONTROLLER_CURRENT_BUTTONS_OFFSET_BYTES
    );
    assert!(
        std::mem::offset_of!(Controller, previous_buttons)
            == CONTROLLER_PREVIOUS_BUTTONS_OFFSET_BYTES
    );
    assert!(std::mem::offset_of!(Controller, left_stick_x) == CONTROLLER_LEFT_STICK_X_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, left_stick_y) == CONTROLLER_LEFT_STICK_Y_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, left_trigger) == CONTROLLER_LEFT_TRIGGER_OFFSET_BYTES);
    assert!(
        std::mem::offset_of!(Controller, right_stick_x) == CONTROLLER_RIGHT_STICK_X_OFFSET_BYTES
    );
    assert!(
        std::mem::offset_of!(Controller, right_stick_y) == CONTROLLER_RIGHT_STICK_Y_OFFSET_BYTES
    );
    assert!(
        std::mem::offset_of!(Controller, right_trigger) == CONTROLLER_RIGHT_TRIGGER_OFFSET_BYTES
    );
    assert!(std::mem::offset_of!(Controller, just_down) == CONTROLLER_JUST_DOWN_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, just_release) == CONTROLLER_JUST_RELEASE_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, autorepeat) == CONTROLLER_AUTOREPEAT_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, style) == CONTROLLER_STYLE_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, connected) == CONTROLLER_CONNECTED_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, npad) == CONTROLLER_NPAD_OFFSET_BYTES);
};

/// Reads the native wrapper's controller pointer. The caller checks that the
/// wrapper is non-null and valid for this pinned layout before calling.
/// Loads the controller pointer stored at the wrapper's pinned offset.
/// # Safety
/// `wrapper` must point to a readable native wrapper using the documented layout.
pub(crate) unsafe fn controller_from_wrapper(wrapper: *mut c_void) -> *mut Controller {
    wrapper
        .cast::<u8>()
        .add(CONTROLLER_POINTER_OFFSET_BYTES)
        .cast::<*mut Controller>()
        .read()
}

/// Selects the appropriate controller based on the wrapper, index, and player index.
/// Bounds-checks the mapper slot and validates the wrapper's controller
/// against the configured player-to-mapper route.
/// # Safety
/// `wrapper` must point to a readable native wrapper for the pinned game ABI.
pub(crate) unsafe fn selected_controller(
    wrapper: *mut c_void,
    index: i32,
    player_index: u32,
) -> Option<*mut Controller> {
    if wrapper.is_null()
        || !wrapper.cast::<*mut Controller>().is_aligned()
        || !(0..MAPPER_SLOT_COUNT).contains(&index)
    {
        return None;
    }
    let controller = local_controller(wrapper, index)?;
    (selected_controller_mapper(player_index, (*controller).npad, index) == Some(index))
        .then_some(controller)
}

/// Validates a local NPad packet without assigning a fighter or configured player.
/// # Safety
/// The callback must supply a readable wrapper for the pinned mapper ABI.
pub(crate) unsafe fn local_controller(wrapper: *mut c_void, index: i32) -> Option<*mut Controller> {
    if wrapper.is_null() || !wrapper.cast::<*mut Controller>().is_aligned()
        || !(0..MAPPER_SLOT_COUNT).contains(&index) { return None; }
    let controller = controller_from_wrapper(wrapper);
    if controller.is_null() || !controller.is_aligned() { return None; }
    let npad = (*controller).npad;
    ((0..8).contains(&npad)
        || npad == kirby_assist_core::shared::native_input::HANDHELD_NPAD_ID).then_some(controller)
}

/// Stores the state of a controller for later restoration, including button traces, stick positions, and trigger values.
/// Owns a snapshot of all input fields temporarily overwritten by mapping.
pub(crate) struct ControllerRestore {
    /// Native controller pointer whose temporary overlay must be reverted.
    pub(crate) controller: *mut Controller,
    /// Copied held/previous/pressed/released button history.
    pub(crate) physical: ButtonTrace,
    /// Copied left-stick X/Y values.
    pub(crate) stick: [f32; 2],
    /// Copied right-stick X/Y values.
    pub(crate) right_stick: [f32; 2],
    /// First auto-repeat history word changed by the overlay.
    pub(crate) autorepeat: u32,
    /// Copied left/right analog trigger values.
    pub(crate) triggers: [f32; 2],
}

impl ControllerRestore {
    /// Restores the controller to the previously saved state.
    /// Writes the owned snapshot back to each overlaid native input field.
    /// # Safety
    /// The controller pointer must still refer to the same live native controller.
    pub(crate) unsafe fn restore(self) {
        let controller = self.controller;
        write_trace(controller, self.physical);
        (*controller).left_stick_x = self.stick[0];
        (*controller).left_stick_y = self.stick[1];
        (*controller).right_stick_x = self.right_stick[0];
        (*controller).right_stick_y = self.right_stick[1];
        (*controller).autorepeat[0] = self.autorepeat;
        (*controller).left_trigger = self.triggers[0];
        (*controller).right_trigger = self.triggers[1];
    }
}

pub(crate) unsafe fn consume_menu_input(
    controller: *mut Controller,
    consumed: u32,
) -> Option<ControllerRestore> {
    if consumed == 0 {
        return None;
    }
    let physical = trace(controller);
    let saved = ControllerRestore {
        controller,
        physical,
        stick: [(*controller).left_stick_x, (*controller).left_stick_y],
        right_stick: [(*controller).right_stick_x, (*controller).right_stick_y],
        autorepeat: (*controller).autorepeat[0],
        triggers: [(*controller).left_trigger, (*controller).right_trigger],
    };
    write_trace(
        controller,
        ButtonTrace {
            held: physical.held & !consumed,
            previous: physical.previous & !consumed,
            pressed: physical.pressed & !consumed,
            released: physical.released & !consumed,
        },
    );
    (*controller).autorepeat[0] &= !consumed;
    Some(saved)
}

/// Pinned MappedInputs result (common/input.rs). The post-map filter clears
/// reserved taunts which may otherwise survive native repeat/history handling.
#[repr(C)]
/// Native mapper result layout copied from the pinned input ABI.
#[derive(Clone, Copy)]
pub(crate) struct MappedInputs {
    /// Mapped canonical button bitfield returned by the native mapper.
    pub(crate) buttons: u32,
    /// Mapped left-stick horizontal axis.
    pub(crate) left_x: i8,
    /// Mapped left-stick vertical axis.
    pub(crate) left_y: i8,
    /// Mapped right-stick horizontal axis.
    pub(crate) right_x: i8,
    /// Mapped right-stick vertical axis.
    pub(crate) right_y: i8,
}
const _: () = {
    assert!(std::mem::size_of::<MappedInputs>() == MAPPED_INPUTS_SIZE_BYTES);
    assert!(std::mem::offset_of!(MappedInputs, buttons) == MAPPED_INPUTS_BUTTONS_OFFSET_BYTES);
};

/// Copies the four physical button words before changing any of them.
/// Reads the held, previous, pressed, and released native button masks.
/// # Safety
/// `controller` must point to a valid controller with the pinned layout.
pub(crate) unsafe fn trace(controller: *const Controller) -> ButtonTrace {
    ButtonTrace {
        held: (*controller).current_buttons,
        previous: (*controller).previous_buttons,
        pressed: (*controller).just_down,
        released: (*controller).just_release,
    }
}
/// Writes a complete, consistent button history; changing only held would leave
/// new-press/release queries inconsistent with what the mapper sees.
/// Writes all four related button masks from one trace.
/// # Safety
/// `controller` must point to a writable controller with the pinned layout.
pub(crate) unsafe fn write_trace(controller: *mut Controller, buttons: ButtonTrace) {
    (*controller).current_buttons = buttons.held;
    (*controller).previous_buttons = buttons.previous;
    (*controller).just_down = buttons.pressed;
    (*controller).just_release = buttons.released;
}

/// Reads the native connection byte without changing its interpretation.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn connected(controller: *mut Controller) -> u8 {
    (*controller).connected
}

/// Reads physical left-stick axes at the caller's existing sampling point.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn left_stick(controller: *mut Controller) -> [f32; 2] {
    [(*controller).left_stick_x, (*controller).left_stick_y]
}

/// Reads physical right-stick axes at the caller's existing sampling point.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn right_stick(controller: *mut Controller) -> [f32; 2] {
    [(*controller).right_stick_x, (*controller).right_stick_y]
}

/// Reads physical analog-trigger axes at the caller's existing sampling point.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn triggers(controller: *mut Controller) -> [f32; 2] {
    [(*controller).left_trigger, (*controller).right_trigger]
}

/// Reads the first native auto-repeat word used by the existing overlay.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn autorepeat(controller: *mut Controller) -> u32 {
    (*controller).autorepeat[0]
}

/// Copies the current native mapper result without retaining a native borrow.
/// # Safety
/// `output` must point to a readable, aligned native mapper result during the copy.
pub(crate) unsafe fn mapped_inputs(output: *const c_void) -> MappedInputs {
    *output.cast::<MappedInputs>()
}

/// Preserves the existing native auto-repeat read-modify-write operation.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn clear_autorepeat(controller: *mut Controller, mask: u32) {
    (*controller).autorepeat[0] &= !mask;
}

/// Preserves the existing post-map reserved-taunt read-modify-write operation.
/// # Safety
/// `output` must be a live, aligned native mapper result.
pub(crate) unsafe fn suppress_mapped_taunts(output: *mut c_void, reserved: u32) {
    let mapped = output.cast::<MappedInputs>();
    (*mapped).buttons = kirby_assist_core::manual_controls::suppress_reserved_taunts(
        (*mapped).buttons, reserved,
    );
}
