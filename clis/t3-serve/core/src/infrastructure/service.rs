//! The front door: the driving adapter runs every use case through it.
use crate::application::access::pairing::{MintCode, MintCodeHandler, Pairing, PairingRequest};
use crate::application::access::sessions::AdmitSocket;
use crate::application::core::{Core, Parts, Refusal};
use crate::application::ports::{AuthStore, Clock, Ids};
use crate::application::preview::viewer::ViewPreview;
use crate::infrastructure::rpc::Connection;
use crate::infrastructure::viewer::Viewer;
use std::convert::Infallible;
use use_case::blocking::{Handler, Message, UseCase};

#[derive(Clone)]
pub struct Service(pub(crate) Core);

impl Service {
    pub fn new(parts: Parts) -> Service {
        Service(Core::new(parts))
    }

    pub fn run<M: Message>(&self, message: M) -> Result<M::Output, M::Error>
    where
        Core: Handler<M>,
    {
        self.0.run(message)
    }

    /// Runs a use case that cannot fail.
    pub fn answer<M: Message<Error = Infallible>>(&self, message: M) -> M::Output
    where
        Core: Handler<M>,
    {
        self.0.answer(message)
    }

    /// Opens the RPC session of a socket whose ticket is good.
    pub fn connect(&self, query: &[(String, String)]) -> Result<Connection, Refusal> {
        self.run(AdmitSocket(query)).map(|principal| Connection::new(self, principal))
    }

    /// Opens the picture stream of a preview tab.
    pub fn view_preview(&self, query: &[(String, String)]) -> Result<Viewer, Refusal> {
        self.run(ViewPreview(query)).map(Viewer)
    }
}

/// Mints a pairing code on a store no server has to be running over.
pub fn mint_pairing(auth: &dyn AuthStore, clock: &dyn Clock, ids: &dyn Ids, request: PairingRequest) -> Result<Pairing, String> {
    UseCase::bind(MintCodeHandler::new(auth, clock, ids)).run(MintCode(request))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FixedClock, MemStore, SeqIds};

    #[test]
    fn given_a_store_when_codes_are_minted_then_one_that_never_lives_is_refused_and_one_that_does_expires_after_its_ttl() {
        // Given a store and a clock at 1 s
        let (store, clock, ids) = (MemStore::default(), FixedClock::at(1_000), SeqIds::seeded(7));

        // When a code is asked for with no time to live, and one with a minute
        let [never, minute] = [0, 60].map(|ttl_seconds| mint_pairing(&store, &clock, &ids, PairingRequest { ttl_seconds, ..PairingRequest::default() }));

        // Then the first is refused and the second ends a minute later
        assert_eq!(never.err().as_deref(), Some("the ttl is a positive number of seconds"));
        assert_eq!(minute.map(|pairing| pairing.expires_at).ok(), Some(61_000));
    }
}
