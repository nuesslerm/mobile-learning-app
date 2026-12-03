//! Orca's paired-device crypto as a pure core. The phone speaks the pinned reference's wire formats (`references/orca`,
//! `src/shared/*e2ee*`); this crate is the host side of them: no I/O, entropy and storage behind ports.


mod domain;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use domain::boxes::{KeyPair, KEY_LEN};
pub use domain::entropy::{Entropy, SystemEntropy};

pub use domain::{auth, b64, boxes, entropy, legacy, pairing, ports, v2, v2_frame};
