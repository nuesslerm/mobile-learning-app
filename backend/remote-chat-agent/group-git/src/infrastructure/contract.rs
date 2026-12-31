//! The methods the front door serves against the contract's.
use crate::SERVED;
use agent_api_git as api;
use agent_api_proto::Method;

#[test]
fn given_the_served_rows_when_compared_with_the_contract_then_each_method_has_one_in_order_naming_the_action_its_spec_does() {
    // Given the rows and the contract
    let rows: Vec<(Method, Vec<&str>)> = SERVED.iter().map(|s| (s.method, s.actions.to_vec())).collect();
    // Then the rows are the contract's methods in order, and each request method calls the action of its spec and the subscription the watch
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), api::METHODS);
    for spec in &api::SPECS {
        assert_eq!(rows.iter().find(|r| r.0 == spec.method).unwrap().1, [spec.action]);
    }
    assert_eq!(rows.last().unwrap().1, [exec_git::GIT_WATCH]);
}
