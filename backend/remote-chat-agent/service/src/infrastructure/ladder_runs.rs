//! The runs group's port over the service's own ladder: the blocking `runs::run` that `POST /runs` makes, on a thread of its own.
use async_trait::async_trait;
use remote_chat_agent_core::application::ports::{Commands, IdSource, Ledgers, WorkspaceFiles};
use rca_service_core::application::agent_groups::RunsPort;
use rca_service_core::application::opencode_client::Client;
use rca_service_core::application::runs::{self, Refused, RunHosts};
use serde_json::Value;
use std::sync::Arc;

pub struct LadderRuns {
    client: Client,
    commands: Arc<dyn Commands>,
    ledgers: Arc<dyn Ledgers>,
    files: Arc<dyn WorkspaceFiles>,
    hosts: Arc<dyn RunHosts>,
    ids: Arc<dyn IdSource>,
}

impl LadderRuns {
    pub fn new(client: Client, commands: Arc<dyn Commands>, ledgers: Arc<dyn Ledgers>, files: Arc<dyn WorkspaceFiles>, hosts: Arc<dyn RunHosts>, ids: Arc<dyn IdSource>) -> LadderRuns {
        LadderRuns { client, commands, ledgers, files, hosts, ids }
    }
}

#[async_trait]
impl RunsPort for LadderRuns {
    async fn ask(&self, request: runs::Request) -> Result<Value, Refused> {
        let (client, commands, ledgers, files, hosts, ids) = (self.client.clone(), self.commands.clone(), self.ledgers.clone(), self.files.clone(), self.hosts.clone(), self.ids.clone());
        // The run is a blocking walk through `rca-core`'s `run_once`; it gets a thread of its own and drives the async calls it makes.
        let handle = tokio::runtime::Handle::current();
        match tokio::task::spawn_blocking(move || runs::run(&handle, &client, commands.as_ref(), ledgers.as_ref(), &files, hosts.as_ref(), &request, ids.as_ref())).await {
            Ok(done) => done,
            Err(_) => Err(Refused::Invalid("the run stopped before it answered".to_string())),
        }
    }
}
