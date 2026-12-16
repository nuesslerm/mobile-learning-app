//! Pairing invites: a code an operator asks for, good once for five minutes, that a device redeems for a bearer. Held in memory, so a restart
//! drops the open ones; the decisions (single use, expiry) are here, the randomness a code is made of is the caller's.
use std::sync::Mutex;

pub const INVITE_TTL_MS: u64 = 5 * 60 * 1000;

#[derive(Default)]
pub struct Invites {
    held: Mutex<Vec<(String, u64)>>,
}

impl Invites {
    /// Keeps `code` until `now_ms` plus the lifetime; answers when that is.
    pub fn issue(&self, code: String, now_ms: u64) -> u64 {
        let expires = now_ms + INVITE_TTL_MS;
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|(_, until)| *until > now_ms);
        held.push((code, expires));
        expires
    }

    /// Whether `code` was issued, has not expired and was not redeemed; it is used up either way.
    pub fn redeem(&self, code: &str, now_ms: u64) -> bool {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|(_, until)| *until > now_ms);
        match held.iter().position(|(held_code, _)| held_code == code) {
            Some(at) => {
                held.remove(at);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_an_issued_code_when_it_is_redeemed_twice_then_only_the_first_works() {
        let invites = Invites::default();
        invites.issue("abc".into(), 1_000);
        assert!(invites.redeem("abc", 2_000));
        assert!(!invites.redeem("abc", 2_001));
    }

    #[test]
    fn given_an_issued_code_when_redeemed_after_five_minutes_then_it_is_refused_and_a_wrong_code_never_works() {
        let invites = Invites::default();
        let expires = invites.issue("abc".into(), 1_000);
        assert_eq!(expires, 1_000 + INVITE_TTL_MS);
        assert!(!invites.redeem("abd", 1_001));
        assert!(!invites.redeem("abc", expires));
        let fresh = Invites::default();
        fresh.issue("abc".into(), 1_000);
        assert!(fresh.redeem("abc", expires - 1));
    }
}
