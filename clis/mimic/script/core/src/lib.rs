//! The pure core of the `wf mimic` step interpreter. A case is a list of entries (an HTTP call, a WebSocket open, send or close); the
//! interpreter runs them against a `Transport`, waits by the `Policy` through a `Clock` and reports what crossed the wire as cassette steps
//! built by `mimic_core::wire`. Reference and candidate run the same code; only the `Policy` differs. No I/O here: the adapters implement the
//! ports (`docs/plans/mimic/plan.md`, issue #83 step 1).

mod domain;

#[cfg(feature = "testing")]
pub mod testing;

pub use domain::interpreter::Interpreter;
pub use domain::policy::Policy;
pub use domain::ports::{Clock, Event, HttpCall, HttpReply, Phone, PhoneEvent, Target, Transport, TransportError};

pub use domain::{case, interpreter, policy, ports, vars};
