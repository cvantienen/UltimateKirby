use super::*;

#[test]
fn coherent_and_crossed_counter_captures_finalize_only_matching_details() {
    let now = Instant::now();
    assert!(unsafe { pulse(true) }.is_none());
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), 1);
    let mut tick = Box::new(4u32);
    let pointer = (&mut *tick as *mut u32) as usize;
    COUNTER.store(pointer as u64, Ordering::Release);
    crate::TICK_POINTER.store(pointer, std::sync::atomic::Ordering::Relaxed);
    {
        let mut capture = CAPTURE.lock().unwrap();
        capture.active = Some(true);
        capture.generation = 1;
        capture.last_attempt = None;
        capture.clock = recorder::frame_clock::Clock::new();
        for value in 0..=4 {
            capture.clock.poll(Some(value), now - std::time::Duration::from_millis(17 * u64::from(4 - value)));
        }
    }
    let before = crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed);
    let sample = unsafe { pulse(true) }.unwrap();
    assert_eq!(sample.1, 4);
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 1);
    CAPTURE.lock().unwrap().clock = recorder::frame_clock::Clock::new();
    {
        let mut capture = CAPTURE.lock().unwrap();
        for value in 0..=4 {
            capture.clock.poll(Some(value), now - std::time::Duration::from_millis(17 * u64::from(4 - value)));
        }
    }
    // Advance to the next supplemental probe. Intervening base captures
    // must still finish and retain the controller packets.
    CAPTURE.lock().unwrap().update = super::super::recording::DETAIL_STRIDE;
    crate::CHANGE_TICK.set(true);
    assert!(unsafe { pulse(true) }.is_none());
    crate::CHANGE_TICK.set(false);
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 1);
    assert_eq!(crate::CROSSED.load(std::sync::atomic::Ordering::Relaxed), 1);
    // After capacity is exhausted the same global tick may be observed
    // repeatedly by the mapper and by individual fighter callbacks.
    {
        let mut capture = CAPTURE.lock().unwrap();
        capture.suspended = true;
        capture.clock = recorder::frame_clock::Clock::new();
        let at = Instant::now();
        for value in 1..=5 {
            capture.clock.poll(Some(value), at - std::time::Duration::from_millis(17 * u64::from(5 - value)));
        }
    }
    let before = CAPTURE.lock().unwrap().update;
    assert!(unsafe { pulse(true) }.is_none());
    assert!(unsafe { pulse(false) }.is_none());
    assert_eq!(CAPTURE.lock().unwrap().update, before + 1);
    COUNTER.store(0, Ordering::Release);
}
