//! What tells one drawing of a state from another: a short hash of the text it is drawn from.
use super::tree::{drawn, State};
use sha2::{Digest, Sha256};

/// The appearances a state is fingerprinted in, each with the record's key that holds its skins. Dark keeps the key it
/// had when it was the only one.
pub(crate) const APPEARANCES: [(&str, &str); 2] = [("dark", "skins"), ("light", "light")];

pub(crate) fn hashed(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn fingerprint(state: &State, skin: &str) -> String {
    hashed(&drawn(state, skin))
}
