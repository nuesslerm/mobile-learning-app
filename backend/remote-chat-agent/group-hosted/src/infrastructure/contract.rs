//! The methods the front door serves against the contract's.
use crate::testing::ScriptedCredentials;
use crate::{HostedAuthGroup, HostedCloneGroup, HostedIssueGroup, HostedPrGroup, HostedProjectGroup};
use agent_api_hosted as api;
use agent_api_proto::Method;
use rca_agent_core::{AgentApi, Group};
use rca_exec_channel::Registry;
use std::sync::Arc;

#[test]
fn given_the_groups_when_compared_with_the_contract_then_each_serves_its_methods_in_order_naming_the_actions_of_their_specs() {
    // Given the five groups
    let executors: Arc<Registry> = Arc::default();
    let groups: Vec<Arc<dyn Group>> = vec![
        Arc::new(HostedPrGroup::new(executors.clone())),
        Arc::new(HostedIssueGroup::new(executors.clone())),
        Arc::new(HostedProjectGroup::new(executors.clone())),
        Arc::new(HostedCloneGroup::new(executors.clone())),
        Arc::new(HostedAuthGroup::new(executors, Arc::new(ScriptedCredentials::new(None, "ABCD-1234")))),
    ];
    let served = AgentApi::new(groups).unwrap();
    let rows: Vec<(Method, Vec<&str>)> = served.served().map(|s| (s.method, s.actions.to_vec())).collect();
    // Then the rows are the contract's methods in order, with the actions of their specs
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), api::all_methods());
    for spec in api::all_specs() {
        assert_eq!(rows.iter().find(|r| r.0 == spec.method).unwrap().1, spec.actions, "{}", spec.method.name());
    }
    // And every group is complete, so service.status lists all five
    assert_eq!(served.listed().iter().map(|g| g.as_str()).collect::<Vec<_>>(), ["hosted.pr", "hosted.issue", "hosted.project", "hosted.clone", "hosted.auth"]);
}
