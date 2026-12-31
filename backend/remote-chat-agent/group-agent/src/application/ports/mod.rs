pub mod engine;
pub mod gateway;
pub mod launcher;
pub mod staging;

/// Where a CLI of this host reaches the tool server of a thread: the service's own `/mcp/<thread>` on its loopback port, which is known only
/// once the service listens.
pub trait McpEndpoint: Send + Sync {
    fn url(&self, thread: &str) -> String;
}

