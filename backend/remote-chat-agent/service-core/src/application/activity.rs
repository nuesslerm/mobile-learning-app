use agent_api_service::activity::ClientActivityParams;
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard};
use super::ports::ActivityClock;
use use_case::blocking::{Handler, Message};

#[derive(Debug, Clone, PartialEq)]
struct Lease {
    params: ClientActivityParams,
    expires_at_ms: u64,
}

/// One lease per client, renewed by each report and gone when its time ends.
pub struct Leases {
    clock: Arc<dyn ActivityClock>,
    held: Mutex<HashMap<String, Lease>>,
}

impl Leases {
    pub fn new(clock: Arc<dyn ActivityClock>) -> Self {
        Self { clock, held: Mutex::default() }
    }

    fn held(&self) -> MutexGuard<'_, HashMap<String, Lease>> {
        self.held.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn foreground(&self) -> Vec<String> {
        let now = self.clock.now_ms();
        let mut clients: Vec<String> = self.held().iter().filter(|(_, l)| l.expires_at_ms > now && l.params.visible).map(|(c, _)| c.clone()).collect();
        clients.sort();
        clients
    }

    pub(crate) fn scopes(&self) -> Vec<String> {
        let now = self.clock.now_ms();
        let mut scopes: Vec<String> = self.held().values().filter(|l| l.expires_at_ms > now).flat_map(|l| l.params.scopes.clone()).collect();
        scopes.sort();
        scopes.dedup();
        scopes
    }
}

/// Keeps the lease of the client that reports, and says when it ends.
pub struct ReportActivity(pub ClientActivityParams);

impl Message for ReportActivity {
    type Output = u64;
    type Error = Infallible;
}

pub struct ReportActivityHandler<'a> {
    leases: &'a Leases,
}

impl<'a> ReportActivityHandler<'a> {
    pub fn new(leases: &'a Leases) -> Self {
        Self { leases }
    }
}

impl Handler<ReportActivity> for ReportActivityHandler<'_> {
    fn handle(&mut self, ReportActivity(report): ReportActivity) -> Result<u64, Infallible> {
        let now = self.leases.clock.now_ms();
        let expires_at_ms = now + report.ttl_ms();
        let mut held = self.leases.held();
        held.retain(|_, l| l.expires_at_ms > now);
        held.insert(report.client.clone(), Lease { params: report, expires_at_ms });
        Ok(expires_at_ms)
    }
}
