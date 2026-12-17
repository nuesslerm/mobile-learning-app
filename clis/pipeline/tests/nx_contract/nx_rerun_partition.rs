use crate::nx_rerun::share;

#[test]
fn given_a_table_cut_into_shares_when_every_share_is_taken_then_each_case_is_in_exactly_one() {
    let table: Vec<usize> = (0..10).collect();
    let mut seen: Vec<usize> = (0..3).flat_map(|p| share(table.clone(), p, 3)).collect();
    seen.sort();
    assert_eq!(seen, table);
}
