use super::*;

#[test]
fn toml_validation_checks_ownership_and_original_semantics() {
    let valid = "[kirby.x.saved]\nname=\"Saved\"\nstart_delay=0\nactions=\"wait:1\"\n";
    let profiles = FighterProfiles::default();
    parse_document(valid, Some("kirby"))
        .unwrap()
        .validate(&profiles)
        .unwrap();
    assert!(parse_document(valid, Some("config")).is_err());
    assert!(parse_document(&valid.replace("wait:1", "made_up_action"), Some("kirby")).is_err());
    assert!(parse_document("[kirby.settings]\nunknown_tuning=1\n", Some("kirby")).is_err());
    assert!(parse_document(&valid.replace("Saved", &"x".repeat(65)), Some("kirby")).is_err());
}
