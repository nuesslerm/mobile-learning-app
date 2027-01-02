use agent_api_service::notifications::{SinceParams, SinceResult};
use std::convert::Infallible;
use super::Journal;
use use_case::blocking::{Handler, Message};

/// The entries kept after a `seq`; everything kept when the caller holds another run's epoch.
pub struct ReadNotifications(pub SinceParams);

impl Message for ReadNotifications {
    type Output = SinceResult;
    type Error = Infallible;
}

pub struct ReadNotificationsHandler<'a> {
    journal: &'a Journal,
}

impl<'a> ReadNotificationsHandler<'a> {
    pub fn new(journal: &'a Journal) -> Self {
        Self { journal }
    }
}

impl Handler<ReadNotifications> for ReadNotificationsHandler<'_> {
    fn handle(&mut self, ReadNotifications(asked): ReadNotifications) -> Result<SinceResult, Infallible> {
        let notifications = self.journal.since(asked.after_seq, asked.epoch.as_deref());
        Ok(SinceResult { epoch: self.journal.epoch.clone(), notifications })
    }
}
