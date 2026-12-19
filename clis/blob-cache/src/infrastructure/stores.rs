//! Which blob stores a role uses, chosen in config. A value names one store by URL scheme (`par+https://`, `dav+https://`,
//! `s3://`, `azure://`, `file://`); a comma list names several, and each entry's place is set by `domain::placement`: every key has
//! its own order of the stores, weighted by what a GB costs on each (`data/store-prices.json`), a write goes to the first
//! `writeCopies` stores of that order and a read asks them in that order. A key with no kind (the generation pointer) is written to
//! every store. A store that fails is passed over and the key's next store takes the write (and it is left out after five failures in
//! a row); the error names the store only when none answers. A store written with a leading `-` is disabled, which is the same as not
//! declared. Credentials never go in a URL: an S3 pair and a bearer token come as separate values.
use crate::infrastructure::{Auth, AzureStore, DirStore, HttpStore, S3Location, Side};
use crate::domain::placement::{self, Prices, Used};
use crate::domain::{Budget, Key, StoreSplit};
use crate::domain::ports::{BlobStore, PutOutcome, StoreError};
use cli_http::Via;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

pub const S3_READ_CREDENTIAL: &str = "BLOB_S3_READ_CREDENTIAL";
pub const S3_WRITE_CREDENTIAL: &str = "BLOB_S3_WRITE_CREDENTIAL";
/// Providers that carry their own S3 key pair: `?credential=r2` reads `BLOB_S3_READ_CREDENTIAL_R2`, so one list can mix accounts.
pub const S3_PROVIDERS: [&str; 2] = ["r2", "b2"];
pub const DAV_READ_TOKEN: &str = "BLOB_DAV_READ_TOKEN";
pub const DAV_WRITE_TOKEN: &str = "BLOB_DAV_WRITE_TOKEN";

/// The config keys of one role: the store list of each plane, and the legacy single-link key each list falls back to.
pub struct Role {
    pub name: &'static str,
    pub stores: [&'static str; 2],
    pub legacy: [&'static str; 2],
}

pub const BUILD_CACHE: Role = Role {
    name: "build-cache",
    stores: ["BUILD_CACHE_READ_STORES", "BUILD_CACHE_WRITE_STORES"],
    legacy: ["BUILD_CACHE_READ_PAR_URL", "BUILD_CACHE_WRITE_PAR_URL"],
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Plane {
    Read,
    Write,
}

impl Plane {
    fn index(self) -> usize {
        self as usize
    }

    fn name(self) -> &'static str {
        if self == Plane::Read { "read" } else { "write" }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// A key the role needs does not resolve; each item names the key and what else would do.
    Missing(Vec<String>),
    /// A value is set and wrong. The text never repeats a value: it can hold a link.
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Missing(keys) => write!(f, "{} does not resolve", keys.join(" and ")),
            ConfigError::Invalid(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Every key `open` may read for this plane, for a caller that loads values from the environment and the vault in one call.
pub fn keys(role: &Role, write: bool) -> Vec<&'static str> {
    let mut keys = vec![role.stores[0], role.legacy[0], S3_READ_CREDENTIAL, DAV_READ_TOKEN];
    if write {
        keys.extend([role.stores[1], role.legacy[1], S3_WRITE_CREDENTIAL, DAV_WRITE_TOKEN]);
    }
    keys.extend(S3_PROVIDERS.iter().map(|p| credential_key(Plane::Read, Some(p))));
    if write {
        keys.extend(S3_PROVIDERS.iter().map(|p| credential_key(Plane::Write, Some(p))));
    }
    keys
}

fn credential_key(plane: Plane, provider: Option<&str>) -> &'static str {
    match (plane, provider) {
        (Plane::Read, None) => S3_READ_CREDENTIAL,
        (Plane::Write, None) => S3_WRITE_CREDENTIAL,
        (Plane::Read, Some("r2")) => "BLOB_S3_READ_CREDENTIAL_R2",
        (Plane::Write, Some("r2")) => "BLOB_S3_WRITE_CREDENTIAL_R2",
        (Plane::Read, Some("b2")) => "BLOB_S3_READ_CREDENTIAL_B2",
        (Plane::Write, Some("b2")) => "BLOB_S3_WRITE_CREDENTIAL_B2",
        (_, Some(_)) => unreachable!("the address parser only admits S3_PROVIDERS"),
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Spec {
    Par(String),
    Dav(String),
    S3 { bucket: String, prefix: String, endpoint: String, region: String, path_style: bool, conditional: bool, credential: Option<String> },
    /// `azure://account/container/prefix`: the signed-in `az` CLI is the credential.
    Azure { account: String, container: String, prefix: String },
    File(PathBuf),
}

impl Spec {
    fn scheme(&self) -> &'static str {
        match self {
            Spec::Par(_) => "par",
            Spec::Dav(_) => "dav",
            Spec::S3 { .. } => "s3",
            Spec::Azure { .. } => "azure",
            Spec::File(_) => "file",
        }
    }

    /// Where the store is, with no path, query or credential: what an error may say.
    fn label(&self) -> String {
        match self {
            Spec::Par(url) => format!("par+{}", origin(url)),
            Spec::Dav(url) => format!("dav+{}", origin(url)),
            Spec::S3 { bucket, endpoint, .. } => format!("s3://{bucket}@{}", authority(endpoint)),
            Spec::Azure { account, container, .. } => format!("azure://{account}/{container}"),
            Spec::File(dir) => format!("file://{}", dir.display()),
        }
    }

    /// The price row of the store's provider: the S3 key pair it is signed with, else its host; an Azure account is Azure.
    fn provider(&self) -> Option<&'static str> {
        match self {
            Spec::S3 { credential: Some(chosen), .. } => S3_PROVIDERS.into_iter().find(|p| *p == chosen.as_str()),
            Spec::S3 { endpoint, .. } => {
                let host = authority(endpoint);
                if host.ends_with(".r2.cloudflarestorage.com") {
                    Some("r2")
                } else if host.ends_with(".backblazeb2.com") {
                    Some("b2")
                } else {
                    None
                }
            }
            Spec::Azure { .. } => Some("azure"),
            _ => None,
        }
    }

    /// The short name the run's stats give the store: provider and bucket, never an endpoint, path or query.
    fn name(&self) -> String {
        match self {
            Spec::Par(url) => format!("par:{}", authority(url)),
            Spec::Dav(url) => format!("dav:{}", authority(url)),
            Spec::S3 { bucket, .. } => format!("{}:{bucket}", self.provider().unwrap_or("s3")),
            Spec::Azure { account, container, .. } => format!("azure:{account}/{container}"),
            Spec::File(dir) => format!("file:{}", dir.display()),
        }
    }
}

fn authority(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?']).next().unwrap_or_default()
}

fn origin(url: &str) -> String {
    let scheme = url.split_once("://").map_or("https", |(scheme, _)| scheme);
    format!("{scheme}://{}", authority(url))
}

fn loopback(url: &str) -> bool {
    let host = authority(url);
    let host = host.strip_prefix('[').and_then(|h| h.split(']').next()).unwrap_or_else(|| host.rsplit_once(':').map_or(host, |(h, _)| h));
    host == "localhost" || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// https, or plain http on this machine (the in-process doubles): a token or a signature never crosses a network in the clear.
fn transport_ok(url: &str) -> Result<(), String> {
    match url.split_once("://") {
        Some(("https", _)) => Ok(()),
        Some(("http", _)) if loopback(url) => Ok(()),
        Some(("http", _)) => Err("http is only accepted for a loopback host".into()),
        _ => Err("the address must start with https://".into()),
    }
}

fn percent_decode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or("a bad %-escape in a query value")?;
            out.push(hex);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "a query value is not UTF-8".into())
}

fn no_userinfo(url: &str) -> Result<(), String> {
    if authority(url).contains('@') {
        return Err("a credential in the URL is refused: give it as a separate value".into());
    }
    Ok(())
}

fn parse_spec(raw: &str) -> Result<Spec, String> {
    let Some((scheme, rest)) = raw.split_once("://") else { return Err("no scheme (par+https://, dav+https://, s3://, azure://, file://)".into()) };
    match scheme {
        "par+https" | "par+http" => {
            let url = format!("{}://{rest}", &scheme[4..]);
            transport_ok(&url)?;
            no_userinfo(&url)?;
            Ok(Spec::Par(url))
        }
        "dav+https" | "dav+http" => {
            let url = format!("{}://{rest}", &scheme[4..]);
            transport_ok(&url)?;
            no_userinfo(&url)?;
            if rest.contains('?') {
                return Err("a dav address takes no query".into());
            }
            Ok(Spec::Dav(url))
        }
        "file" => {
            let dir = rest.split('?').next().unwrap_or_default();
            if !dir.starts_with('/') || dir.len() < 2 {
                return Err("a file address is file:///absolute/dir".into());
            }
            Ok(Spec::File(PathBuf::from(dir)))
        }
        "s3" => parse_s3(rest),
        "azure" => parse_azure(rest),
        other if !other.is_empty() && other.len() <= 16 && other.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)) => Err(format!("unknown scheme {other}")),
        _ => Err("unknown scheme".into()),
    }
}

fn parse_azure(rest: &str) -> Result<Spec, String> {
    if rest.contains(['@', '?']) {
        return Err("an azure address is azure://account/container/prefix, with no credential or option".into());
    }
    let mut parts = rest.splitn(3, '/');
    let (account, container, prefix) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    if !(3..=24).contains(&account.len()) || !account.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
        return Err("the azure account is not a storage account name".into());
    }
    if container.is_empty() {
        return Err("an azure address needs a container".into());
    }
    Ok(Spec::Azure { account: account.to_string(), container: container.to_string(), prefix: prefix.to_string() })
}

fn parse_s3(rest: &str) -> Result<Spec, String> {
    // a secret key holds slashes, so the whole address is checked, not just its authority
    if rest.split('?').next().unwrap_or_default().contains('@') {
        return Err("a credential in the URL is refused: give the S3 key pair as a separate value".into());
    }
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (bucket, prefix) = path.split_once('/').unwrap_or((path, ""));
    if bucket.is_empty() {
        return Err("an s3 address is s3://bucket/prefix?endpoint=https://host".into());
    }
    let (mut endpoint, mut region, mut path_style, mut conditional, mut credential) = (None, "auto".to_string(), false, false, None);
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let flag = |v: &str| match v {
            "1" | "true" => Ok(true),
            "0" | "false" => Ok(false),
            _ => Err(format!("{name} is 1 or 0")),
        };
        match name {
            "endpoint" => endpoint = Some(percent_decode(value)?),
            "region" => region = percent_decode(value)?,
            "path_style" => path_style = flag(value)?,
            "conditional" => conditional = flag(value)?,
            "credential" if S3_PROVIDERS.contains(&value) => credential = Some(value.to_string()),
            "credential" => return Err(format!("credential is one of {}", S3_PROVIDERS.join(", "))),
            name if name.len() <= 24 && name.chars().all(|c| c.is_ascii_lowercase() || c == '_') => return Err(format!("unknown option {name} (endpoint, region, path_style, conditional, credential)")),
            _ => return Err("unknown option".into()),
        }
    }
    let endpoint = endpoint.filter(|e| !e.is_empty()).ok_or("an s3 address needs ?endpoint=https://host")?;
    transport_ok(&endpoint)?;
    no_userinfo(&endpoint)?;
    if region.is_empty() {
        return Err("region is empty".into());
    }
    Ok(Spec::S3 { bucket: bucket.to_string(), prefix: prefix.to_string(), endpoint, region, path_style, conditional, credential })
}

/// One item of a store list: `enabled` is false for an entry written with a leading `-`.
struct Item {
    enabled: bool,
    spec: Spec,
}

fn parse_list(list: &str, plane: Plane) -> Result<Vec<Item>, ConfigError> {
    let mut items = Vec::new();
    for (i, entry) in list.split(',').map(str::trim).filter(|e| !e.is_empty()).enumerate() {
        let (enabled, raw) = match entry.strip_prefix('-') {
            Some(rest) => (false, rest.trim_start()),
            None => (true, entry),
        };
        let spec = parse_spec(raw).map_err(|why| ConfigError::Invalid(format!("the {} store list, entry {}: {why}", plane.name(), i + 1)))?;
        items.push(Item { enabled, spec });
    }
    Ok(items)
}

fn nonempty(lookup: &dyn Fn(&str) -> Option<String>, key: &str) -> Option<String> {
    lookup(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// The plane's list from `role.stores`, else the legacy link as a one-element `par+https` list, else `None`.
fn items_of(role: &Role, plane: Plane, lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<Vec<Item>>, ConfigError> {
    let i = plane.index();
    if let Some(list) = nonempty(lookup, role.stores[i]) {
        return parse_list(&list, plane).map(Some);
    }
    Ok(nonempty(lookup, role.legacy[i]).map(|url| vec![Item { enabled: true, spec: Spec::Par(url) }]))
}

fn missing(role: &Role, plane: Plane) -> ConfigError {
    let i = plane.index();
    ConfigError::Missing(vec![format!("{} (or {})", role.legacy[i], role.stores[i])])
}

fn s3_pair(lookup: &dyn Fn(&str) -> Option<String>, plane: Plane, provider: Option<&str>, index: usize) -> Result<(String, String), ConfigError> {
    let key = credential_key(plane, provider);
    let value = nonempty(lookup, key).ok_or_else(|| ConfigError::Missing(vec![key.to_string()]))?;
    match value.split_once(':') {
        Some((access, secret)) if !access.is_empty() && !secret.is_empty() => Ok((access.to_string(), secret.to_string())),
        _ => Err(ConfigError::Invalid(format!("{key} is not ACCESS:SECRET (store {})", index + 1))),
    }
}

/// A member that fails this many calls in a row is left out for the rest of the run: a capped or revoked store would otherwise cost a failing call per object.
const DOWN_AFTER: u32 = 5;

struct Member {
    /// Where the store is; also its name in the placement hash, so it must not change between machines or runs.
    label: String,
    name: String,
    provider: Option<&'static str>,
    weight: f64,
    store: Arc<dyn BlobStore>,
    failures: AtomicU32,
}

impl Member {
    fn new(label: String, store: Arc<dyn BlobStore>) -> Member {
        Member { name: label.clone(), label, provider: None, weight: 1.0, store, failures: AtomicU32::new(0) }
    }

    fn again(&self) -> Member {
        Member { label: self.label.clone(), name: self.name.clone(), provider: self.provider, weight: self.weight, store: self.store.clone(), failures: AtomicU32::new(0) }
    }

    fn is_down(&self) -> bool {
        self.failures.load(Ordering::Relaxed) >= DOWN_AFTER
    }

    fn worked(&self) {
        self.failures.store(0, Ordering::Relaxed);
    }

    /// Counts a failure, says once on stderr that the store is out for the run, and returns the error naming it.
    fn failed(&self, error: StoreError) -> StoreError {
        if self.failures.fetch_add(1, Ordering::Relaxed) + 1 == DOWN_AFTER {
            eprintln!("wf: build cache store {} unavailable ({}); the other stores carry on", self.label, scrub(&error));
        }
        Stores::named(&self.label, error)
    }
}

/// The class of a store error, without its text: what the "unavailable" line may say.
fn scrub(error: &StoreError) -> &'static str {
    match error {
        StoreError::Unreachable(_) => "unreachable",
        StoreError::Credential(_) => "credential refused",
        StoreError::Rejected(_) => "rejected",
    }
}

/// What one member answered, for the run's split.
#[derive(Default)]
struct Counts {
    calls: AtomicU64,
    hits: AtomicU64,
    puts: AtomicU64,
    failures: AtomicU64,
    bytes_read: AtomicU64,
    bytes_written: AtomicU64,
}

impl Counts {
    fn add(counter: &AtomicU64, n: u64) {
        counter.fetch_add(n, Ordering::Relaxed);
    }
}

fn fresh_counts(n: usize) -> Arc<Vec<Counts>> {
    Arc::new((0..n).map(|_| Counts::default()).collect())
}

/// The stores of one role and plane pair, used as one `BlobStore`. A clone shares the members, their down state and the counts.
#[derive(Clone)]
pub struct Stores {
    members: Arc<Vec<Member>>,
    counts: Arc<Vec<Counts>>,
    copies: usize,
}

impl fmt::Debug for Stores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.labels()).finish()
    }
}

impl Stores {
    fn of(members: Vec<Member>, copies: usize) -> Stores {
        Stores { counts: fresh_counts(members.len()), members: Arc::new(members), copies: copies.max(1) }
    }

    /// The same stores minus those whose label starts with `prefix`: a check that cannot reach one kind (Azure without an `az` sign-in) leaves it out.
    /// The others keep their weights, so every key they came first for still comes to them.
    pub fn without(&self, prefix: &str) -> Stores {
        Stores::of(self.members.iter().filter(|m| !m.label.starts_with(prefix)).map(Member::again).collect(), self.copies)
    }

    /// The same stores, writing each entry to `copies` of them (at least one).
    pub fn with_copies(&self, copies: usize) -> Stores {
        Stores { copies: copies.max(1), ..self.clone() }
    }

    /// The same stores minus those of `provider` (its hard stop was reached).
    pub fn without_provider(&self, provider: &str) -> Stores {
        Stores::of(self.members.iter().filter(|m| m.provider != Some(provider)).map(Member::again).collect(), self.copies)
    }

    /// The providers of the members that name one.
    pub fn providers(&self) -> Vec<&str> {
        self.members.iter().filter_map(|m| m.provider).collect()
    }

    /// The same members and down state with counts of their own, so two caches over one list each report their own split.
    pub fn with_own_counts(&self) -> Stores {
        Stores { counts: fresh_counts(self.members.len()), ..self.clone() }
    }

    /// The stores weighed again with each provider's use this month (`placement::used_from_costs`): a spent free tier costs weight.
    pub fn with_usage(&self, used: &BTreeMap<String, Used>) -> Stores {
        let stores: Vec<(Option<&str>, Used)> = self.members.iter().map(|m| (m.provider, m.provider.map(|p| used.get(p).copied().unwrap_or_else(|| Prices::committed().conservative_usage(p, &serde_json::Value::Null))).unwrap_or_default())).collect();
        let weights = Prices::committed().weights(&stores, load_gb());
        let members = self.members.iter().zip(weights).map(|(m, weight)| Member { weight, ..m.again() }).collect();
        Stores::of(members, self.copies)
    }

    /// Each store's name and the share of keys it comes first for.
    pub fn shares(&self) -> Vec<(String, f64)> {
        let total: f64 = self.members.iter().map(|m| m.weight).sum();
        self.members.iter().map(|m| (m.name.clone(), if total > 0.0 { m.weight / total } else { 0.0 })).collect()
    }

    /// The members in the order `key` uses them.
    fn order(&self, key: &Key) -> Vec<usize> {
        let named: Vec<(&str, f64)> = self.members.iter().map(|m| (m.label.as_str(), m.weight)).collect();
        placement::order(key.as_str(), &named)
    }

    /// Where each store is, as an error would say it.
    pub fn labels(&self) -> Vec<String> {
        self.members.iter().map(|m| m.label.clone()).collect()
    }

    /// Each store with its label, for a check that must reach every one (a plain read stops at the first hit).
    pub fn members(&self) -> impl Iterator<Item = (&str, &dyn BlobStore)> {
        self.members.iter().map(|m| (m.label.as_str(), m.store.as_ref()))
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// A single store as a one-member set, for a caller or a test that already holds one.
    pub fn single(label: &str, store: impl BlobStore + 'static) -> Stores {
        Stores::of(vec![Member::new(label.to_string(), Arc::new(store))], 1)
    }

    fn named(label: &str, error: StoreError) -> StoreError {
        match error {
            StoreError::Unreachable(why) => StoreError::Unreachable(format!("store {label}: {why}")),
            StoreError::Credential(why) => StoreError::Credential(format!("store {label}: {why}")),
            StoreError::Rejected(why) => StoreError::Rejected(format!("store {label}: {why}")),
        }
    }
}

/// Builds the stores of `role`: `Ok(None)` when no store is declared (every entry disabled), which is a run with no shared cache.
/// With `write` the write plane is resolved too and its list must line up with the read list, entry for entry.
pub fn open(role: &Role, write: bool, lookup: &dyn Fn(&str) -> Option<String>, via: Via) -> Result<Option<Stores>, ConfigError> {
    let Some(reads) = items_of(role, Plane::Read, lookup)? else { return Err(missing(role, Plane::Read)) };
    let writes = if write {
        match items_of(role, Plane::Write, lookup)? {
            Some(items) => Some(items),
            None if reads.iter().any(|i| i.enabled) => return Err(missing(role, Plane::Write)),
            None => None,
        }
    } else {
        None
    };
    if let Some(writes) = &writes {
        let enabled = |items: &[Item]| items.iter().map(|i| i.enabled).collect::<Vec<_>>();
        if enabled(&reads) != enabled(writes) {
            return Err(ConfigError::Invalid(format!("the {} read list has {} entries and its write list {}, or they enable different stores: they must line up entry for entry", role.name, reads.len(), writes.len())));
        }
    }
    let mut members: Vec<Member> = Vec::new();
    for (i, read) in reads.iter().enumerate().filter(|(_, r)| r.enabled) {
        let write = writes.as_ref().map(|w| &w[i].spec);
        if let Some(write) = write.filter(|w| w.scheme() != read.spec.scheme()) {
            return Err(ConfigError::Invalid(format!("store {}: read is {} but write is {}", i + 1, read.spec.scheme(), write.scheme())));
        }
        let mut name = read.spec.name();
        if members.iter().any(|m| m.name == name) {
            name = format!("{name}#{}", i + 1);
        }
        let member = Member::new(read.spec.label(), Arc::from(build(i, &read.spec, write, lookup, via.clone())?));
        members.push(Member { name, provider: read.spec.provider(), ..member });
    }
    if members.is_empty() {
        return Ok(None);
    }
    Ok(Some(Stores::of(members, Prices::committed().write_copies()).with_usage(&BTreeMap::new())))
}

/// The cache's expected size, the load the weights are worked out for: what the budget lets it store.
fn load_gb() -> f64 {
    Budget::committed().stored_bytes as f64 / 1e9
}

fn build(i: usize, read: &Spec, write: Option<&Spec>, lookup: &dyn Fn(&str) -> Option<String>, via: Via) -> Result<Box<dyn BlobStore>, ConfigError> {
    let token = |key: &str| nonempty(lookup, key).ok_or_else(|| ConfigError::Missing(vec![key.to_string()]));
    Ok(match (read, write) {
        (Spec::Par(r), w) => {
            let write = w.map(|w| if let Spec::Par(url) = w { Side::new(url, Auth::None) } else { unreachable!("schemes were checked") });
            Box::new(HttpStore::new(Side::new(r, Auth::None), write).via(via))
        }
        (Spec::Dav(r), w) => {
            let write = match w {
                Some(Spec::Dav(url)) => Some(Side::new(url, Auth::Bearer(token(DAV_WRITE_TOKEN)?))),
                _ => None,
            };
            Box::new(HttpStore::new(Side::new(r, Auth::Bearer(token(DAV_READ_TOKEN)?)), write).via(via))
        }
        (Spec::Azure { account, container, prefix }, w) => {
            if w.is_some_and(|w| w != read) {
                return Err(ConfigError::Invalid(format!("store {}: an azure store has one address, the read and write lists name two", i + 1)));
            }
            Box::new(AzureStore::new(account, container, prefix, w.is_some()))
        }
        (Spec::File(r), w) => {
            if w.is_some_and(|w| w != read) {
                return Err(ConfigError::Invalid(format!("store {}: a file store has one directory, the read and write lists name two", i + 1)));
            }
            Box::new(DirStore::new(r))
        }
        (read @ Spec::S3 { .. }, w) => {
            let side = |spec: &Spec, plane: Plane| -> Result<Side, ConfigError> {
                let Spec::S3 { bucket, prefix, endpoint, region, path_style, credential, .. } = spec else { unreachable!("schemes were checked") };
                let (access, secret) = s3_pair(lookup, plane, credential.as_deref(), i)?;
                Ok(Side::s3(&S3Location { endpoint, bucket, prefix, virtual_host: !path_style }, Auth::s3(&access, &secret, region)))
            };
            let conditional = matches!(w.unwrap_or(read), Spec::S3 { conditional: true, .. });
            let write = w.map(|w| side(w, Plane::Write)).transpose()?;
            Box::new(HttpStore::new(side(read, Plane::Read)?, write).conditional_put(conditional).via(via))
        }
    })
}

impl BlobStore for Stores {
    fn get(&self, key: &Key) -> Result<Option<Vec<u8>>, StoreError> {
        self.first_hit(key, |store| store.get(key), |found| found.as_ref().map(|body| body.len() as u64))
    }

    fn exists(&self, key: &Key) -> Result<bool, StoreError> {
        self.first_hit(key, |store| store.exists(key), |found| found.then_some(0))
    }

    fn put(&self, key: &Key, body: &[u8], if_absent: bool) -> Result<PutOutcome, StoreError> {
        self.write(key, body.len() as u64, |store| store.put(key, body, if_absent))
    }

    fn get_file(&self, key: &Key, dest: &Path) -> Result<bool, StoreError> {
        self.first_hit(key, |store| store.get_file(key, dest), |found| found.then(|| std::fs::metadata(dest).map_or(0, |m| m.len())))
    }

    fn put_file(&self, key: &Key, source: &Path, if_absent: bool) -> Result<PutOutcome, StoreError> {
        let bytes = std::fs::metadata(source).map_or(0, |m| m.len());
        self.write(key, bytes, |store| store.put_file(key, source, if_absent))
    }

    /// What a write of one entry may cost: the dearest `copies` stores, as any of them can be the key's first.
    fn requests_per_put(&self, if_absent: bool) -> u64 {
        let mut each: Vec<u64> = self.members.iter().map(|m| m.store.requests_per_put(if_absent)).collect();
        each.sort_unstable_by(|a, b| b.cmp(a));
        each.into_iter().take(self.copies).sum()
    }

    fn split(&self) -> Vec<StoreSplit> {
        if self.members.len() < 2 {
            return Vec::new();
        }
        let read = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        self.shares()
            .into_iter()
            .zip(self.counts.iter())
            .map(|((name, share), c)| StoreSplit {
                name,
                share_ppm: (share * 1e6).round() as u64,
                calls: read(&c.calls),
                hits: read(&c.hits),
                puts: read(&c.puts),
                failures: read(&c.failures),
                bytes_read: read(&c.bytes_read),
                bytes_written: read(&c.bytes_written),
            })
            .collect()
    }
}

impl Stores {
    /// Asks the stores in the key's order and returns the first hit; `hit` gives the bytes a hit brought. A store that fails is passed over, so a
    /// capped or revoked one never hides the others; the failure is the answer only when no store answered at all, which is also how a list of one behaves.
    fn first_hit<T: Default>(&self, key: &Key, mut ask: impl FnMut(&dyn BlobStore) -> Result<T, StoreError>, hit: impl Fn(&T) -> Option<u64>) -> Result<T, StoreError> {
        let (mut answered, mut first): (bool, Option<StoreError>) = (false, None);
        for i in self.order(key) {
            let (member, counts) = (&self.members[i], &self.counts[i]);
            if member.is_down() {
                continue;
            }
            Counts::add(&counts.calls, 1);
            match ask(member.store.as_ref()) {
                Ok(value) => {
                    member.worked();
                    if let Some(bytes) = hit(&value) {
                        Counts::add(&counts.hits, 1);
                        Counts::add(&counts.bytes_read, bytes);
                        return Ok(value);
                    }
                    answered = true;
                }
                Err(error) => {
                    Counts::add(&counts.failures, 1);
                    first.get_or_insert(member.failed(error));
                }
            }
        }
        match (answered, first) {
            (false, Some(error)) => Err(error),
            (false, None) if !self.members.is_empty() => Err(StoreError::Unreachable("every store of the list is unavailable".into())),
            _ => Ok(T::default()),
        }
    }

    /// Writes to the first `copies` stores of the key's order that take it (every store for a key with no kind); a store that is down or fails
    /// hands the write to the key's next store. The write counts when any store took it; it fails, with the first error, only when none did.
    fn write(&self, key: &Key, bytes: u64, mut send: impl FnMut(&dyn BlobStore) -> Result<PutOutcome, StoreError>) -> Result<PutOutcome, StoreError> {
        let wanted = if key.kind().is_some() { self.copies } else { self.members.len() };
        let (mut outcome, mut took, mut first): (Option<PutOutcome>, usize, Option<StoreError>) = (None, 0, None);
        for i in self.order(key) {
            if took == wanted {
                break;
            }
            let (member, counts) = (&self.members[i], &self.counts[i]);
            if member.is_down() {
                continue;
            }
            Counts::add(&counts.calls, 1);
            match send(member.store.as_ref()) {
                Ok(result) => {
                    member.worked();
                    took += 1;
                    if result == PutOutcome::Stored {
                        Counts::add(&counts.puts, 1);
                        Counts::add(&counts.bytes_written, bytes);
                    }
                    if result == PutOutcome::Stored || outcome.is_none() {
                        outcome = Some(result);
                    }
                }
                Err(error) => {
                    Counts::add(&counts.failures, 1);
                    first.get_or_insert(member.failed(error));
                }
            }
        }
        match (outcome, first) {
            (Some(outcome), _) => Ok(outcome),
            (None, Some(error)) => Err(error),
            (None, None) => Err(StoreError::Unreachable("every store of the list is unavailable".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_PROVIDERS: &str = "s3://a/p?endpoint=https://r2.example&credential=r2,s3://b/p?endpoint=https://b2.example&credential=b2";

    fn lookup_with(values: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |key| values.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
    }

    #[test]
    fn given_two_providers_in_one_list_when_one_key_pair_is_missing_then_the_error_names_that_providers_key() {
        let lookup = lookup_with(&[("BUILD_CACHE_READ_STORES", TWO_PROVIDERS), ("BLOB_S3_READ_CREDENTIAL_R2", "id:secret")]);

        let error = open(&BUILD_CACHE, false, &lookup, Via::Direct).err().unwrap();

        assert_eq!(error, ConfigError::Missing(vec!["BLOB_S3_READ_CREDENTIAL_B2".to_string()]));
    }

    #[test]
    fn given_two_providers_with_their_own_key_pairs_when_opened_then_both_are_members() {
        let lookup = lookup_with(&[("BUILD_CACHE_READ_STORES", TWO_PROVIDERS), ("BLOB_S3_READ_CREDENTIAL_R2", "id:secret"), ("BLOB_S3_READ_CREDENTIAL_B2", "id:secret")]);

        let stores = open(&BUILD_CACHE, false, &lookup, Via::Direct).unwrap().unwrap();

        assert_eq!(stores.len(), 2);
    }

    #[test]
    fn given_an_azure_address_when_parsed_then_it_names_account_container_and_prefix_and_refuses_a_credential() {
        let items = parse_list("azure://mybuildcache2026/sccache-cache/v1", Plane::Read).unwrap();
        assert_eq!(items[0].spec, Spec::Azure { account: "mybuildcache2026".into(), container: "sccache-cache".into(), prefix: "v1".into() });
        assert!(parse_list("azure://acct@mybuildcache2026/c", Plane::Read).is_err());
        assert!(parse_list("azure://mybuildcache2026", Plane::Read).is_err());
    }

    #[test]
    fn given_r2_b2_and_azure_in_one_list_when_opened_then_all_three_are_members_in_order() {
        let list: &'static str = Box::leak(format!("{TWO_PROVIDERS},azure://mybuildcache2026/sccache-cache").into_boxed_str());
        let values: &'static [(&'static str, &'static str)] = Box::leak(Box::new([("BUILD_CACHE_READ_STORES", list), ("BLOB_S3_READ_CREDENTIAL_R2", "id:secret"), ("BLOB_S3_READ_CREDENTIAL_B2", "id:secret")]));
        let lookup = lookup_with(values);

        let stores = open(&BUILD_CACHE, false, &lookup, Via::Direct).unwrap().unwrap();

        assert_eq!(stores.labels(), ["s3://a@r2.example", "s3://b@b2.example", "azure://mybuildcache2026/sccache-cache"]);
    }

    #[test]
    fn given_three_providers_when_the_azure_store_is_left_out_then_the_two_s3_stores_remain_in_order() {
        let list: &'static str = Box::leak(format!("{TWO_PROVIDERS},azure://mybuildcache2026/sccache-cache").into_boxed_str());
        let values: &'static [(&'static str, &'static str)] = Box::leak(Box::new([("BUILD_CACHE_READ_STORES", list), ("BLOB_S3_READ_CREDENTIAL_R2", "id:secret"), ("BLOB_S3_READ_CREDENTIAL_B2", "id:secret")]));
        let stores = open(&BUILD_CACHE, false, &lookup_with(values), Via::Direct).unwrap().unwrap();

        let without = stores.without("azure://");

        assert_eq!(without.labels(), ["s3://a@r2.example", "s3://b@b2.example"]);
    }

    struct Broken(std::sync::atomic::AtomicU32);

    impl BlobStore for Broken {
        fn get(&self, _: &Key) -> Result<Option<Vec<u8>>, StoreError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Err(StoreError::Credential("403".into()))
        }
        fn put(&self, _: &Key, _: &[u8], _: bool) -> Result<PutOutcome, StoreError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Err(StoreError::Credential("403".into()))
        }
        fn exists(&self, _: &Key) -> Result<bool, StoreError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Err(StoreError::Credential("403".into()))
        }
        fn get_file(&self, _: &Key, _: &Path) -> Result<bool, StoreError> {
            Err(StoreError::Credential("403".into()))
        }
        fn put_file(&self, _: &Key, _: &Path, _: bool) -> Result<PutOutcome, StoreError> {
            Err(StoreError::Credential("403".into()))
        }
    }

    struct Memory(std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>);

    impl BlobStore for Memory {
        fn get(&self, key: &Key) -> Result<Option<Vec<u8>>, StoreError> {
            Ok(self.0.lock().unwrap().get(&format!("{key:?}")).cloned())
        }
        fn put(&self, key: &Key, body: &[u8], _: bool) -> Result<PutOutcome, StoreError> {
            self.0.lock().unwrap().insert(format!("{key:?}"), body.to_vec());
            Ok(PutOutcome::Stored)
        }
        fn exists(&self, key: &Key) -> Result<bool, StoreError> {
            Ok(self.0.lock().unwrap().contains_key(&format!("{key:?}")))
        }
        fn get_file(&self, _: &Key, _: &Path) -> Result<bool, StoreError> {
            Ok(false)
        }
        fn put_file(&self, _: &Key, _: &Path, _: bool) -> Result<PutOutcome, StoreError> {
            Ok(PutOutcome::Stored)
        }
    }

    impl Memory {
        fn holds(&self, key: &Key) -> bool {
            self.0.lock().unwrap().contains_key(&format!("{key:?}"))
        }
    }

    /// A list whose order is fixed by the weights: a store weighted 0 comes after every store weighted above 0, for every key.
    fn listed(members: Vec<(&str, Arc<dyn BlobStore>, f64)>) -> Stores {
        Stores::of(members.into_iter().map(|(label, store, weight)| Member { weight, ..Member::new(label.into(), store) }).collect(), 1)
    }

    fn probe(name: &str) -> Key {
        Key::new(crate::domain::Kind::Probe, crate::domain::Generation::default(), name).unwrap()
    }

    fn two(broken: &Arc<Broken>) -> (Stores, Key) {
        (listed(vec![("broken", broken.clone(), 1.0), ("memory", Arc::new(Memory(Default::default())), 0.0)]), probe("k"))
    }

    #[test]
    fn given_the_keys_first_store_failing_when_an_entry_is_written_then_the_keys_next_store_takes_it_and_serves_it() {
        // Given a list whose first store, for every key, refuses every call
        let (broken, memory) = (Arc::new(Broken(Default::default())), Arc::new(Memory(Default::default())));
        let stores = listed(vec![("broken", broken.clone(), 1.0), ("memory", memory.clone(), 0.0)]);

        // When an entry is written and read
        let (put, read) = (stores.put(&probe("k"), b"v", true), stores.get(&probe("k")));

        // Then the write landed on the next store of the key's order, and the read came from there
        assert_eq!((put, read), (Ok(PutOutcome::Stored), Ok(Some(b"v".to_vec()))));
        assert!(memory.holds(&probe("k")));
        assert_eq!(stores.split().iter().map(|s| (s.name.as_str(), s.puts, s.failures)).collect::<Vec<_>>(), [("broken", 0, 2), ("memory", 1, 0)]);
    }

    #[test]
    fn given_two_working_stores_when_entries_are_written_then_each_lands_on_one_store_and_the_generation_pointer_on_both() {
        // Given two stores of equal weight
        let (a, b) = (Arc::new(Memory(Default::default())), Arc::new(Memory(Default::default())));
        let stores = listed(vec![("a", a.clone(), 1.0), ("b", b.clone(), 1.0)]);

        // When 200 entries and the generation pointer are written
        for i in 0..200 {
            stores.put(&probe(&format!("e{i}")), b"v", false).unwrap();
        }
        stores.put(&Key::generation_pointer(), b"1", false).unwrap();

        // Then every entry is in exactly one store, both stores carry some, and the pointer is in each
        let in_a = (0..200).filter(|i| a.holds(&probe(&format!("e{i}")))).count();
        assert!((0..200).all(|i| a.holds(&probe(&format!("e{i}"))) != b.holds(&probe(&format!("e{i}")))));
        assert!((60..140).contains(&in_a), "{in_a} of 200 in a");
        assert!(a.holds(&Key::generation_pointer()) && b.holds(&Key::generation_pointer()));

        // And with two copies an entry is in both
        stores.with_copies(2).put(&probe("twice"), b"v", false).unwrap();
        assert!(a.holds(&probe("twice")) && b.holds(&probe("twice")));
    }

    #[test]
    fn given_one_list_used_by_two_caches_when_each_has_its_own_counts_then_each_split_shows_only_its_own_calls() {
        let stores = listed(vec![("a", Arc::new(Memory(Default::default())), 1.0), ("b", Arc::new(Memory(Default::default())), 1.0)]);
        let (mine, theirs) = (stores.with_own_counts(), stores.with_own_counts());

        mine.put(&probe("k"), b"12345", false).unwrap();
        let _ = mine.get(&probe("k"));

        let calls = |s: &Stores| s.split().iter().map(|row| row.calls).sum::<u64>();
        assert_eq!((calls(&mine), calls(&theirs)), (2, 0));
        assert_eq!(mine.split().iter().map(|row| (row.bytes_written, row.bytes_read)).fold((0, 0), |t, r| (t.0 + r.0, t.1 + r.1)), (5, 5));
        assert_eq!(mine.split().iter().map(|row| row.share_ppm).sum::<u64>(), 1_000_000);
    }

    #[test]
    fn given_a_store_that_fails_every_call_when_five_calls_have_failed_then_it_is_left_out_and_the_other_store_serves() {
        let broken = Arc::new(Broken(Default::default()));
        let (stores, key) = two(&broken);
        stores.put(&key, b"v", false).unwrap();

        for _ in 0..10 {
            assert_eq!(stores.get(&key), Ok(Some(b"v".to_vec())));
        }

        assert_eq!(broken.0.load(Ordering::Relaxed), DOWN_AFTER, "the broken store was asked until it was left out, then never again");
    }

    #[test]
    fn given_every_store_failing_when_read_or_written_then_the_first_error_names_a_store() {
        let (a, b) = (Arc::new(Broken(Default::default())), Arc::new(Broken(Default::default())));
        let stores = listed(vec![("a", a, 1.0), ("b", b, 0.0)]);
        let key = probe("k");

        let (read, put) = (stores.get(&key), stores.put(&key, b"v", false));

        assert!(matches!(read, Err(StoreError::Credential(ref why)) if why.contains("store a")), "{read:?}");
        assert!(matches!(put, Err(StoreError::Credential(ref why)) if why.contains("store a")), "{put:?}");
    }

    #[test]
    fn given_an_unknown_provider_when_parsed_then_the_list_is_refused() {
        assert!(parse_list("s3://a/p?endpoint=https://e&credential=gcs", Plane::Read).is_err());
    }

    #[test]
    fn given_a_list_when_parsed_then_a_leading_dash_disables_and_a_credential_in_the_url_is_refused() {
        let items = parse_list("par+https://h/p/SECRET/o/, -s3://b/p?endpoint=https://e&region=r&path_style=1", Plane::Read).unwrap();
        assert_eq!(items.iter().map(|i| i.enabled).collect::<Vec<_>>(), [true, false]);
        let refused = parse_list("s3://AKIA:topsecret@b/p?endpoint=https://e", Plane::Read).err().unwrap().to_string();
        assert!(refused.contains("credential") && !refused.contains("topsecret") && !refused.contains("AKIA"), "{refused}");
        let query = parse_list("s3://b/p?endpoint=https://e&secret_key=topsecret", Plane::Read).err().unwrap().to_string();
        assert!(!query.contains("topsecret"), "{query}");
    }

    #[test]
    fn given_plain_http_when_the_host_is_not_loopback_then_it_is_refused() {
        assert!(parse_spec("dav+http://127.0.0.1:1/o/").is_ok());
        assert!(parse_spec("dav+http://box.example:1/o/").is_err());
        assert!(parse_spec("s3://b?endpoint=http://s3.example").is_err());
        assert!(parse_spec("dav+http://127.evil.example:1/o/").is_err());
        assert!(parse_spec("s3://b?endpoint=http://127.0.0.1.evil.example").is_err());
        assert!(parse_spec("dav+http://[::1]:1/o/").is_ok());
    }
}
