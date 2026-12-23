use super::*;

#[test]
fn coherent_and_crossed_counter_captures_finalize_only_matching_details() {
    unsafe { pulse(true, &mut Reader {tick: None}) };
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), 1);
    crate::frame_clock::TICK.set(Some(4));
    // A real counter during clock warm-up is evidence, never a cache key.
    unsafe { pulse(true, &mut Reader { tick: None }); }
    assert_eq!(crate::recorder::LAST_COUNTER.get(), (None, Some(4)));
    let accepted = crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed);
    unsafe { pulse(true, &mut Reader { tick: None }); }
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), accepted + 1);
    CAPTURE.with(|state| {
        let mut capture = state.borrow_mut();
        capture.active = Some(true);
        capture.generation = 1;
        capture.accepted = None;
    });
    let before = crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed);
    crate::reader::CHANGING.set(true);
    unsafe { pulse(true, &mut Reader { tick: Some(4) }); }
    CAPTURE.with(|state| assert_eq!(state.borrow().accepted, None));
    crate::reader::CHANGING.set(false);
    let before = before + 1;
    unsafe { pulse(true, &mut Reader { tick: Some(4) }); }
    CAPTURE.with(|state| assert_eq!(state.borrow().accepted, Some(4)));
    unsafe { pulse(true, &mut Reader { tick: Some(4) }); }
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 1);
    CAPTURE.with(|state| state.borrow_mut().accepted = None);
    crate::CHANGE_TICK.set(true);
    unsafe { pulse(true, &mut Reader { tick: Some(4) }); }
    crate::CHANGE_TICK.set(false);
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 1);
    assert_eq!(crate::CROSSED.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(packet_fence(), None);
    crate::recorder::FULL.set(true);
    unsafe { pulse(true, &mut Reader { tick: Some(5) }); }
    crate::recorder::FULL.set(false);
    unsafe { pulse(false, &mut Reader { tick: Some(5) }); }
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 1);
    crate::frame_clock::TICK.set(Some(6));
    unsafe { pulse(true, &mut Reader { tick: Some(6) }); }
    assert_eq!(crate::FINISHED.load(std::sync::atomic::Ordering::Relaxed), before + 2);
    // A transient unknown phase closes the packet fence. A settled callback on
    // the same tick must be allowed to establish a new valid fence.
    assert!(packet_fence().is_some());
    crate::live::observations::ACTIVE.set(None);
    unsafe { pulse(false, &mut Reader { tick: Some(6) }); }
    assert_eq!(packet_fence(), None);
    crate::live::observations::ACTIVE.set(Some(true));
    unsafe { pulse(true, &mut Reader { tick: Some(6) }); }
    assert!(packet_fence().is_some());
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
    // An unknown phase at the end never produces a fabricated fighter sample.
    // Report the final unread IDs once even if idle and result callbacks repeat.
    for result in [false, true] {
        crate::live::observations::ACTIVE.set(Some(true));
        unsafe { pulse(true, &mut Reader { tick: None }); }
        let (generation, last) = CAPTURE.with(|state| {
            let state = state.borrow();
            (state.generation, state.update)
        });
        crate::live::observations::ACTIVE.set(None);
        for _ in 0..2 { unsafe { pulse(false, &mut Reader { tick: None }); } }
        crate::live::observations::ACTIVE.set(Some(false));
        crate::live::observations::RESULT.set(result);
        for _ in 0..2 { unsafe { pulse(false, &mut Reader { tick: None }); } }
        assert_eq!(crate::recorder::TAIL.take(), Some((generation, last + 1, last + 2)));
    }
}
