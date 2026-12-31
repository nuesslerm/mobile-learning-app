use async_trait::async_trait;
use rca_cli_driver::application::ports::{Link, Linker};
use rca_cli_driver::domain::Driver;
use rca_exec_channel::remote::ExecutorChannel;
use std::path::Path;
use std::sync::Arc;

/// How the live process or server of a CLI gets started for a workspace's executor.
pub trait CliLauncher: Send + Sync {
    /// A launcher that starts nothing has the default: every start is refused.
    fn linker(&self, _: &Arc<dyn ExecutorChannel>) -> Arc<dyn Linker> {
        Arc::new(NoLinker)
    }
}

/// The linker of a launcher that starts no servers.
pub struct NoLinker;

#[async_trait]
impl Linker for NoLinker {
    async fn open(&self, driver: Driver, _: &Path, _: &[String]) -> Result<Link, String> {
        Err(format!("this launcher starts no live process for {}", driver.id()))
    }
}
