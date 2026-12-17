//! The operator verbs of `wf cache` (`status`, `gc`, `purge`): through the built binary, over a stub `az` first on PATH and a
//! stateful loopback bucket behind a PAR URL. No cloud is reached.
use crate::support::{create_stub, last_json, run_wf, RunOpts, RunResult};
use blob_cache::infrastructure::OciParStore;
use blob_cache::domain::{Budget, Generation, Key, Kind};
use blob_cache::{Cache, Writes};
use cli_http::Via;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

const AZ: &str = r#"here="$(dirname "$0")"
echo "$*" >> "$here/calls.log"
case "$1 $2 $3" in
  "storage blob list") cat "$here/objects.json" ;;
  "storage blob delete") ;;
  *) echo "unexpected az call: $*" >&2; exit 64 ;;
esac"#;

/// A stub `az` first on PATH: the Nx container listing and deletes of `wf cache status|gc`, which sign in as the operator.
struct Az {
    dir: tempfile::TempDir,
}

impl Az {
    fn new() -> Az {
        let dir = tempfile::tempdir().expect("a temp dir");
        create_stub(&dir.path().join("az"), AZ);
        Az { dir }
    }

    /// The listing as the container gives it: names under the `v1/shared/` root.
    fn objects(&self, listed: &[(&str, u64, &str)]) {
        let rows: Vec<Value> = listed.iter().map(|(name, size, created)| json!({ "name": format!("v1/shared/{name}"), "properties": { "contentLength": size, "creationTime": created, "etag": "e" } })).collect();
        std::fs::write(self.dir.path().join("objects.json"), Value::Array(rows).to_string()).expect("a fixture");
    }

    fn wf(&self, args: &[&str]) -> RunResult {
        run_wf(args, &RunOpts::default().bin_dir(self.dir.path()))
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("calls.log")).unwrap_or_default().lines().map(String::from).collect()
    }

    fn forget_calls(&self) {
        let _ = std::fs::remove_file(self.dir.path().join("calls.log"));
    }

    fn deleted(&self) -> BTreeSet<String> {
        self.calls().iter().filter(|call| call.starts_with("storage blob delete ")).filter_map(|call| call.split(" -n v1/shared/").nth(1)?.split(' ').next().map(String::from)).collect()
    }
}

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|name| name.to_string()).collect()
}

#[test]
fn status_reports_the_containers_bytes_against_the_cap_and_exits_1_over_it() {
    // Given the Nx container's listing, in and over the stored-bytes cap of budget.json
    let budget = Budget::committed();
    let (bytes_cap, requests_cap) = (budget.stored_bytes, budget.requests_per_month);
    let az = Az::new();
    let cases: [(u64, i32, Vec<&str>); 3] = [(1_000_000, 0, vec![]), (bytes_cap, 0, vec![]), (bytes_cap + 1, 1, vec!["storedBytes"])];
    // Each layer's row comes from one listing, by prefix; the generation pointer belongs to none
    for (stored, code, over) in cases {
        az.objects(&[("nx/g0/a", 100, "2026-10-01T00:00:00+00:00"), ("nx/g0/b", 50, "2026-10-02T00:00:00+00:00"), ("meta/generation", 1, "2026-10-01T00:00:00+00:00"), ("pnpm/g0/store.tar.gz", stored - 151, "2026-10-03T00:00:00+00:00")]);

        // When the operator asks where the cache stands
        let r = az.wf(&["cache", "status", "--json"]);

        // Then one JSON object gives the bytes beside their cap, no request count (the container reports none), and the exit code says whether it is over
        assert_eq!(r.exit_code, code, "stored {stored}: {r:?}");
        assert_eq!(r.stdout.lines().count(), 1, "one object on stdout: {r:?}");
        let out = last_json(&r);
        assert_eq!((out["ok"].clone(), out["storedBytes"].clone(), out["storedBytesCap"].clone(), out["objects"].clone()), (json!(code == 0), json!(stored), json!(bytes_cap), json!(4)), "{r:?}");
        assert_eq!((out["requestsThisMonth"].clone(), out["requestsPerMonthCap"].clone(), out["over"].clone()), (Value::Null, json!(requests_cap), json!(over)), "{r:?}");
        assert_eq!(out["layers"]["nx"], json!({ "bytes": 150, "objects": 2, "ttlDays": 14 }), "{r:?}");
    }
}

#[test]
fn gc_evicts_the_oldest_objects_first_until_under_the_target_and_never_the_generation_pointer() {
    // Given a bucket of four entries listed out of order (two creation times carry a zone offset) and the generation pointer, the
    // oldest object of all
    let az = Az::new();
    az.objects(&[
        ("nx/g0/d", 100, "2026-10-13T00:00:00.000000+00:00"),
        ("meta/generation", 1, "2026-10-01T00:00:00+00:00"),
        ("nx/g0/c", 200, "2026-10-11T00:30:00.250000+00:00"),
        ("pnpm/g0/store-v11.tar.gz", 300, "2026-10-11T00:00:00Z"),
        ("nx/g0/a", 400, "2026-10-11T01:00:00+05:00"),
    ]);

    // When gc is asked for nothing, or for the empty prefix that names every object, it is refused before any az call
    for args in [&["cache", "gc"][..], &["cache", "gc", "--prefix", ""]] {
        assert_eq!(az.wf(args).exit_code, 2, "{args:?}");
    }
    assert_eq!(az.calls(), Vec::<String>::new());

    // And --status only reads
    let status = az.wf(&["cache", "gc", "--status"]);
    assert_eq!((status.exit_code, last_json(&status)), (0, json!({ "ok": true, "storedBytes": 1001, "objects": 5 })), "{status:?}");
    assert_eq!(az.deleted(), names(&[]));

    // When it evicts down to 450 bytes
    let evicted = az.wf(&["cache", "gc", "--evict-to", "450"]);

    // Then it deletes the oldest first until the rest fits: a (10 Oct 20:00 UTC) and the pnpm store (11 Oct 00:00), not c or d
    assert_eq!(evicted.exit_code, 0, "{evicted:?}");
    assert_eq!(last_json(&evicted), json!({ "ok": true, "deleted": 2, "freedBytes": 700, "storedBytes": 301 }));
    assert_eq!(az.deleted(), names(&["nx/g0/a", "pnpm/g0/store-v11.tar.gz"]));

    // When the target is unreachable by deletion, everything but the generation pointer goes and the verb says it fell short
    az.forget_calls();
    let all = az.wf(&["cache", "gc", "--evict-to", "0"]);
    assert_eq!((all.exit_code, last_json(&all)), (1, json!({ "ok": false, "deleted": 4, "freedBytes": 1000, "storedBytes": 1 })), "{all:?}");
    assert_eq!(az.deleted(), names(&["nx/g0/a", "nx/g0/c", "nx/g0/d", "pnpm/g0/store-v11.tar.gz"]));

    // And --prefix deletes exactly what it names
    az.forget_calls();
    let prefixed = az.wf(&["cache", "gc", "--prefix", "nx/g0/"]);
    assert_eq!((prefixed.exit_code, last_json(&prefixed)), (0, json!({ "ok": true, "deleted": 3, "freedBytes": 700, "storedBytes": 301 })), "{prefixed:?}");
    assert_eq!(az.deleted(), names(&["nx/g0/a", "nx/g0/c", "nx/g0/d"]));
}

const TOKEN: &str = "PAR-TOKEN-SECRET";

/// The bucket as a PAR URL sees it, on loopback, with state: `/p/<token>/n/<namespace>/b/<bucket>/o/<object name>`.
struct Bucket {
    url: String,
    objects: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Bucket {
    fn start() -> Bucket {
        let server = tiny_http::Server::http("127.0.0.1:0").expect("a loopback port");
        let prefix = format!("/p/{TOKEN}/n/ns/b/build-cache/o/");
        let url = format!("http://127.0.0.1:{}{prefix}", server.server_addr().to_ip().expect("an ip address").port());
        let bucket = Bucket { url, objects: Arc::default(), seen: Arc::default() };
        let (held, log) = (bucket.objects.clone(), bucket.seen.clone());
        std::thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let mut body = Vec::new();
                let _ = request.as_reader().read_to_end(&mut body);
                let method = request.method().as_str().to_string();
                log.lock().unwrap().push(format!("{method} {}", request.url()));
                let name = request.url().strip_prefix(prefix.as_str()).unwrap_or_default().to_string();
                let found = held.lock().unwrap().get(&name).cloned();
                let reply = match (method.as_str(), found) {
                    ("GET" | "HEAD", Some(bytes)) => tiny_http::Response::from_data(bytes),
                    ("GET" | "HEAD", None) => tiny_http::Response::from_data(Vec::new()).with_status_code(404),
                    ("PUT", _) => {
                        held.lock().unwrap().insert(name, body);
                        tiny_http::Response::from_data(Vec::new())
                    }
                    _ => tiny_http::Response::from_data(Vec::new()).with_status_code(405),
                };
                let _ = request.respond(reply);
            }
        });
        bucket
    }

    fn put(&self, name: &str, body: &str) {
        self.objects.lock().unwrap().insert(name.to_string(), body.as_bytes().to_vec());
    }

    fn holds(&self, name: &str) -> Option<String> {
        self.objects.lock().unwrap().get(name).map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }
}

fn with_links(url: &str) -> RunOpts {
    RunOpts::default().env("WF_CACHE_DEFAULT", "blob").env("BUILD_CACHE_READ_PAR_URL", url).env("BUILD_CACHE_WRITE_PAR_URL", url)
}

#[test]
fn purge_moves_the_next_reader_to_a_new_empty_namespace_with_no_list_and_no_delete() {
    // Given a bucket at generation 3 that holds a task result
    let bucket = Bucket::start();
    bucket.put("meta/generation", "3");
    bucket.put("nx/g3/abc", "task output");

    // When the operator purges nx
    let r = run_wf(&["cache", "purge", "nx"], &with_links(&bucket.url));

    // Then the generation pointer is the next number, and the old entry is left to the lifecycle rule
    assert_eq!((r.exit_code, last_json(&r)), (0, json!({ "ok": true, "kind": "nx", "generation": 4 })), "{r:?}");
    assert_eq!(bucket.holds("meta/generation").as_deref(), Some("4"));
    assert_eq!(bucket.holds("nx/g3/abc").as_deref(), Some("task output"));
    let seen = bucket.seen.lock().unwrap().clone();
    let prefix = format!("/p/{TOKEN}/n/ns/b/build-cache/o/");
    assert!(seen.iter().all(|call| (call.starts_with("GET ") || call.starts_with("PUT ")) && call.split(' ').nth(1).and_then(|url| url.strip_prefix(prefix.as_str())) == Some("meta/generation")), "only the pointer is read and written: {seen:?}");

    // And the next shim, opening the same bucket, reads and writes under generation 4, where nothing is stored yet
    let next = Cache::open(OciParStore::new(&bucket.url, None).via(Via::Direct), Budget::committed().clone(), Writes::ReadOnly("test".into()));
    assert_eq!(next.generation(), Generation(4));
    assert_eq!(next.key(Kind::Nx, "abc").unwrap().as_str(), "nx/g4/abc");
    assert_eq!(next.get(&next.key(Kind::Nx, "abc").unwrap()), None);
    assert_eq!(next.get(&Key::new(Kind::Nx, Generation(3), "abc").unwrap()).as_deref(), Some(&b"task output"[..]));

    // And a purge that cannot reach the bucket fails with a reason and prints no link
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let down = run_wf(&["cache", "purge", "nx"], &with_links(&format!("http://127.0.0.1:{closed}/p/{TOKEN}/n/ns/b/build-cache/o/")));
    assert_eq!(down.exit_code, 1, "{down:?}");
    assert_eq!(last_json(&down)["ok"], false);
    assert!(!format!("{}{}{}{}", r.stdout, r.stderr, down.stdout, down.stderr).contains(TOKEN), "no verb prints a link: {r:?} {down:?}");
}

#[test]
fn purge_through_a_list_of_two_stores_reads_the_number_from_the_first_hit_and_writes_the_next_one_to_both() {
    // Given two PAR buckets declared as the stores of the build cache, the first at generation 3, and the legacy keys pointing elsewhere
    let (first, second, legacy) = (Bucket::start(), Bucket::start(), Bucket::start());
    first.put("meta/generation", "3");
    let list = format!("par+{},par+{}", first.url, second.url);
    let opts = RunOpts::default().env("BUILD_CACHE_READ_STORES", &list).env("BUILD_CACHE_WRITE_STORES", &list).env("BUILD_CACHE_READ_PAR_URL", &legacy.url).env("BUILD_CACHE_WRITE_PAR_URL", &legacy.url);

    // When the operator purges nx
    let r = run_wf(&["cache", "purge", "nx"], &opts);

    // Then the next generation is in both stores, and the legacy bucket, which the list overrides, was never asked
    assert_eq!((r.exit_code, last_json(&r)), (0, json!({ "ok": true, "kind": "nx", "generation": 4 })), "{r:?}");
    assert_eq!((first.holds("meta/generation").as_deref(), second.holds("meta/generation").as_deref()), (Some("4"), Some("4")));
    assert!(legacy.seen.lock().unwrap().is_empty());
    assert!(!format!("{}{}", r.stdout, r.stderr).contains(TOKEN), "no verb prints a link: {r:?}");
}

#[test]
fn a_list_of_only_disabled_stores_refuses_the_command_and_asks_no_bucket() {
    // Given a store list whose only entry is disabled with a leading dash, and legacy keys that would otherwise serve
    let bucket = Bucket::start();
    let list = format!("-par+{}", bucket.url);
    let opts = with_links(&bucket.url).env("BUILD_CACHE_READ_STORES", &list).env("BUILD_CACHE_WRITE_STORES", &list);

    // When a command runs under `wf cache nx`
    let r = run_wf(&["cache", "nx", "--", "sh", "-c", "echo [$NX_SELF_HOSTED_REMOTE_CACHE_SERVER]; exit 3"], &opts);

    // Then explicit blob selection fails before launching the child or contacting the bucket
    assert_eq!(r.exit_code, 1, "{r:?}");
    assert!(r.stdout.trim().is_empty(), "{r:?}");
    assert!(r.stderr.contains("required blob cache has no store declared"), "{r:?}");
    assert!(bucket.seen.lock().unwrap().is_empty());
}

#[test]
fn nx_runs_a_command_with_the_nx_server_in_its_environment_and_returns_its_exit_code() {
    // Given a bucket behind the two PAR links
    let bucket = Bucket::start();

    // When a command that prints the Nx server address and exits 7 runs under `wf cache nx`
    let r = run_wf(&["cache", "nx", "--", "sh", "-c", "echo $NX_SELF_HOSTED_REMOTE_CACHE_SERVER; exit 7"], &with_links(&bucket.url));

    // Then the command saw a loopback server, its exit code is the verb's, and the run ends with the build cache line
    assert_eq!(r.exit_code, 7, "{r:?}");
    assert!(r.stdout.trim().starts_with("http://127.0.0.1:"), "{r:?}");
    let rows: Vec<_> = r.stderr.lines().filter_map(wf_bucket::cache_runs::session_from_line).collect();
    assert_eq!(rows.len(), 1, "{r:?}");
    assert_eq!(rows[0]["kind"], "nx");
    assert_eq!(rows[0]["outcome"], "ok");
    assert!(rows[0]["store"]["requests"].is_u64(), "{r:?}");
    assert!(!format!("{}{}", r.stdout, r.stderr).contains(TOKEN), "no verb prints a link: {r:?}");
}

#[test]
fn sccache_runs_a_command_behind_the_compiler_wrapper_and_reports_the_compilers_own_counts() {
    // Given a bucket and an `sccache` on PATH that answers its version and its statistics
    let bucket = Bucket::start();
    let bin = tempfile::tempdir().expect("a temp dir");
    create_stub(
        &bin.path().join("sccache"),
        r#"case "$1" in
  --version) echo "sccache 0.10.0" ;;
  --stop-server) printf 'Cache hits                            3\nCache misses                          1\nCache write errors                    0\n' ;;
  *) ;;
esac"#,
    );

    // When a command that prints the wrapper variables runs under `wf cache sccache`
    let r = run_wf(&["cache", "sccache", "--", "sh", "-c", "echo $RUSTC_WRAPPER $CARGO_INCREMENTAL $SCCACHE_WEBDAV_ENDPOINT; curl -s -o /dev/null -H \"Authorization: Bearer $SCCACHE_WEBDAV_TOKEN\" \"$SCCACHE_WEBDAV_ENDPOINT/fixture\""], &with_links(&bucket.url).bin_dir(bin.path()));

    // Then it saw sccache as the wrapper, incremental compiles off and a loopback endpoint, and the run printed the compiler's counts
    assert_eq!(r.exit_code, 0, "{r:?}");
    let seen: Vec<&str> = r.stdout.split_whitespace().collect();
    assert_eq!(&seen[..2], ["sccache", "0"], "{r:?}");
    assert!(seen[2].starts_with("http://127.0.0.1:"), "{r:?}");
    let rows: Vec<_> = r.stderr.lines().filter_map(wf_bucket::cache_runs::session_from_line).collect();
    let compiles: Vec<_> = rows.iter().filter(|row| row["kind"] == "sccache").collect();
    assert_eq!(compiles.len(), 1, "{r:?}");
    let summary = compiles[0];
    assert_eq!(summary["compiler"], serde_json::json!({"hits":3,"misses":1,"writeErrors":0}));
    assert_eq!(summary["webdav"]["gets"], 1);
    assert!(summary["store"]["latencyMs"]["get"]["n"].is_u64(), "{r:?}");
}

#[test]
fn the_compile_cache_server_is_already_running_when_the_command_makes_its_first_compile() {
    // Given an `sccache` that records the port and idle timeout it starts with
    let bucket = Bucket::start();
    let bin = tempfile::tempdir().expect("a temp dir");
    let marker = bin.path().join("started");
    create_stub(
        &bin.path().join("sccache"),
        &format!(
            r#"case "$1" in
  --version) echo "sccache 0.10.0" ;;
  --start-server) printf '%s %s\n' "$SCCACHE_SERVER_PORT" "$SCCACHE_IDLE_TIMEOUT" > {} ;;
  --stop-server) printf 'Cache hits                            0\nCache misses                          0\nCache write errors                    0\n' ;;
  *) ;;
esac"#,
            marker.display()
        ),
    );

    // When the wrapper starts with a shorter idle timeout in the parent environment
    let script = format!("cat {} 2>/dev/null; echo $SCCACHE_SERVER_PORT", marker.display());
    let r = run_wf(&["cache", "sccache", "--", "sh", "-c", &script], &with_links(&bucket.url).bin_dir(bin.path()).env("SCCACHE_IDLE_TIMEOUT", "1"));

    // Then the server starts on the command's port and stays up until the wrapper stops it
    assert_eq!(r.exit_code, 0, "{r:?}");
    let settings: Vec<&str> = r.stdout.split_whitespace().collect();
    assert_eq!(settings.len(), 3, "the server was started before the command ran: {r:?}");
    assert_eq!(settings[..2], [settings[2], "0"], "{r:?}");
}

#[test]
fn a_cache_wrapper_without_a_command_is_a_usage_error() {
    // When either wrapper verb runs with nothing to run
    let nx = run_wf(&["cache", "nx"], &RunOpts::default());
    let sccache = run_wf(&["cache", "sccache", "--"], &RunOpts::default());

    // Then each says what it needs and exits 2
    assert_eq!((nx.exit_code, sccache.exit_code), (2, 2), "{nx:?} {sccache:?}");
    assert!(nx.stderr.contains("a command to run") && sccache.stderr.contains("a command to run"), "{nx:?} {sccache:?}");
}

#[test]
fn cache_drivers_are_selected_independently_by_the_config_file() {
    // Given a CI process with an old Azure account setting and an explicit disk-only config
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".config/wf/cache.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, r#"{"nx":{"driver":"local"},"sccache":"disk"}"#).unwrap();
    create_stub(&home.path().join("az"), "echo 'Azure should not be called' >&2; exit 1");
    create_stub(&home.path().join("sccache"), "exit 0");
    let opts = RunOpts::default().clean_env().bin_dir(home.path())
        .env("HOME", home.path().to_str().unwrap())
        .env("WF_NX_AZURE_ACCOUNT", "oldaccount").env("CI", "true");

    // When the two cache wrappers run commands
    let nx = run_wf(&["cache", "nx", "--", "sh", "-c", "echo ${NX_SELF_HOSTED_REMOTE_CACHE_SERVER:-local}"], &opts);
    let sccache = run_wf(&["cache", "sccache", "--", "sh", "-c", "echo \"$RUSTC_WRAPPER:$CARGO_INCREMENTAL\""], &opts);

    // Then Nx uses disk and sccache is active regardless of the enclosing environment
    assert_eq!((nx.exit_code, nx.stdout.trim()), (0, "local"), "{nx:?}");
    assert!(!nx.stderr.contains("Azure"), "{nx:?}");
    assert_eq!((sccache.exit_code, sccache.stdout.trim()), (0, "sccache:0"), "{sccache:?}");
}

#[test]
fn a_retired_compiler_driver_is_refused_before_the_command_runs() {
    // Given a user's cache config selecting a retired driver
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".config/wf/cache.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let opts = RunOpts::default().clean_env().env("HOME", home.path().to_str().unwrap());
    for driver in ["off", "github-actions"] {
        std::fs::write(&config, serde_json::json!({"sccache": driver}).to_string()).unwrap();
        // When a command asks the compiler wrapper to run it
        let result = run_wf(&["cache", "sccache", "--", "sh", "-c", "echo started"], &opts);
        // Then the command never starts and the error names the supported drivers
        assert_eq!((result.exit_code, result.stdout.as_str()), (1, ""), "{result:?}");
        assert!(result.stderr.contains("sccache must be disk or blob"), "{result:?}");
    }
}

#[test]
fn given_no_cache_config_when_nx_requests_a_result_then_the_shared_blob_cache_answers() {
    // Given a developer home without a cache config and a shared store holding one result
    let home = tempfile::tempdir().unwrap();
    let bucket = Bucket::start();
    bucket.put("nx/g0/first", "shared task result");
    let opts = with_links(&bucket.url).clean_env().cwd(home.path()).env("HOME", home.path().to_str().unwrap()).env("WF_CACHE_DEFAULT", "");
    let script = r#"curl -fsS -H "Authorization: Bearer $NX_SELF_HOSTED_REMOTE_CACHE_ACCESS_TOKEN" "$NX_SELF_HOSTED_REMOTE_CACHE_SERVER/v1/cache/first""#;

    // When Nx requests a result
    let remote = run_wf(&["cache", "nx", "--", "sh", "-c", script], &opts);

    // Then it receives the stored result
    assert_eq!((remote.exit_code, remote.stdout.trim()), (0, "shared task result"), "{remote:?}");

    // When the default is set to local
    let local = run_wf(&["cache", "nx", "--", "sh", "-c", "echo ${NX_SELF_HOSTED_REMOTE_CACHE_SERVER:-local}"], &opts.clone().env("WF_CACHE_DEFAULT", "local"));

    // Then Nx stays on disk
    assert_eq!((local.exit_code, local.stdout.trim()), (0, "local"), "{local:?}");
}

#[test]
fn azure_uses_the_required_blob_driver_and_refuses_a_failed_sign_in() {
    // Given a legacy config and an Azure CLI fixture that refuses the token
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".config/wf/cache.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, r#"{"nx":{"driver":"azure","account":"fixturecache"}}"#).unwrap();
    let calls = home.path().join("az-calls");
    create_stub(&home.path().join("az"), r#"echo called >> "$HOME/az-calls"; echo 'AADSTS700024: fixture-secret-assertion' >&2; exit 1"#);
    let opts = RunOpts::default().clean_env().bin_dir(home.path()).cwd(home.path()).env("HOME", home.path().to_str().unwrap());

    // When Nx asks for the retired direct driver
    let direct = run_wf(&["cache", "nx", "--", "sh", "-c", "echo started"], &opts);

    // Then it fails before contacting the store and gives the supported profile shape
    assert_eq!((direct.exit_code, direct.stdout.as_str()), (1, ""), "{direct:?}");
    assert!(!calls.exists(), "{direct:?}");
    assert!(direct.stderr.contains("Use an azure:// store with the blob driver"), "{direct:?}");

    // When the same provider is selected in the shared blob profile
    std::fs::write(&config, r#"{"nx":{"driver":"blob"}}"#).unwrap();
    let opts = opts.env("BUILD_CACHE_READ_STORES", "azure://fixturecache/cache/v1").env("BUILD_CACHE_WRITE_STORES", "azure://fixturecache/cache/v1");
    let remote = run_wf(&["cache", "nx", "--", "sh", "-c", "echo started"], &opts);

    // Then the profile's token failure stops the child before it can run
    assert_eq!((remote.exit_code, remote.stdout.as_str()), (1, ""), "{remote:?}");
    assert_eq!(std::fs::read_to_string(calls).unwrap(), "called\n");
    assert!(remote.stderr.contains("required cache failed a store operation") && remote.stderr.contains("OIDC assertion is outside its validity window"), "{remote:?}");
    assert!(!remote.stderr.contains("fixture-secret-assertion"), "{remote:?}");
}

#[test]
fn a_job_other_than_the_one_that_saves_the_pnpm_store_skips_the_pack() {
    // Given a CI run whose flow-tests job is the one that saves the pnpm store, and another job of the same run
    let started = std::time::Instant::now();
    let opts = RunOpts::default().env("WF_PNPM_SAVE_JOB", "flow-tests").env("GITHUB_JOB", "integration-tests");

    // When that other job asks to save the store
    let r = run_wf(&["cache", "save", "pnpm"], &opts);

    // Then it saves nothing, says another job does, exits 0 and does not pack anything
    let json: Value = last_json(&r);
    assert_eq!((r.exit_code, json["saved"].clone(), json["ok"].clone()), (0, json!(false), json!(true)), "{r:?}");
    assert!(json["reason"].as_str().is_some_and(|why| why.contains("another job saves")), "{json}");
    assert!(started.elapsed() < std::time::Duration::from_secs(20), "it packed the store");
}

#[test]
fn a_job_named_behind_the_callers_job_is_still_compared_by_its_own_name_when_the_pnpm_store_saver_is_chosen() {
    // Given the saver set by name and a sharded job of another stage, both named behind the caller's job
    let opts = RunOpts::default().env("WF_PNPM_SAVE_JOB", "run / flow-tests (1/4)").env("GITHUB_JOB", "run / integration-tests (2/4)");

    // When that job asks to save the store
    let r = run_wf(&["cache", "save", "pnpm"], &opts);

    // Then it is another job: nothing is saved
    let json: Value = last_json(&r);
    assert_eq!((r.exit_code, json["saved"].clone()), (0, json!(false)), "{r:?}");
    assert!(json["reason"].as_str().is_some_and(|why| why.contains("another job saves")), "{json}");
}

#[test]
fn given_required_blob_when_its_read_probe_is_refused_then_the_child_never_runs() {
    // Given a server that rejects every credential without retryable transport errors
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}/p/fixture/n/ns/b/cache/o/", server.server_addr());
    std::thread::spawn(move || for request in server.incoming_requests() {
        let _ = request.respond(tiny_http::Response::empty(403));
    });
    // When a command requests the blob cache
    let result = run_wf(&["cache", "nx", "--", "sh", "-c", "echo child-started"], &with_links(&url));
    // Then no work starts and the unavailable required cache makes the command fail
    assert_eq!(result.exit_code, 1, "{result:?}");
    assert!(!result.stdout.contains("child-started"), "{result:?}");
    assert!(result.stderr.contains("required cache"), "{result:?}");
}

#[test]
fn given_required_compiler_cache_when_start_or_drain_fails_then_success_is_refused() {
    // Given a healthy bucket and a compiler cache double that fails at one lifecycle boundary
    let bucket = Bucket::start();
    for (boundary, child_runs) in [("--start-server", false), ("--stop-server", true)] {
        let bin = tempfile::tempdir().unwrap();
        create_stub(&bin.path().join("sccache"), &format!(r#"case "$1" in
  --version) echo 'sccache 0.10.0' ;;
  {boundary}) exit 1 ;;
  --stop-server) printf 'Cache hits  0\nCache misses  0\nCache write errors  0\n' ;;
esac"#));
        // When an otherwise successful child runs under that cache
        let result = run_wf(&["cache", "sccache", "--", "sh", "-c", "echo child-started"], &with_links(&bucket.url).bin_dir(bin.path()));
        // Then startup fails before the child, or finalization fails after it
        assert_eq!(result.exit_code, 1, "{boundary}: {result:?}");
        assert_eq!(result.stdout.contains("child-started"), child_runs, "{result:?}");
    }
}

#[test]
fn given_lost_compiler_writes_when_the_child_finishes_then_failure_and_child_codes_are_preserved() {
    // Given a cache server that reports a write failure only while draining
    let bucket = Bucket::start();
    let bin = tempfile::tempdir().unwrap();
    create_stub(&bin.path().join("sccache"), r#"case "$1" in
  --version) echo 'sccache 0.10.0' ;;
  --stop-server) printf 'Cache hits  0\nCache misses  1\nCache write errors  1\n' ;;
esac"#);
    // When the child succeeds or independently fails
    for (child, expected) in [(0, 1), (7, 7)] {
        let result = run_wf(&["cache", "sccache", "--", "sh", "-c", &format!("exit {child}")], &with_links(&bucket.url).bin_dir(bin.path()));
        // Then a lost write cannot turn green and an existing child failure retains its code
        assert_eq!(result.exit_code, expected, "{result:?}");
        assert!(result.stderr.contains("lost writes"), "{result:?}");
    }
}

#[test]
fn given_explicit_blob_without_stores_when_wrapping_a_command_then_it_never_starts() {
    // Given blob was explicitly selected but no stores were supplied
    let opts = RunOpts::default().env("WF_CACHE_DEFAULT", "blob");
    // When a command requests the Nx cache
    let result = run_wf(&["cache", "nx", "--", "sh", "-c", "echo child-started"], &opts);
    // Then it fails before launching the child
    assert_eq!(result.exit_code, 1, "{result:?}");
    assert!(!result.stdout.contains("child-started"), "{result:?}");
    assert!(result.stderr.contains("required blob cache"), "{result:?}");
}
