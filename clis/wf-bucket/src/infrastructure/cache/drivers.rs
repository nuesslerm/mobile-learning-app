use serde_json::Value;
use std::io::ErrorKind;
use std::path::PathBuf;

/// The storage account of the shared Nx task cache (public, not a secret).
const DEFAULT_AZURE_ACCOUNT: &str = "mybuildcache2026";

pub(super) enum Nx {
    Local,
    Azure { account: String, hosted: bool },
    Blob,
}

#[derive(PartialEq, Eq)]
pub(super) enum Sccache {
    Disk,
    Blob,
    External,
}

pub(super) struct Drivers {
    pub nx: Nx,
    pub sccache: Sccache,
}

impl Drivers {
    pub fn load() -> Result<Self, String> {
        let Some(home) = std::env::var_os("HOME") else { return Ok(Self::default_drivers()); };
        let path = PathBuf::from(home).join(".config/wf/cache.json");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default_drivers()),
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };
        Self::parse(&text).map_err(|reason| format!("invalid {}: {reason}", path.display()))
    }

    fn parse(text: &str) -> Result<Self, &'static str> {
        let config: Value = serde_json::from_str(text).map_err(|_| "expected a JSON object")?;
        if !config.is_object() {
            return Err("expected a JSON object");
        }
        let nx = match config.get("nx") {
            None => Nx::Local,
            Some(nx) => match nx["driver"].as_str() {
                Some("local") => Nx::Local,
                Some("blob") => Nx::Blob,
                Some("azure") => {
                    let account = nx["account"].as_str().ok_or("the Azure driver needs nx.account")?.to_string();
                    let hosted = match nx.get("namespace") {
                        None => false,
                        Some(value) if value == "developer" => false,
                        Some(value) if value == "hosted" => true,
                        _ => return Err("nx.namespace must be developer or hosted"),
                    };
                    Nx::Azure { account, hosted }
                }
                _ => return Err("nx.driver must be local, azure, or blob"),
            },
        };
        let sccache = match config.get("sccache") {
            None => Sccache::Disk,
            Some(value) => match value.as_str() {
                Some("disk") => Sccache::Disk,
                Some("blob") => Sccache::Blob,
                Some("github-actions" | "off") => Sccache::External,
                _ => return Err("sccache must be disk, blob, github-actions, or off"),
            },
        };
        Ok(Self { nx, sccache })
    }

    /// With no config file a local run uses the shared Azure Nx cache and the disk compiler cache; `WF_NX_AZURE_ACCOUNT` names another account.
    /// `WF_CACHE_DEFAULT=local` keeps Nx on disk and `WF_CACHE_DEFAULT=blob` selects the blob stores (the flow tests set it, so a fixture never
    /// reaches Azure). pnpm installs from its own disk store.
    fn default_drivers() -> Self {
        match std::env::var("WF_CACHE_DEFAULT").as_deref() {
            Ok("local") => return Self { nx: Nx::Local, sccache: Sccache::Disk },
            Ok("blob") => return Self { nx: Nx::Blob, sccache: Sccache::Blob },
            _ => {}
        }
        let account = std::env::var("WF_NX_AZURE_ACCOUNT").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| DEFAULT_AZURE_ACCOUNT.to_string());
        Self { nx: Nx::Azure { account, hosted: false }, sccache: Sccache::Disk }
    }
}
