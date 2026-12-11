#[test]
fn nonfinite_query_results_are_counted_but_not_published() {
    super::clear();
    let key = super::Key { id: 1, query: super::Query::ParamFloat, args: [0; 5] };
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        super::observe_query(key, value.to_bits() as u64, 1);
    }
    super::observations(|queries, _, coverage| {
        assert!(queries.is_empty());
        assert_eq!(coverage.unavailable_queries, 3);
    });
}
