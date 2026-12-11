use super::*;

#[test]
fn excess_templates_are_rejected_before_recipe_allocation() {
    let source = (0..=MAX_TEMPLATES)
        .map(|i| format!("[template.t{i}]\nactions=a\n"))
        .collect::<String>();
    assert_eq!(
        count_sections(&source).unwrap_err(),
        "at most 64 generic templates are allowed"
    );
    assert_eq!(count_sections("[template.t]\nactions=a\n").unwrap(), 1);
}

#[test]
fn word_normalization_preserves_aliases_without_fragment_allocations() {
    assert_eq!(words_id("  UP-B\t  10 Frames \n"), "up_b_10_frames");
    assert_eq!(words_id("\u{2003}ÉCOLE - テスト"), "École___テスト");
    assert_eq!(words_id(&" \t".repeat(100_000)), "");
}

#[test]
fn universal_duplicate_keys_remain_case_insensitive() {
    assert!(Catalog::parse("[universal.settings]\nfoo=1\nFOO=2\n")
        .unwrap_err()
        .contains("duplicate universal key foo"));
}
