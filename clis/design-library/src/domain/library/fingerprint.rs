//! What tells one drawing of a state from another: a short hash of the text it is drawn from.
use super::tree::{drawn, State};
use sha2::{Digest, Sha256};

pub(crate) fn hashed(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn fingerprint(state: &State, skin: &str) -> String {
    hashed(&drawn(state, skin))
}
