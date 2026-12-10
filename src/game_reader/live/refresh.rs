//! Reader-owned local route refresh; the mapper invokes it after physical sampling.
use super::*;
pub(crate) unsafe fn refresh_selected_fighter(index: i32) {
    if !(0..kirby_assist_core::shared::native_input::MAPPER_SLOT_COUNT).contains(&index) {
        return;
    }
    let candidate = STATE.try_lock().ok().and_then(|state| {
        (state.session_route.mapping_index == Some(index))
            .then_some(state.session_route.human_routes[index as usize])
            .flatten()
            .filter(|(_, seen)| seen.elapsed() < SESSION_OBSERVATION_GAP)
            .map(|(id, _)| id)
    });
    let Some(id) = candidate else {
        return;
    };
    let object = if game::is_active(id) {
        game::module_accessor(id)
    } else {
        std::ptr::null_mut()
    };
    let valid_route = game::object_pointer_aligned(object)
        && game::battle_object_id(object) == id
        && controller_index(object.cast()) == Some(index)
        && human_fighter(object);
    if valid_route {
        observation::observe_fighter(object, false);
    } else if let Ok(mut state) = STATE.try_lock() {
        if state.session_route.mapping_index == Some(index) {
            LOCAL_PARTICIPANT.store(false, Ordering::Release);
            attack_sources::clear();
            state.cancel();
            state.session_route.associated_object = None;
            state.session_route.human_routes[index as usize] = None;
        }
    }
}
