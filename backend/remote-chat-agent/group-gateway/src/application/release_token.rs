use super::ports::TokenStore;
use std::convert::Infallible;
use std::sync::Arc;
use use_case::blocking::{Handler, Message};

/// Ends the token of a thread whose turn is over: it no longer opens anything.
pub struct ReleaseToken<'a> {
    pub thread: &'a str,
}

impl Message for ReleaseToken<'_> {
    type Output = ();
    type Error = Infallible;
}

pub struct ReleaseTokenHandler {
    store: Arc<dyn TokenStore>,
}

impl ReleaseTokenHandler {
    pub fn new(store: Arc<dyn TokenStore>) -> Self {
        Self { store }
    }
}

impl Handler<ReleaseToken<'_>> for ReleaseTokenHandler {
    fn handle(&mut self, message: ReleaseToken<'_>) -> Result<(), Infallible> {
        self.store.remove_thread(message.thread);
        Ok(())
    }
}
