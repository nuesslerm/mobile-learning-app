use super::{Scope, writes_for};
use blob_cache::adapters::HttpStore;
use blob_cache::{Stores, Writes};
use std::path::Path;
use std::time::Duration;

pub(super) fn open(root: &Path, scope: Scope, account: &str, hosted: bool) -> Result<(Stores, Writes), &'static str> {
    if !(3..=24).contains(&account.len()) || !account.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
        return Err("nx.account is not an Azure storage account name");
    }
    let args = ["account", "get-access-token", "--resource", "https://storage.azure.com/", "--query", "accessToken", "-o", "tsv", "--only-show-errors"];
    let token = wf_kit::proc::capture("az", &args.map(str::to_owned), Some(root), Some(Duration::from_secs(10)));
    if token.code != 0 || token.stdout.trim().is_empty() {
        return Err("Azure CLI could not obtain a Storage access token");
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
    let store = HttpStore::azure_blob(&base, token.stdout.trim().to_owned(), matches!(writes, Writes::Allowed));
    Ok((Stores::single("Azure Nx cache", store), writes))
}
