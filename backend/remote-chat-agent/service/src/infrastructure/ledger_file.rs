//! The pool cooldowns as the ladder's store: one JSON file, `RCA_LEDGER_FILE` or `pool-cooldowns.json` under the service's state directory.

use remote_chat_agent_core::application::ports::Ledgers;
use rca_ladder::file_store::FileLedgerStore;
use rca_ladder::store::CooldownStore;
use std::path::PathBuf;
use tokio::runtime::Handle;

pub struct FileLedgers {
    path: PathBuf,
}

impl FileLedgers {
    pub fn new(default_dir: PathBuf) -> Self {
        let path = std::env::var_os("RCA_LEDGER_FILE").filter(|f| !f.is_empty()).map(PathBuf::from).unwrap_or_else(|| default_dir.join("pool-cooldowns.json"));
        Self { path }
    }
}

impl Ledgers for FileLedgers {
    fn open(&self, _runtime: &Handle, _cwd: &str) -> Result<Box<dyn CooldownStore>, String> {
        Ok(Box::new(FileLedgerStore::new(self.path.clone())))
    }
}
