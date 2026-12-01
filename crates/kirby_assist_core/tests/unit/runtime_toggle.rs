mod tests {
    use super::*;
    #[test]
    fn reliability_audit_toggle_clock_rewind_requires_fresh_release() {
        let mut toggle = RuntimeToggle::new();
        assert!(!toggle.sample(CHORD, false, at(1000)));
        assert!(!toggle.sample(CHORD, false, at(1200)));
        assert!(!toggle.sample(CHORD, false, at(0)));
        assert!(!toggle.sample(CHORD, false, at(1350)));
        toggle.sample(0, false, at(1400));
        toggle.sample(0, false, at(1550));
        assert!(!toggle.sample(CHORD, false, at(1600)));
        assert!(toggle.sample(CHORD, false, at(1950)));
    }

    #[test]
    fn status_waits_for_display_and_replacement_gets_a_full_lifetime() {
        let mut notice = StatusNotice::new();
        let start = Instant::now();
        let lifetime = Duration::from_millis(1800);
        notice.publish(false);
        let displayed = start + Duration::from_secs(10);
        assert_eq!(notice.visible(displayed, lifetime), Some(false));
        assert_eq!(notice.visible(displayed + at(1799), lifetime), Some(false));
        assert_eq!(notice.visible(displayed + lifetime, lifetime), None);
        notice.publish(true);
        notice.publish(false);
        assert_eq!(notice.visible(displayed + at(2000), lifetime), Some(false));
        notice.publish(true);
        assert_eq!(notice.visible(displayed + at(2100), lifetime), Some(true));
        assert_eq!(notice.visible(displayed + at(3899), lifetime), Some(true));
        assert_eq!(notice.visible(displayed + at(3900), lifetime), None);
    }

    /// Converts a millisecond offset into a `Duration`.
    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }
    /// Regression test for `holds_toggle_once_and_partial_or_glitchy_releases_do_not_rearm`.
    #[test]
    fn holds_toggle_once_and_partial_or_glitchy_releases_do_not_rearm() {
        let mut s = RuntimeToggle::new();
        assert!(!s.sample(CHORD, false, at(0)));
        assert!(!s.sample(CHORD, false, at(349)));
        assert!(s.sample(CHORD, false, at(350)));
        assert!(!s.sample(CHORD, false, at(900)));
        s.sample(0, false, at(950));
        assert!(!s.sample(CHORD, false, at(960)));
        s.sample(1 << 10, false, at(1000));
        assert!(!s.sample(CHORD, false, at(1500)));
        s.sample(0, false, at(1600));
        s.sample(0, false, at(1750));
        assert!(!s.sample(CHORD, false, at(1800)));
        assert!(s.sample(CHORD, false, at(2150)));
    }
    /// Checks whether cancel pending holds and held chords cannot carry out of battle.
    #[test]
    fn matches_cancel_pending_holds_and_held_chords_cannot_carry_out_of_battle() {
        let mut s = RuntimeToggle::new();
        s.sample(CHORD, false, at(0));
        assert!(!s.sample(CHORD, true, at(500)));
        assert!(!s.sample(CHORD, false, at(1000)));
        assert!(!s.sample(CHORD, true, at(2000)));
        s.sample(0, false, at(2100));
        s.sample(0, false, at(2250));
        s.sample(CHORD, false, at(2300));
        assert!(s.sample(CHORD, false, at(2650)));
    }
    #[test]
    fn emergency_off_is_allowed_in_battle_but_reactivation_is_blocked() {
        let mut gesture = RuntimeToggle::new();
        assert!(!gesture.sample(CHORD, toggle_blocked(true, true), at(0)));
        assert!(gesture.sample(CHORD, toggle_blocked(true, true), at(350)));
        gesture.sample(0, toggle_blocked(false, true), at(500));
        gesture.sample(0, toggle_blocked(false, true), at(650));
        assert!(!gesture.sample(CHORD, toggle_blocked(false, true), at(700)));
        assert!(!gesture.sample(CHORD, toggle_blocked(false, true), at(1050)));
        assert!(!gesture.sample(CHORD, toggle_blocked(false, false), at(1400)));
        gesture.sample(0, toggle_blocked(false, false), at(1500));
        gesture.sample(0, toggle_blocked(false, false), at(1650));
        gesture.sample(CHORD, toggle_blocked(false, false), at(1700));
        assert!(gesture.sample(CHORD, toggle_blocked(false, false), at(2050)));
    }
    /// Regression test for `missing_controller_samples_cancel_a_partly_completed_gesture`.
    #[test]
    fn missing_controller_samples_cancel_a_partly_completed_gesture() {
        let mut s = RuntimeToggle::new();
        s.sample(CHORD, false, at(0));
        s.disarm();
        assert!(!s.sample(CHORD, false, at(1000)));
        s.sample(0, false, at(1100));
        s.sample(0, false, at(1250));
        s.sample(CHORD, false, at(1300));
        assert!(s.sample(CHORD, false, at(1650)));
    }
}
