use serde_json::Value;
use std::io::ErrorKind;
use std::path::PathBuf;

/// Where a layer keeps its entries: on this machine, or in the shared store.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Driver {
    Local,
    Blob,
}

pub(super) struct Drivers {
    pub targets: Driver,
    pub compiler: Driver,
}

impl Drivers {
    pub fn load() -> Result<Self, String> {
        let default = Self::default_driver()?;
        let Some(home) = std::env::var_os("HOME") else { return Ok(Self { targets: default, compiler: default }) };
        let path = PathBuf::from(home).join(".config/wf/cache.json");
        let config = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).ok().filter(Value::is_object).ok_or_else(|| format!("invalid {}: expected a JSON object", path.display()))?,
            Err(error) if error.kind() == ErrorKind::NotFound => Value::Null,
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };
        let driver = |layer: &str| match (&config, &config[layer]) {
            (Value::Null, _) => Ok(default),
            (_, Value::Null) => Ok(Driver::Blob),
            (_, value) => value.as_str().and_then(Driver::named).ok_or_else(|| format!("invalid {}: {layer} must be local or blob", path.display())),
        };
        Ok(Self { targets: driver("targets")?, compiler: driver("compiler")? })
    }

    fn default_driver() -> Result<Driver, String> {
        match std::env::var("WF_CACHE_DEFAULT").as_deref() {
            Ok("") | Err(std::env::VarError::NotPresent) => Ok(Driver::Blob),
            Ok(name) => Driver::named(name).ok_or_else(|| "WF_CACHE_DEFAULT must be local or blob".into()),
            Err(_) => Err("WF_CACHE_DEFAULT must be local or blob".into()),
        }
    }
}

impl Driver {
    fn named(name: &str) -> Option<Driver> {
        match name {
            "local" => Some(Driver::Local),
            "blob" => Some(Driver::Blob),
            _ => None,
        }
    }
}
