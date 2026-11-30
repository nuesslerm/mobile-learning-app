use super::{Scope, writes_for};
use blob_cache::adapters::HttpStore;
use blob_cache::domain::Key;
use blob_cache::ports::{BlobStore, PutOutcome, StoreError};
use blob_cache::{Stores, Writes};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

struct AzureBlob {
    root: PathBuf,
    base: String,
    write: bool,
    store: OnceLock<Result<HttpStore, &'static str>>,
}

impl AzureBlob {
    fn authenticated(&self) -> Result<&HttpStore, StoreError> {
        self.store.get_or_init(|| {
            let args = ["account", "get-access-token", "--resource", "https://storage.azure.com/", "--query", "accessToken", "-o", "tsv", "--only-show-errors"];
            let result = wf_kit::proc::capture("az", &args.map(str::to_owned), Some(&self.root), Some(Duration::from_secs(25)));
            let token = result.stdout.trim();
            if result.timed_out {
                Err("Azure CLI timed out obtaining a Storage access token")
            } else if result.code == 0 && !token.is_empty() {
                Ok(HttpStore::azure_blob(&self.base, token.to_owned(), self.write))
            } else if result.stderr.contains("AADSTS700024") {
                Err("Azure CLI OIDC assertion is outside its validity window (AADSTS700024)")
            } else {
                Err("Azure CLI could not obtain a Storage access token")
            }
        }).as_ref().map_err(|reason| StoreError::Credential((*reason).into()))
    }
}

impl BlobStore for AzureBlob {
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
}

pub(super) fn open(root: &Path, scope: Scope, account: &str, hosted: bool) -> Result<(Stores, Writes), &'static str> {
    if !(3..=24).contains(&account.len()) || !account.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
        return Err("nx.account is not an Azure storage account name");
    }
    let dev_ci = std::env::var("GITHUB_EVENT_NAME").as_deref() == Ok("push") && std::env::var("GITHUB_REF").as_deref() == Ok("refs/heads/dev");
    let local_macos = cfg!(target_os = "macos") && std::env::var_os("CI").is_none() && std::env::var_os("GITHUB_ACTIONS").is_none();
    let writes = if (hosted && dev_ci) || (!hosted && local_macos) {
        writes_for(root, scope, "azure-nx")
    } else {
        Writes::ReadOnly("Azure Nx cache writes are restricted to dev CI and authorized local macOS runs".into())
    };
    let platform = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let namespace = if hosted && platform == "macos" { "ci-" } else { "" };
    let base = format!("https://{account}.blob.core.windows.net/nx-cache/v1/{namespace}{platform}-{arch}/");
    let store = AzureBlob { root: root.to_path_buf(), base, write: matches!(writes, Writes::Allowed), store: OnceLock::new() };
    Ok((Stores::single("Azure Nx cache", store), writes))
}
