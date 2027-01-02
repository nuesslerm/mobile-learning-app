use crate::domain::Reroute;
use std::convert::Infallible;
use std::sync::{Arc, RwLock};
use use_case::blocking::{Handler, Message};

/// Replaces the reroute table. Turns that already began keep the target they were pinned to.
pub struct ReplaceReroutes {
    pub table: Vec<Reroute>,
}

impl Message for ReplaceReroutes {
    type Output = ();
    type Error = Infallible;
}

pub struct ReplaceReroutesHandler {
    reroutes: Arc<RwLock<Vec<Reroute>>>,
}

impl ReplaceReroutesHandler {
    pub fn new(reroutes: Arc<RwLock<Vec<Reroute>>>) -> Self {
        Self { reroutes }
    }
}

impl Handler<ReplaceReroutes> for ReplaceReroutesHandler {
    fn handle(&mut self, message: ReplaceReroutes) -> Result<(), Infallible> {
        *self.reroutes.write().unwrap_or_else(|e| e.into_inner()) = message.table;
        Ok(())
    }
}
