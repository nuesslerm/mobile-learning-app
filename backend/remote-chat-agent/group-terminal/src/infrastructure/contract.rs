//! The methods the front door serves against the contract's.
use agent_api_terminal as api;

#[test]
fn given_the_rows_of_the_group_when_compared_with_the_contract_then_each_method_has_one_in_the_contracts_order_and_every_action_is_a_pty_action() {
    // Given the rows
    // Then there is one for each method of the contract, in its order, and each names pty actions only
    assert_eq!(crate::SERVED.iter().map(|s| s.method).collect::<Vec<_>>(), api::METHODS);
    let pty: Vec<&str> = exec_pty::ACTIONS.iter().map(|a| a.name).collect();
    assert!(crate::SERVED.iter().flat_map(|s| s.actions).all(|a| pty.contains(a)));
}
