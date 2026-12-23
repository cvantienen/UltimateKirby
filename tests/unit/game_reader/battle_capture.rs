use super::*;

#[test]
fn coherent_and_crossed_counter_captures_finalize_only_matching_details() {
    let observe = |mapper, tick| unsafe { pulse(mapper, &mut Reader { tick }) };
    let finished = || crate::FINISHED.load(Ordering::Relaxed);
    crate::frame_clock::TICK.set(Some(0));
    crate::recorder::BUSY_OPENING.set(true);
    observe(true, Some(0));
    assert_eq!(finished(), 0);
    observe(true, Some(0));
    CAPTURE.with(|state| assert_eq!(state.borrow().update, 1));
    assert_eq!(finished(), 1);
    crate::frame_clock::TICK.set(Some(4));
    // A real counter during clock warm-up is evidence, never a cache key.
    observe(true, None);
    assert_eq!(crate::recorder::LAST_COUNTER.get(), (None, Some(4)));
    let accepted = finished();
    observe(true, None);
    assert_eq!(finished(), accepted + 1);
    CAPTURE.with(|state| {
        let mut capture = state.borrow_mut();
        capture.active = Some(true);
        capture.generation = 1;
        capture.accepted = None;
    });
    let before = finished();
    crate::reader::CHANGING.set(true);
    observe(true, Some(4));
    CAPTURE.with(|state| assert_eq!(state.borrow().accepted, None));
    crate::reader::CHANGING.set(false);
    let before = before + 1;
    observe(true, Some(4));
    CAPTURE.with(|state| assert_eq!(state.borrow().accepted, Some(4)));
    observe(true, Some(4));
    assert_eq!(finished(), before + 1);
    CAPTURE.with(|state| state.borrow_mut().accepted = None);
    crate::CHANGE_TICK.set(true);
    observe(true, Some(4));
    crate::CHANGE_TICK.set(false);
    assert_eq!(finished(), before + 1);
    assert_eq!(crate::CROSSED.load(Ordering::Relaxed), 1);
    assert_eq!(packet_fence(), None);
    crate::recorder::FULL.set(true);
    observe(true, Some(5));
    crate::recorder::FULL.set(false);
    observe(false, Some(5));
    assert_eq!(finished(), before + 1);
    crate::frame_clock::TICK.set(Some(6));
    observe(true, Some(6));
    assert_eq!(finished(), before + 2);
    // A transient unknown phase closes the packet fence. A settled callback on
    // the same tick must be allowed to establish a new valid fence.
    assert!(packet_fence().is_some());
    crate::live::observations::ACTIVE.set(None);
    observe(false, Some(6));
    assert_eq!(packet_fence(), None);
    crate::live::observations::ACTIVE.set(Some(true));
    observe(true, Some(6));
    assert!(packet_fence().is_some());
    // After capacity is exhausted the same global tick may be observed
    // repeatedly by the mapper and by individual fighter callbacks.
    CAPTURE.with(|state| {
        let mut capture = state.borrow_mut();
        capture.suspended = true;
        capture.accepted = None;
    });
    let before = CAPTURE.with(|state| state.borrow().update);
    observe(true, Some(5));
    observe(false, Some(5));
    assert_eq!(CAPTURE.with(|state| state.borrow().update), before + 1);
    crate::frame_clock::TICK.set(None);
    // An unknown phase at the end never produces a fabricated fighter sample.
    // Report the final unread IDs once even if idle and result callbacks repeat.
    for result in [false, true] {
        crate::live::observations::ACTIVE.set(Some(true));
        observe(true, None);
        let (generation, last) = CAPTURE.with(|state| {
            let state = state.borrow();
            (state.generation, state.update)
        });
        crate::live::observations::ACTIVE.set(None);
        for _ in 0..2 { observe(false, None); }
        crate::live::observations::ACTIVE.set(Some(false));
        crate::live::observations::RESULT.set(result);
        for _ in 0..2 { observe(false, None); }
        assert_eq!(crate::recorder::TAIL.take(), Some((generation, last + 1, last + 2)));
    }
}
