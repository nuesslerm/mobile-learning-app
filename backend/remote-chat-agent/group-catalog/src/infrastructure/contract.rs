//! The methods the front door serves against the contract's.
use crate::SERVED;
use agent_api_catalog as api;
use agent_api_proto::Method;

#[test]
fn given_the_served_rows_when_compared_with_the_contract_then_they_are_its_methods_in_order_naming_the_actions_the_contract_declares() {
    // Given the rows and the contract's table of actions
    let rows: Vec<(Method, Vec<&str>)> = SERVED.iter().map(|s| (s.method, s.actions.to_vec())).collect();
    // Then each method of the contract has its row, in order, with the actions the contract declares for it
    let declared: Vec<(Method, Vec<&str>)> = api::ACTIONS.iter().map(|(m, a)| (*m, a.to_vec())).collect();
    assert_eq!(rows, declared);
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), api::METHODS);
}
