//! Where the pool cooldown ledger lives: the port the run loop's host reads and writes through, with the file and the shared
//! database as its two adapters.
use crate::domain::pool_ledger::Ledger;

pub trait CooldownStore {
    /// An unreadable store reads as empty, so a run never waits on it; `last_error` says why it was empty.
    fn read(&self) -> Ledger;
    fn write(&self, ledger: &Ledger) -> std::io::Result<()>;
    fn last_error(&self) -> Option<String> {
        None
    }
}
