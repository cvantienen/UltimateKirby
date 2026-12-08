use kirby_assist_core::shared::observations::{diagnostics as log, observation::Fact};

#[test]
fn diagnostics_is_opt_in_bounded_nonblocking_and_drains_without_losing_order() {
    let mut output = [None; log::CAPACITY];
    assert!(log::set_enabled(false));
    log::record(None, log::Key::Transition(7), Fact::Bool(true));
    assert_eq!(log::drain(&mut output), Some((0, 0)));
    assert!(log::set_enabled(true));
    for i in 0..log::CAPACITY + 3 {
        log::record(None, log::Key::AttackAngle(0), Fact::Int(i as i32));
    }
    let mut first = [None; 2];
    assert_eq!(log::drain(&mut first), Some((2, 3)));
    assert_eq!(first[0].unwrap().value, Fact::Int(0));
    assert_eq!(first[1].unwrap().value, Fact::Int(1));
    assert_eq!(log::drain(&mut output), Some((log::CAPACITY - 2, 0)));
    assert_eq!(output[0].unwrap().value, Fact::Int(2));
    assert!(log::set_enabled(false));
    assert_eq!(log::drain(&mut output), Some((0, 0)));
}
