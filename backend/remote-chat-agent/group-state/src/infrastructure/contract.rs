//! The methods the front door serves against the contract's.
use crate::testing::MemoryStore;
use crate::{StateGroup, StateHub, StateWatchGroup};
use agent_api_state::{self as api, watch};
use rca_agent_core::Group;
use std::sync::Arc;

#[test]
fn given_the_two_groups_when_compared_with_the_contract_then_each_serves_its_methods_in_order_and_asks_no_executor() {
    // Given the values and their stream over one hub
    let hub = Arc::new(StateHub::new(Arc::new(MemoryStore::default()), 8, 0));
    let (values, stream) = (StateGroup::new(hub.clone()), StateWatchGroup::new(hub));
    // Then each serves the contract's methods in order, and none names an executor action
    assert_eq!(values.methods().iter().map(|s| s.method).collect::<Vec<_>>(), api::METHODS);
    assert_eq!(stream.methods().iter().map(|s| s.method).collect::<Vec<_>>(), watch::METHODS);
    assert!(values.methods().iter().chain(stream.methods()).all(|s| s.actions.is_empty()));
}
