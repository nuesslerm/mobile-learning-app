pub mod attach_terminal;
pub mod clear_terminal;
pub mod close_terminal;
pub mod follow_metadata;
pub mod list_sleeping;
pub mod list_terminals;
pub mod open_terminal;
pub mod ports;
pub mod read_terminal;
pub mod refusal;
pub mod rename_terminal;
pub mod resize_terminal;
pub mod sleep_workspace;
pub(crate) mod sleeps;
pub(crate) mod terminal;
pub mod terminals;
pub mod wake_workspace;
pub mod write_terminal;

#[cfg(test)]
mod tests;
