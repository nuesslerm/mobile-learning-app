//! `BlobAdmin` over the `az` CLI and the operator's Azure login: usage, listing and deletion of the Nx container, which the
//! data plane's bearer token never does. Names are as the store keys them, without the container's `v1/shared/` root.
use crate::infrastructure::oci_cli::parse_utc_ms;
use crate::ports::{BlobAdmin, ObjectInfo, StoreError, Usage};
use serde_json::Value;
use std::process::{Command, Stdio};

pub const ACCOUNT: &str = "mybuildcache2026";
const CONTAINER: &str = "nx-cache";
const ROOT: &str = "v1/shared/";
const DELETE_WORKERS: usize = 8;

pub struct AzureCli {
    account: String,
}

impl AzureCli {
    pub fn new(account: &str) -> AzureCli {
        AzureCli { account: account.to_string() }
    }

    fn az(&self, args: &[&str]) -> Result<String, StoreError> {
        let _span = tracing::info_span!("external.az").entered();
        let verb = args.iter().take(3).copied().collect::<Vec<_>>().join(" ");
        let out = waits::output(Command::new("az")
            .args(args)
            .args(["--account-name", &self.account, "--auth-mode", "login", "--only-show-errors", "-o", "json"])
            .stdin(Stdio::null()), std::time::Duration::from_secs(600))
            .map_err(|error| StoreError::Unreachable(format!("az {verb}: {error} (the admin verbs need the az CLI and `az login`)")))?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
        let said: String = String::from_utf8_lossy(&out.stderr).chars().take(300).collect();
        Err(StoreError::Unreachable(format!("az {verb}: {said}")))
    }
}

fn object(row: &Value) -> Option<ObjectInfo> {
    let name = row["name"].as_str()?.strip_prefix(ROOT)?.to_string();
    let props = &row["properties"];
    Some(ObjectInfo {
        name,
        bytes: props["contentLength"].as_u64().unwrap_or(0),
        created_ms: props["creationTime"].as_str().and_then(parse_utc_ms).unwrap_or(0),
        etag: props["etag"].as_str().map(str::to_string),
    })
}

impl BlobAdmin for AzureCli {
    fn usage(&self) -> Result<Usage, StoreError> {
        let all = self.list("")?;
        Ok(Usage { stored_bytes: all.iter().map(|o| o.bytes).sum(), objects: all.len() as u64, requests_this_month: None })
    }

    fn list(&self, prefix: &str) -> Result<Vec<ObjectInfo>, StoreError> {
        let full = format!("{ROOT}{prefix}");
        let text = self.az(&["storage", "blob", "list", "-c", CONTAINER, "--prefix", &full, "--num-results", "*"])?;
        let rows: Value = serde_json::from_str(&text).map_err(|error| StoreError::Unreachable(format!("az storage blob list: unreadable answer: {error}")))?;
        Ok(rows.as_array().map(|rows| rows.iter().filter_map(object).collect()).unwrap_or_default())
    }

    fn delete(&self, names: &[String]) -> Result<usize, StoreError> {
        let chunk = names.len().div_ceil(DELETE_WORKERS).max(1);
        let results: Vec<Result<usize, StoreError>> = std::thread::scope(|scope| {
            let workers: Vec<_> = names
                .chunks(chunk)
                .map(|part| {
                    scope.spawn(move || {
                        for name in part {
                            let full = format!("{ROOT}{name}");
                            self.az(&["storage", "blob", "delete", "-c", CONTAINER, "-n", &full])?;
                        }
                        Ok(part.len())
                    })
                })
                .collect();
            workers.into_iter().map(|w| w.join().unwrap_or_else(|_| Err(StoreError::Unreachable("az delete worker panicked".into())))).collect()
        });
        results.into_iter().sum::<Result<usize, StoreError>>()
    }
}

#[cfg(test)]
mod tests {
    use super::object;
    use serde_json::json;

    #[test]
    fn given_a_listed_blob_when_read_then_the_container_root_is_dropped_and_the_fields_are_kept() {
        let row = json!({ "name": "v1/shared/nx/abc", "properties": { "contentLength": 42, "creationTime": "2026-12-01T00:00:00+00:00", "etag": "\"0x1\"" } });

        let info = object(&row).unwrap();

        assert_eq!((info.name.as_str(), info.bytes), ("nx/abc", 42));
        assert_eq!(info.created_ms, 1_796_083_200_000);
    }

    #[test]
    fn given_a_blob_outside_the_root_when_read_then_it_is_ignored() {
        assert!(object(&json!({ "name": "other/abc", "properties": {} })).is_none());
    }
}
