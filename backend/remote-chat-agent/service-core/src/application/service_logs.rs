use agent_api_service::logs::{Level, LogLine};
use rca_service_log::Tail;
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

/// The last events the service's own code wrote, at a level or above, and how many are kept in all.
pub struct ReadServiceLogs {
    pub limit: usize,
    pub min_level: Level,
}

impl Message for ReadServiceLogs {
    type Output = (Vec<LogLine>, usize);
    type Error = Infallible;
}

pub struct ReadServiceLogsHandler<'a> {
    tail: &'a Tail,
}

impl<'a> ReadServiceLogsHandler<'a> {
    pub fn new(tail: &'a Tail) -> Self {
        Self { tail }
    }
}

impl Handler<ReadServiceLogs> for ReadServiceLogsHandler<'_> {
    fn handle(&mut self, ReadServiceLogs { limit, min_level }: ReadServiceLogs) -> Result<(Vec<LogLine>, usize), Infallible> {
        Ok(self.tail.recent(limit, min_level))
    }
}
