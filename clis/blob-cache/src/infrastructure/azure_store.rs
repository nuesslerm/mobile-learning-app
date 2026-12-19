//! `BlobStore` over Azure Blob with the token of the signed-in `az` CLI (the operator's login, or `azure/login` in CI). The token is
//! fetched at the first request, so opening a list never needs Azure; a failure to get it is a credential error naming this store.
use crate::domain::Key;
use crate::infrastructure::HttpStore;
use crate::ports::{BlobStore, PutOutcome, StoreError};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub struct AzureStore {
    base: String,
    write: bool,
    store: OnceLock<Result<HttpStore, String>>,
}

impl AzureStore {
    pub fn new(account: &str, container: &str, prefix: &str, write: bool) -> AzureStore {
        let prefix = prefix.trim_matches('/');
        let base = if prefix.is_empty() { format!("https://{account}.blob.core.windows.net/{container}/") } else { format!("https://{account}.blob.core.windows.net/{container}/{prefix}/") };
        AzureStore { base, write, store: OnceLock::new() }
    }

    fn authenticated(&self) -> Result<&HttpStore, StoreError> {
        self.store
            .get_or_init(|| {
                let out = waits::output(Command::new("az")
                    .args(["account", "get-access-token", "--resource", "https://storage.azure.com/", "--query", "accessToken", "-o", "tsv", "--only-show-errors"])
                    .stdin(Stdio::null()), std::time::Duration::from_secs(600))
                    .map_err(|_| "the az CLI is not available".to_string())?;
                let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if out.status.success() && !token.is_empty() {
                    Ok(HttpStore::azure_blob(&self.base, token, self.write))
                } else if String::from_utf8_lossy(&out.stderr).contains("AADSTS700024") {
                    Err("Azure CLI OIDC assertion is outside its validity window (AADSTS700024)".into())
                } else {
                    Err("az could not obtain a Storage access token".to_string())
                }
            })
            .as_ref()
            .map_err(|reason| StoreError::Credential(reason.clone()))
    }
}

impl BlobStore for AzureStore {
    fn get(&self, key: &Key) -> Result<Option<Vec<u8>>, StoreError> {
        self.authenticated()?.get(key)
    }

    fn put(&self, key: &Key, body: &[u8], if_absent: bool) -> Result<PutOutcome, StoreError> {
        self.authenticated()?.put(key, body, if_absent)
    }

    fn exists(&self, key: &Key) -> Result<bool, StoreError> {
        self.authenticated()?.exists(key)
    }

    fn get_file(&self, key: &Key, dest: &Path) -> Result<bool, StoreError> {
        self.authenticated()?.get_file(key, dest)
    }

    fn put_file(&self, key: &Key, source: &Path, if_absent: bool) -> Result<PutOutcome, StoreError> {
        self.authenticated()?.put_file(key, source, if_absent)
    }

    fn requests_per_put(&self, _if_absent: bool) -> u64 {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::AzureStore;

    #[test]
    fn given_an_account_container_and_prefix_when_built_then_the_base_ends_with_a_slash_and_keeps_the_prefix() {
        assert_eq!(AzureStore::new("acct", "sccache-cache", "/v1/", false).base, "https://acct.blob.core.windows.net/sccache-cache/v1/");
        assert_eq!(AzureStore::new("acct", "sccache-cache", "", true).base, "https://acct.blob.core.windows.net/sccache-cache/");
    }
}
