//! The composition root: which adapter serves which registry, and where the values come from (the environment, then the vault).
use crate::infrastructure::cargo_publish::CargoPublish;
use crate::infrastructure::git_sparse::GitSparse;
use crate::infrastructure::index_source::PublicIndex;
use crate::domain::libraries::{Catalog, Registry};
use crate::domain::ports::{Failure, IndexSource, Publisher};
use blob_cache::infrastructure::{Auth, HttpStore, Side};

pub fn resolve(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty()).or_else(|| secrets::load_values(&[name]).get(name).cloned().flatten())
}

/// A registry's `url`, with `env:NAME` read from that variable.
pub fn url_of(registry: &Registry) -> Result<Option<String>, Failure> {
    match registry.url.as_deref().map(|u| u.strip_prefix("env:").map_or(Ok(u.to_string()), |var| resolve(var).ok_or(var))) {
        None => Ok(None),
        Some(Ok(url)) => Ok(Some(url)),
        Some(Err(var)) => Err(Failure::new(format!("{var} does not resolve (the environment, then the vault)")).next(format!("set {var}; `wf secret set {var}` stores it"))),
    }
}

fn token_of(registry: &Registry) -> Result<Option<String>, Failure> {
    match registry.token_env.as_deref() {
        None => Ok(None),
        Some(var) => resolve(var).map(Some).ok_or_else(|| Failure::new(format!("{var} does not resolve (the environment, then the vault)")).next(format!("set {var}"))),
    }
}

/// The registry's index as readers see it: a public GET at `indexUrl`.
pub fn index_source(registry: &Registry) -> Result<Box<dyn IndexSource>, Failure> {
    let url = registry.index_url.as_deref().ok_or_else(|| Failure::new(format!("registry {} has no indexUrl", registry.alias)).next("set indexUrl to the registry's public `<base>/index/` in libraries.json"))?;
    Ok(Box::new(PublicIndex::new(Box::new(HttpStore::new(Side::new(url, Auth::None), None)))))
}

pub fn publisher(registry: &Registry) -> Result<Box<dyn Publisher>, Failure> {
    match registry.publish.as_deref() {
        Some("git-sparse") => {
            let index_url = registry.index_url.as_deref().ok_or_else(|| Failure::new(format!("registry {} has no indexUrl", registry.alias)).next("set indexUrl to the registry's public `<base>/registry/index/` in libraries.json"))?;
            Ok(Box::new(GitSparse::new(wf_kit::root::repo_root(), index_url)?))
        }
        Some("cargo-publish") => {
            let token = token_of(registry)?.ok_or_else(|| Failure::new(format!("registry {} names no tokenEnv", registry.alias)))?;
            let index = if registry.kind == "crates-io" { None } else { url_of(registry)? };
            Ok(Box::new(CargoPublish::new(registry.clone(), index, token)))
        }
        Some(other) => Err(Failure::new(format!("the {other} publisher is not built yet (npm registries are a later slice)"))),
        None => Err(Failure::new(format!("registry {} is read-only: libraries.json gives it no publish adapter", registry.alias))),
    }
}

/// The first registry whose index readers can fetch from us: the repository itself.
pub fn first_indexed(catalog: &Catalog) -> Option<&Registry> {
    catalog.registries.iter().find(|r| r.publish.as_deref() == Some("git-sparse"))
}
