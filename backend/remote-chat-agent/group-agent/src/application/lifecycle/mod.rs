//! `agent.lifecycle`: what happens to a thread beyond its turns. The engine decides each command and reads across the log; these do the part
//! that is a process: ending the turn a forced stop, a workflow stop or a delete names, and starting the turn of a launch or a retry.

pub mod archive_thread;
pub mod delete_thread;
pub mod detach_session;
pub mod force_stop_turn;
pub mod fork_thread;
pub mod launch_thread;
pub mod merge_back;
pub mod read_family;
pub mod read_item;
pub mod read_shelf;
pub mod retry_turn;
pub mod roll_back_thread;
pub mod search_threads;
pub mod settle_thread;
pub mod stop_workflow;
