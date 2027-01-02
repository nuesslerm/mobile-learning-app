//! The methods the front door serves against the contract's.
use crate::testing::{CountingIds, FakeClock, MemoryStore, ScriptedTrigger};
use crate::{ScheduleGroup, ScheduleWatchGroup, Schedules};
use agent_api_schedules::{self as api, watch};
use rca_agent_core::Group;
use std::sync::Arc;

#[test]
fn given_the_two_groups_when_compared_with_the_contract_then_each_serves_its_methods_in_order_and_only_run_now_names_actions() {
    // Given the schedules and their stream
    let schedules = Schedules::new(Arc::new(MemoryStore::default()), Arc::new(FakeClock::at(1)), Arc::new(CountingIds::default()), Arc::new(ScriptedTrigger::default()), 0);
    let (kept, stream) = (ScheduleGroup::new(schedules.clone()), ScheduleWatchGroup::new(schedules));
    // Then each serves the contract's methods in order, and only the one that starts a turn names actions of the executor
    assert_eq!(kept.methods().iter().map(|s| s.method).collect::<Vec<_>>(), api::METHODS);
    assert_eq!(stream.methods().iter().map(|s| s.method).collect::<Vec<_>>(), watch::METHODS);
    assert_eq!(kept.methods().iter().chain(stream.methods()).filter(|s| !s.actions.is_empty()).map(|s| s.method).collect::<Vec<_>>(), [api::RUN_NOW]);
}
