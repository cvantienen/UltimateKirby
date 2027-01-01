use kirby_assist_core::assistance::survival::{
    auto_di::{choose_trajectory, predicted_launch, AutoDi, BlastZone, Context, Mode, Reason, Settings, Trajectory},
    combat_assist::{SdiContext, SdiState},
};
use kirby_assist_core::live_input::LiveConfig;

pub(super) fn flight() -> Trajectory {
    Trajectory {
        position: [0.; 2],
        blast: BlastZone { left: -200., right: 200., bottom: -120., top: 180. },
        hitstun: 32.,
        gravity: 0.08,
        fall_speed: 1.6,
    }
}

fn context(remaining: u64) -> Context {
    Context { object: 1, damage_stop: true, remaining, launch: [3., 1.], outward: 1. }
}

#[test]
fn old_preferences_migrate_without_carrying_a_speed_threshold_into_play() {
    for value in ["0.1", "2.5", "30"] {
        let config = LiveConfig::parse(&format!("auto_di_mode=adaptive\nauto_di_survival_speed={value}")).unwrap();
        assert_eq!(config.auto_di, Settings::default());
        assert_eq!(serde_json::to_value(config.auto_di).unwrap(), serde_json::json!({
            "enabled": true, "mode": "Survival"
        }));
    }
    let saved = serde_json::json!({"enabled": true, "mode": "Adaptive", "survival_speed": 2.});
    assert_eq!(serde_json::from_value::<Settings>(saved).unwrap(), Settings::default());
    let config = LiveConfig::parse("auto_di=false\nauto_di_mode=escape").unwrap();
    assert!(!config.auto_di.enabled);
    assert_eq!(config.auto_di.mode, Mode::Escape);
    for value in ["NaN", "inf", "0", "31"] {
        assert!(LiveConfig::parse(&format!("auto_di_survival_speed={value}")).is_err());
    }
    assert!(LiveConfig::parse("auto_di_mode=unknown").is_err());
}

#[test]
fn disabled_or_invalid_damage_never_claims_the_stick() {
    let settings = Settings { enabled: false, ..Settings::default() };
    let mut di = AutoDi::default();
    assert_eq!(di.sample_launch(settings, context(3), Some(flight()), 0.), None);
    for hit in [
        Context { damage_stop: false, ..context(2) },
        Context { launch: [f32::NAN, 2.], ..context(2) },
        Context { launch: [0.; 2], ..context(2) },
        Context { launch: [31., 0.], ..context(2) },
        context(121),
    ] {
        assert!(di.sample_launch(Settings::default(), context(3), Some(flight()), 0.).is_some());
        assert_eq!(di.sample_launch(Settings::default(), hit, Some(flight()), 0.), None);
    }
    let hit = SdiContext {
        object: 1, damage_stop: true, remaining: 12, damage_percent: 50., outward: 1., input_delay: 0.,
    };
    let geometry = Some((flight().position, flight().blast));
    assert_eq!(SdiState::default().sample_exclusive_with_previous(false, hit, geometry, [0.; 2]), None);
}

#[test]
fn escape_requires_attribution_and_rechecks_it_during_the_same_launch() {
    let settings = Settings { mode: Mode::Escape, ..Settings::default() };
    let mut di = AutoDi::default();
    for outward in [0., 1., -1., f32::NAN, 1.] {
        let hit = Context { launch: [0., 2.], outward, ..context(2) };
        let result = di.sample_launch(settings, hit, Some(flight()), 0.);
        if !outward.is_finite() || outward == 0. {
            assert_eq!(result, None);
        } else {
            assert!(predicted_launch(hit.launch, result.unwrap())[0] * outward > 0.);
            assert_eq!(choose_trajectory(settings, hit, flight()).unwrap().reason, Reason::ComboEscape);
        }
    }
}

#[test]
fn survival_uses_the_observed_boundary_and_never_scores_below_neutral() {
    for side in [-1., 1.] {
        for launch in [[side, 0.2], [side, 1.], [side * 0.2, 1.], [side, -1.], [0., 1.]] {
            for scale in [0.5, 1., 2., 4.] {
                let hit = Context { launch: launch.map(|v| v * scale), outward: 0., ..context(3) };
                let path = Trajectory { position: [side * 170., 80.], ..flight() };
                let chosen = choose_trajectory(Settings::default(), hit, path).unwrap();
                assert_eq!(chosen.reason, Reason::TrajectorySurvival);
                assert!(chosen.stick[0].hypot(chosen.stick[1]) <= 1.00001);
                let score = path.score(predicted_launch(hit.launch, chosen.stick));
                assert!(score + 0.0001 >= path.score(hit.launch));
            }
        }
    }
}

#[test]
fn missing_launch_data_does_not_extend_sdi_into_the_di_window() {
    let mut di = AutoDi::default();
    let mut sdi = SdiState::default();
    for remaining in [4, 3, 2, 1, 0] {
        let hit = SdiContext {
            object: 1, damage_stop: true, remaining, damage_percent: 50., outward: 1., input_delay: 0.,
        };
        let geometry = Some((flight().position, flight().blast));
        let stick = sdi.sample_exclusive_with_previous(true, hit, geometry, [0.; 2]);
        assert_eq!(stick.is_some(), remaining == 4);
        let launch = Context { launch: [0.; 2], ..context(remaining) };
        assert_eq!(di.sample_launch(Settings::default(), launch, Some(flight()), 0.), None);
    }
}
