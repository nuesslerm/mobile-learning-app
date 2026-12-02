use crate::{Failure, Result};

pub const INVITE_SECONDS: i64 = 300;

pub trait CredentialStore: Send + Sync {
    fn save_invite(&self, code: &str, ttl_seconds: i64) -> Result<()>;
    fn redeem_once(&self, code: &str, token: &str) -> Result<bool>;
    fn authenticated(&self, token: &str) -> Result<bool>;
    fn revoke(&self, token: &str) -> Result<()>;
}

pub trait SecretSource: Send + Sync {
    fn generate(&self) -> String;
}

pub struct Pairing<S, G> {
    pub store: S,
    pub secrets: G,
}
impl<S: CredentialStore, G: SecretSource> Pairing<S, G> {
    pub fn invite(&self) -> Result<String> {
        let code = self.secrets.generate();
        self.store.save_invite(&code, INVITE_SECONDS)?;
        Ok(code)
    }
}
impl<S: CredentialStore, G: SecretSource> crate::Devices for Pairing<S, G> {
    fn exchange(&self, code: &str) -> Result<String> {
        let token = self.secrets.generate();
        if !self.store.redeem_once(code, &token)? {
            return Err(Failure::new(
                "UNAUTHORIZED",
                "Invalid or expired pairing code",
            ));
        }
        Ok(token)
    }
    fn authenticated(&self, token: &str) -> Result<bool> {
        self.store.authenticated(token)
    }
    fn revoke(&self, token: &str) -> Result<()> {
        self.store.revoke(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Devices;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Store {
        invites: Mutex<Vec<(String, i64)>>,
        tokens: Mutex<Vec<String>>,
    }

    impl CredentialStore for &Store {
        fn save_invite(&self, code: &str, ttl_seconds: i64) -> Result<()> {
            self.invites.lock().unwrap().push((code.into(), ttl_seconds));
            Ok(())
        }
        fn redeem_once(&self, code: &str, token: &str) -> Result<bool> {
            let mut invites = self.invites.lock().unwrap();
            let Some(at) = invites.iter().position(|(c, _)| c == code) else { return Ok(false) };
            invites.remove(at);
            self.tokens.lock().unwrap().push(token.into());
            Ok(true)
        }
        fn authenticated(&self, token: &str) -> Result<bool> {
            Ok(self.tokens.lock().unwrap().iter().any(|t| t == token))
        }
        fn revoke(&self, token: &str) -> Result<()> {
            self.tokens.lock().unwrap().retain(|t| t != token);
            Ok(())
        }
    }

    struct Counter(Mutex<u32>);

    impl SecretSource for Counter {
        fn generate(&self) -> String {
            let mut n = self.0.lock().unwrap();
            *n += 1;
            format!("secret-{n}")
        }
    }

    fn pairing(store: &Store) -> Pairing<&Store, Counter> {
        Pairing { store, secrets: Counter(Mutex::new(0)) }
    }

    #[test]
    fn given_an_invite_when_it_is_made_then_the_code_is_stored_for_five_minutes() {
        let store = Store::default();
        let code = pairing(&store).invite().unwrap();
        assert_eq!(*store.invites.lock().unwrap(), [(code, INVITE_SECONDS)]);
    }

    #[test]
    fn given_an_invite_when_the_code_is_exchanged_then_a_token_is_issued_once_and_authenticates_until_revoked() {
        let store = Store::default();
        let pairing = pairing(&store);
        let code = pairing.invite().unwrap();
        let token = pairing.exchange(&code).unwrap();
        assert!(pairing.authenticated(&token).unwrap());
        assert_eq!(pairing.exchange(&code).unwrap_err().code, "UNAUTHORIZED", "a code works once");
        pairing.revoke(&token).unwrap();
        assert!(!pairing.authenticated(&token).unwrap());
    }

    #[test]
    fn given_a_code_nobody_issued_when_it_is_exchanged_then_it_is_refused() {
        let store = Store::default();
        assert_eq!(pairing(&store).exchange("nope").unwrap_err().code, "UNAUTHORIZED");
    }
}
