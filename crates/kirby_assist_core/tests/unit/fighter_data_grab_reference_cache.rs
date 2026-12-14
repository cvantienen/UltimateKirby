use super::*;

#[test]
fn direct_stat_deserialization_preserves_catalog_values_and_validation() {
    let record = || FighterRecord {
        kind: 6,
        name: "kirby".into(),
        stats: serde_json::from_str(r#"[{"key":"weight.weight","value":"79"},{"key":"raw","value":"--"}]"#).unwrap(),
        moves: vec![MoveRecord {
            name: "Grab".into(),
            total: Some(30),
            landing_lag: None,
            active: vec![[6, 7]],
            motions: vec!["catch".into()],
            whiff_eligible: false,
            raw: BTreeMap::new(),
        }],
    };
    let fighter = parse_fighter(record()).unwrap();
    assert_eq!(fighter.stat("raw"), Some("--"));
    assert_eq!(fighter.numeric_stat("weight.weight"), Some(79.0));
    let mut invalid = record();
    invalid.stats[0].key.clear();
    assert_eq!(parse_fighter(invalid).unwrap_err(), "fighter kirby has a statistic with an empty key");
}

/// Regression test for `prepared_references_match_uncached_data_for_every_kind_and_status`.
#[test]
fn prepared_references_match_uncached_data_for_every_kind_and_status() {
    let expected = all()
        .iter()
        .flat_map(|fighter| {
            [
                STATUS_GRAB,
                STATUS_DASH_GRAB,
                STATUS_PIVOT_GRAB,
                crate::fighters::native_states::ESCAPE,
            ]
            .map(|status| {
                (
                    fighter.kind,
                    status,
                    ordinary_grab_uncached(fighter.kind, status),
                )
            })
        })
        .collect::<Vec<_>>();
    prepare_grab_references().unwrap();
    for (kind, status, expected) in expected {
        assert_eq!(ordinary_grab(kind, status), expected);
    }
    for kind in [-1, 0x77, i32::MAX] {
        assert_eq!(
            ordinary_grab(kind, crate::fighters::native_states::CATCH),
            ordinary_grab_uncached(kind, crate::fighters::native_states::CATCH)
        );
    }
}
