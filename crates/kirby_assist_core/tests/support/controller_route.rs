// Only these test fixtures own the pointed-to allocations.
pub unsafe fn controller_index(accessor: *const u8) -> Option<i32> {
    game_reader_api::input::controller_index(accessor as usize, |address, bytes| {
        std::ptr::copy_nonoverlapping(address as *const u8, bytes.as_mut_ptr(), bytes.len());
        true
    })
}
