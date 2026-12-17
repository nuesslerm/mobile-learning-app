use serde_json::Value;
use std::io::ErrorKind;
use std::path::PathBuf;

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
        let Some(home) = std::env::var_os("HOME") else { return Self::default_drivers(); };
        let path = PathBuf::from(home).join(".config/wf/cache.json");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Self::default_drivers(),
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
            None => Nx::Blob,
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
            None => Sccache::Blob,
            Some(value) => match value.as_str() {
                Some("disk") => Sccache::Disk,
                Some("blob") => Sccache::Blob,
                Some("github-actions" | "off") => Sccache::External,
                _ => return Err("sccache must be disk, blob, github-actions, or off"),
            },
        };
        Ok(Self { nx, sccache })
    }

    fn default_drivers() -> Result<Self, String> {
        match std::env::var("WF_CACHE_DEFAULT").as_deref() {
            Ok("local") => Ok(Self { nx: Nx::Local, sccache: Sccache::Disk }),
            Ok("blob" | "") | Err(std::env::VarError::NotPresent) => Ok(Self { nx: Nx::Blob, sccache: Sccache::Blob }),
            _ => Err("WF_CACHE_DEFAULT must be local or blob".into()),
        }
    }
}
