//! The methods the front door serves against the contract's.
use crate::{EDIT_SERVED, FILES_SERVED, WORKSPACE_SERVED, WORKTREES_SERVED};
use agent_api_proto::Method;
use agent_api_workspace::{self as api, edit, worktrees};
use rca_agent_core::Served;

fn names(methods: impl IntoIterator<Item = Method>) -> Vec<&'static str> {
    let mut names: Vec<_> = methods.into_iter().map(|m| m.name()).collect();
    names.sort_unstable();
    names
}

fn served(rows: &[Served]) -> impl Iterator<Item = Method> + '_ {
    rows.iter().map(|s| s.method)
}

#[test]
fn given_the_four_groups_when_compared_with_the_contract_then_they_serve_every_method_of_it_and_no_other() {
    // Then the workspaces and their files are the contract's first table, and the edits and the worktrees are each a table of their own
    assert_eq!(names(served(&WORKSPACE_SERVED).chain(served(&FILES_SERVED))), names(api::METHODS.iter().copied()));
    assert_eq!(names(served(&EDIT_SERVED)), names(edit::METHODS.iter().copied()));
    assert_eq!(names(served(&WORKTREES_SERVED)), names(worktrees::METHODS.iter().copied()));
}
