//! Pinned controller ownership-chain reads, shared with host-tested input helpers.
use super::MAPPER_SLOT_COUNT;
/// `MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
pub(super) const MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES: usize = 0x48;
/// `CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
pub(super) const CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES: usize = 0x118;
/// `INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
pub(super) const INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES: usize = 0x58;
/// `CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
pub(super) const CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES: usize = 8;
/// `INPUT_INDEX_FIELD_OFFSET_BYTES` is a configuration value used by the Smash runtime.
pub(super) const INPUT_INDEX_FIELD_OFFSET_BYTES: usize = 8;
/// `MINIMUM_NATIVE_POINTER_ADDRESS` is a configuration value used by the Smash runtime.
pub(super) const MINIMUM_NATIVE_POINTER_ADDRESS: usize = 0x1000;

/// Resolve the input-mapper index through the game's controller ownership chain.
/// A ControlModule's +8 field is NOT its controller index.
/// # Safety
/// `accessor` and every non-null pointer in this game-version-specific chain
/// must point to live, sufficiently large, aligned native allocations.
pub unsafe fn controller_index(accessor: *const u8) -> Option<i32> {
    if !native_pointer_address(accessor) {
        return None;
    }
    // Each step loads the pointer stored at an offset in the previous object.
    // add(offset) alone moves an address; read() follows the stored pointer.
    // A non-null pointer is still not proof of validity: native lifetime/version
    // checks remain the caller's responsibility, as documented in Safety above.
    let control = read_native_pointer(
        accessor,
        MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES,
    )?;
    let first = read_native_pointer(control, CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES)?;
    let second = read_native_pointer(first, INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES)?;
    let input = read_native_pointer(second, CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES)?;
    let index = input
        .add(INPUT_INDEX_FIELD_OFFSET_BYTES)
        .cast::<i32>()
        .read();
    (0..MAPPER_SLOT_COUNT).contains(&index).then_some(index)
}

/// Follow the pointer stored `offset` bytes into `object`; same safety contract
/// as `controller_index`.
unsafe fn read_native_pointer(object: *const u8, offset: usize) -> Option<*const u8> {
    let pointer = object.add(offset).cast::<*const u8>().read();
    native_pointer_address(pointer).then_some(pointer)
}

// These checks reject null, small sentinel and misaligned addresses. They do
// NOT prove mapped memory or object lifetime; callers must validate the live
// native callback identity/readiness before entering this chain.
/// Determines whether the `native_pointer_address` condition holds.
/// Checks whether native pointer address.
fn native_pointer_address(pointer: *const u8) -> bool {
    let address = pointer as usize;
    address >= MINIMUM_NATIVE_POINTER_ADDRESS
        && address.is_multiple_of(std::mem::align_of::<usize>())
}
