//! Diagnostic active-item indexing through native ItemManager exports.
//! This enumerates items only, not every weapon or stage object.
use super::{memory, native};
use std::sync::OnceLock;

const CAPACITY: usize = 32;
struct Api {
    slot: usize,
    count: unsafe extern "C" fn(*const native::Object) -> usize,
    item: unsafe extern "C" fn(*const native::Object, u64) -> *const native::Object,
    accessor: unsafe extern "C" fn(*const native::Object) -> u64,
}
static API: OnceLock<Api> = OnceLock::new();

unsafe fn symbol(name: &[u8]) -> Option<usize> {
    let mut address = 0;
    skyline::nn::ro::LookupSymbol(&mut address, name.as_ptr());
    (address != 0).then_some(address)
}

pub(crate) fn init() {
    unsafe {
        let Some(slot) = symbol(b"_ZN3lib9SingletonIN3app11ItemManagerEE9instance_E\0") else {
            return;
        };
        let Some(count) = symbol(
            b"_ZN3app8lua_bind44ItemManager__get_num_of_active_item_all_implEPNS_11ItemManagerE\0",
        ) else {
            return;
        };
        let Some(item) =
            symbol(b"_ZN3app8lua_bind33ItemManager__get_active_item_implEPNS_11ItemManagerEm\0")
        else {
            return;
        };
        let Some(accessor) =
            symbol(b"_ZN3app8lua_bind31Item__item_module_accessor_implEPNS_4ItemE\0")
        else {
            return;
        };
        if slot % 8 != 0
            || !memory::readable(slot, 8)
            || [count, item, accessor]
                .into_iter()
                .any(|a| a % 4 != 0 || !memory::readable(a, 4))
        {
            return;
        }
        let _ = API.set(Api {
            slot,
            count: std::mem::transmute(count),
            item: std::mem::transmute(item),
            accessor: std::mem::transmute(accessor),
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    Unsupported,
    Unreadable,
    Capacity,
    InvalidIdentity,
    Changed,
}

unsafe fn manager(api: &Api) -> Option<*const native::Object> {
    let mut data = [0; 8];
    if !memory::copy(api.slot, &mut data) {
        return None;
    }
    let address = usize::from_le_bytes(data);
    (address >= 0x10000 && address % 8 == 0 && memory::readable(address, 8))
        .then_some(address as *const native::Object)
}

/// # Safety
/// Caller must exclude native mutation and teardown during enumeration.
pub unsafe fn collect() -> Result<[Option<u32>; CAPACITY], ReadError> {
    let api = API.get().ok_or(ReadError::Unsupported)?;
    let manager = manager(api).ok_or(ReadError::Unreadable)?;
    let count = (api.count)(manager);
    if count > CAPACITY {
        return Err(ReadError::Capacity);
    }
    let mut ids = [None; CAPACITY];
    for index in 0..count {
        let item = (api.item)(manager, index as u64);
        if !native::object_pointer_aligned(item as *mut native::Object)
            || !memory::readable(item as usize, 8)
        {
            return Err(ReadError::InvalidIdentity);
        }
        let accessor = (api.accessor)(item) as *mut native::Object;
        if !native::object_pointer_aligned(accessor) || !memory::readable(accessor as usize, 12) {
            return Err(ReadError::InvalidIdentity);
        }
        let id = native::battle_object_id(accessor);
        if id >> 28 != 4
            || !native::is_active(id)
            || native::module_accessor(id) != accessor
            || ids[..index].contains(&Some(id))
        {
            return Err(ReadError::InvalidIdentity);
        }
        ids[index] = Some(id);
        if (api.item)(manager, index as u64) != item
            || (api.accessor)(item) as *mut native::Object != accessor
            || !native::is_active(id)
            || native::module_accessor(id) != accessor
            || native::battle_object_id(accessor) != id
        {
            return Err(ReadError::Changed);
        }
    }
    if self::manager(api) != Some(manager) || (api.count)(manager) != count {
        return Err(ReadError::Changed);
    }
    Ok(ids)
}
