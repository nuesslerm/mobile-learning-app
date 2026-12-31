//! The methods the front door serves against the contract's.
use crate::SERVED;
use agent_api_preview as api;
use agent_api_proto::Method;

#[test]
fn given_the_served_rows_when_compared_with_the_contract_then_each_method_has_one_in_order_naming_the_action_of_its_spec() {
    let rows: Vec<(Method, Vec<&str>)> = SERVED.iter().map(|s| (s.method, s.actions.to_vec())).collect();
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), api::METHODS);
    for spec in &api::SPECS {
        assert_eq!(rows.iter().find(|r| r.0 == spec.method).unwrap().1, [spec.action]);
    }
}
