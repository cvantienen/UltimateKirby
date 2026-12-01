#[test]
fn unified_transport_starts_once_after_a_valid_fighter_callback_only() {
    let _serial = SERIAL.lock().unwrap();
    reset_continuous();
    unsafe { continuous_sampler::start_after_validated_callback(std::ptr::null_mut()) };
    let mut invalid_controller_object = Box::new(Actor::new(0x2000_0001));
    unsafe {
        continuous_sampler::start_after_validated_callback(invalid_controller_object.object())
    };
    assert_eq!(with_world(|world| world.continuous_worker_start_count), 0);
    let fighter_callback_object = with_world(|world| world.actor.object());
    with_world(|world| world.continuous_ready = false);
    unsafe { continuous_sampler::start_after_validated_callback(fighter_callback_object) };
    assert_eq!(with_world(|world| world.continuous_worker_start_count), 0);
    with_world(|world| world.continuous_ready = true);
    diagnostics::continuous::FAIL_NEXT_START.store(true, std::sync::atomic::Ordering::Release);
    unsafe { continuous_sampler::start_after_validated_callback(fighter_callback_object) };
    unsafe { continuous_sampler::start_after_validated_callback(fighter_callback_object) };
    unsafe { continuous_sampler::start_after_validated_callback(fighter_callback_object) };
    assert_eq!(with_world(|world| world.continuous_worker_start_count), 2);
}
