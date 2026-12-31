use crate::application::ports::runs::Refused;
use rca_ladder::pool_ledger;
use std::sync::Arc;
use super::{off_thread, Runs};
use tokio::runtime::Handle;
use use_case::{Handler, Message};

/// Warms `pool` again in the shared ledger; false when it was not cold.
pub struct ClearCooldown {
    pub pool: String,
}

impl Message for ClearCooldown {
    type Output = bool;
    type Error = Refused;
}

pub struct ClearCooldownHandler {
    runs: Arc<Runs>,
}

impl ClearCooldownHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<ClearCooldown> for ClearCooldownHandler {
    async fn handle(&self, ClearCooldown { pool }: ClearCooldown) -> Result<bool, Refused> {
        let (runs, runtime) = (Arc::clone(&self.runs), Handle::current());
        off_thread(move || warm(&runs, &runtime, &pool)).await.map_err(Refused::Stopped)?.map_err(Refused::Ledger)
    }
}

fn warm(runs: &Runs, runtime: &Handle, pool: &str) -> Result<bool, String> {
    let store = runs.ledgers.open(runtime, "")?;
    let ledger = store.read();
    if let Some(why) = store.last_error() {
        return Err(format!("the pool cooldowns could not be read: {why}"));
    }
    let now = runs.now_ms();
    let was_cold = ledger.get(pool).and_then(|e| rca_core::time::parse(&e.cold_until)).is_some_and(|until| until > now);
    store.write(&pool_ledger::clear_cooldown(&ledger, pool, now)).map_err(|e| e.to_string())?;
    Ok(was_cold)
}
