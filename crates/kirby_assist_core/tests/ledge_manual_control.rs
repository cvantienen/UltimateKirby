use kirby_assist_core::{live_input::LiveConfig, fighters::fighter_tuning::Tuning};

#[test]
fn retired_movement_settings_are_rejected() {
    for entry in ["auto_walk=true", "ledge_stand_distance=10", "auto_walk_ledge_percent=35"] {
        assert!(LiveConfig::from_toml_table(&entry.parse().unwrap()).is_err());
    }
    for key in ["stand_distance", "auto_walk_default", "auto_walk_ledge_percent"] {
        assert!(Tuning::default().set(key, "1").is_err());
    }
}
