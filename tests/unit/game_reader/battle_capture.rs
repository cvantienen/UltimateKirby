use super::*;

#[test]
fn coherent_and_crossed_counter_captures_finalize_only_matching_details() {
    unsafe { pulse(true, &mut Reader {tick: None}) };
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), 1);
    crate::frame_clock::TICK.set(Some(4));
    CAPTURE.with(|state| {
        let mut capture = state.borrow_mut();
        capture.active = Some(true);
        capture.generation = 1;
        capture.last_attempt = None;
        capture.accepted = None;
    });
    let before = crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed);
    unsafe { pulse(true, &mut Reader { tick: Some(4) }); }
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 1);
    CAPTURE.with(|state| state.borrow_mut().accepted = None);
    // Advance to the next supplemental probe. Intervening base captures
    // must still finish and retain the controller packets.
    CAPTURE.with(|state| state.borrow_mut().update = super::super::detail_stride());
    crate::CHANGE_TICK.set(true);
    unsafe { pulse(true, &mut Reader { tick: Some(4) }); }
    crate::CHANGE_TICK.set(false);
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 1);
    assert_eq!(crate::CROSSED.load(std::sync::atomic::Ordering::Relaxed), 1);
    // After capacity is exhausted the same global tick may be observed
    // repeatedly by the mapper and by individual fighter callbacks.
    CAPTURE.with(|state| {
        let mut capture = state.borrow_mut();
        capture.suspended = true;
        capture.accepted = None;
    });
    let before = CAPTURE.with(|state| state.borrow().update);
    unsafe { pulse(true, &mut Reader { tick: Some(5) }); }
    unsafe { pulse(false, &mut Reader { tick: Some(5) }); }
    assert_eq!(CAPTURE.with(|state| state.borrow().update), before + 1);
    crate::frame_clock::TICK.set(None);
}
