use super::*;
#[test]
fn same_sequence_and_name_preserve_original_bytes() {
    let original =
        "[yoshi.neutral.test]\n# preserve formatting\nname=Grab\nstart_delay=0\nactions=grab:4\n";
    let c = Catalog::parse(original).unwrap();
    let seq = c.entries()[0].sequence;
    assert_eq!(
        update_named(
            original,
            5,
            PresetSlot::Neutral,
            "test",
            seq,
            false,
            Some("Grab")
        )
        .unwrap(),
        original
    );
    let renamed = update_named(
        original,
        5,
        PresetSlot::Neutral,
        "test",
        seq,
        false,
        Some("Other grab"),
    )
    .unwrap();
    assert_eq!(
        Catalog::parse(&renamed).unwrap().entries()[0]
            .name
            .as_deref(),
        Some("Other grab")
    );
}
