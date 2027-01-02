//! The command surface: every `wf` command by its first word, and the small routing each one does among its own words.
//! There is one spelling for everything; a first word not listed here is an unknown command.
//!
//! A handler gets the words after its command word and returns `None` for a shape it does not serve, which is reported as
//! unsupported. Verbs: `run`, `check`, `ship`, `rca` (`ask`, `plan` and `worker` only say they are gone). Devices: `android`, `browser`. Nouns: `vm`, `secret`, `repo`, `cache`, `lib`, `t3`, `exec`, `mimic`, `ci`.
//! `t3`, `exec` and `mimic` run separate binaries (`external`), and so does `help` for them.
use crate::{infrastructure::external, infrastructure::log_emit};
use pipeline::{arch_rules, dead_refs, e2e_run, export_site, test_results, visual};
use wf_kit::args::{parse_spec, probe, Positional, Spec};
use pipeline::verify;

/// The commands. The last four are plumbing that hooks and the browser SDK call: reachable, not listed in `--help`.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[
    ("check", check),
    ("ship", deploy::run),
    ("ask", ask_gone),
    ("plan", plan_gone),
    ("run", wf_run::run),
    ("flow", harness_flow::COMMANDS[0].1),
    ("ui", ui),
    ("test", test),
    ("ci", pipeline::ci),
    ("android", wf_harness::android::run),
    ("fixtures", wf_fixtures::run),
    ("ios", wf_harness::ios::run),
    ("browser", wf_harness::browser::run),
    ("design", wf_design::COMMANDS[0].1),
    ("vm", deploy::run_vm),
    ("secret", secret),
    ("repo", repo),
    ("perf", super::perf::run),
    ("buoy", super::buoy::run),
    ("bench", wf_bench::run),
    ("knowledge", external::knowledge),
    ("content", content),
    ("agent-config", agent_config_sync::verb::run),
    ("rca", rca::rca),
    ("cache", build_cache::cache::run),
    ("bucket", bucket),
    ("lib", wf_lib::run),
    ("conductor-serve", external::conductor),
    ("orca-serve", external::orca),
    ("t3", external::t3),
    ("exec", external::exec),
    ("mimic", external::mimic),
    ("help", external::help),
    ("log", log),
    ("worker", worker_gone),
    ("browser-daemon", wf_harness::browser_daemon::run),
    ("mcp-guard", mcp_guard),
    ("build-sha", build_sha),
];

fn bucket(args: &[String]) -> Option<i32> {
    build_cache::serve::run(args).or_else(|| ci_database::state_verb::run(args))
}

fn ui(args: &[String]) -> Option<i32> {
    if args.first().is_some_and(|verb| verb == "_dataset-store") {
        return Some(super::fuzzer_store::run(&args[1..]));
    }
    let binary = std::env::current_exe().ok()?;
    let mut python = std::process::Command::new("python3");
    let mode = std::env::var("WF_UI_TELEMETRY").ok();
    let telemetry = mode.as_deref() == Some("betterstack")
        || (mode.is_none() && std::env::var("SECRETS_LOG_BETTERSTACK").as_deref() != Ok("false"));
    let words: Vec<&str> = args.iter().take(3).map(String::as_str).collect();
    if telemetry && !args.iter().any(|arg| matches!(arg.as_str(), "--help" | "-h")) {
        let crawl = words.first() == Some(&"crawl") && words.get(1).is_some_and(|flag| flag.starts_with("--"));
        let run = crawl || words == ["fuzz", "queue", "run"];
        let fixture = words == ["crawl", "fixture", "serve"];
        let keys: &[&str] = if crawl {
            &["BETTERSTACK_OTLP_HOST", "BETTERSTACK_OTLP_TOKEN", "BETTERSTACK_INGEST_HOST",
              "EXPO_PUBLIC_BETTERSTACK_TOKEN"]
        } else if run {
            &["BETTERSTACK_OTLP_HOST", "BETTERSTACK_OTLP_TOKEN"]
        } else if fixture {
            &["BETTERSTACK_INGEST_HOST"]
        } else {
            &[]
        };
        let loaded = if keys.is_empty() { Default::default() } else { secrets::load_values(keys) };
        let otlp_configured = ["BETTERSTACK_OTLP_HOST", "BETTERSTACK_OTLP_TOKEN"].iter()
            .all(|key| loaded.get(*key).is_some_and(Option::is_some));
        if run && (mode.is_some() || otlp_configured) {
            python.env("WF_UI_TELEMETRY", "betterstack");
            for (name, value) in loaded {
                if let Some(value) = value {
                    python.env(name, value);
                }
            }
        } else if fixture {
            if let Some(host) = std::env::var("EXPO_PUBLIC_BETTERSTACK_HOST").ok()
                .or_else(|| loaded.get("BETTERSTACK_INGEST_HOST").cloned().flatten())
            {
                python.env("WF_UI_TELEMETRY", "betterstack").env("EXPO_PUBLIC_BETTERSTACK_HOST", host);
            }
        }
    }
    let status = waits::status(python.env("PYTHONPATH", wf_kit::root::repo_root().join("clis"))
        .args(["-B", "-m", "ui", "--wf"])
        .arg(binary)
        .args(args), ui_timeout(args));
    Some(match status {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            println!("{}", serde_json::json!({"schema": "fuzzer-probe/1", "ok": false, "error": error.to_string()}));
            1
        }
    })
}

/// A server runs until it is stopped; this only ends one that was forgotten.
const SERVED: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);
/// A visit is bounded a screen at a time; this is for a whole list, a screen in up to two minutes.
const VISITED: std::time::Duration = std::time::Duration::from_secs(4 * 3600);

fn ui_timeout(args: &[String]) -> std::time::Duration {
    let standard = std::time::Duration::from_secs(1800);
    let [group, verb, operation, options @ ..] = args else { return standard; };
    if [group, verb, operation] == ["crawl", "fixture", "serve"] {
        return SERVED;
    }
    if group == "crawl" && args.iter().any(|arg| arg == "--targets" || arg.starts_with("--targets=")) {
        return VISITED;
    }
    if [group, verb, operation] != ["crawl", "dataset", "stage"] {
        return standard;
    }
    let directory = options.iter().enumerate().rev().find_map(|(index, arg)| match arg.as_str() {
        "--directory" => options.get(index + 1).map(String::as_str),
        _ => arg.strip_prefix("--directory="),
    });
    let Some(directory) = directory.map(std::path::Path::new) else { return standard; };
    let database = if directory.join("crawl.sqlite.gz").is_file() { "crawl.sqlite.gz" } else { "crawl.sqlite" };
    let bytes = ["screenshots.tar", database, "fixtures.tar", "probe.json", "SHA256SUMS"].iter()
        .filter_map(|file| directory.join(file).metadata().ok())
        .filter(|file| file.is_file())
        .map(|file| file.len())
        .fold(0u64, u64::saturating_add);
    // The stager bounds each Git push. Allow the wrapper enough time for their combined transfer.
    standard + std::time::Duration::from_secs(bytes.div_ceil(64 * 1024))
}

fn content(args: &[String]) -> Option<i32> {
    if args.first().is_some_and(|verb| verb == "render-mascots") {
        let root = wf_kit::root::repo_root();
        let status = waits::status(std::process::Command::new("python3")
            .arg(root.join("clis/mascot-render/render_mascots.py"))
            .arg(&root)
            .args(&args[1..]), std::time::Duration::from_secs(1800));
        return Some(match status {
            Ok(status) => status.code().unwrap_or(1),
            Err(error) => {
                eprintln!("{}", serde_json::json!({ "error": error.to_string() }));
                1
            }
        });
    }
    let [verb, deck, options @ ..] = args else { return None; };
    if verb != "import-tamil" || options.iter().any(|option| option != "--check") {
        return None;
    }
    let root = wf_kit::root::repo_root();
    let status = waits::status(std::process::Command::new("python3")
        .arg(root.join("clis/anki-content/import_tamil.py"))
        .arg(deck)
        .arg(root.join("frontend/mla-tamagui/features/tamil-writing/data/lessons"))
        .args(options), std::time::Duration::from_secs(1800));
    Some(match status {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!("{}", serde_json::json!({ "error": error.to_string() }));
            1
        }
    })
}

/// The commit this binary was built from (the build passes it in), printed by `wf --version`.
fn build_sha(_: &[String]) -> Option<i32> {
    println!("{}", option_env!("WF_BUILD_SHA").unwrap_or("unknown"));
    Some(0)
}

pub fn is_command(name: &str) -> bool {
    COMMANDS.iter().any(|(n, _)| *n == name)
}

fn words(parts: &[&str], rest: &[String]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).chain(rest.iter().cloned()).collect()
}

/// `args` without the first `flag`, when it is there.
fn without(args: &[String], flag: &str) -> Option<Vec<String>> {
    let at = args.iter().position(|a| a == flag)?;
    let mut rest = args.to_vec();
    rest.remove(at);
    Some(rest)
}

/// `check`: `--staged`, `--budget` and `--deployed <sha>` are the verifier's own modes; `--health`, `--visual` and `--drift` are
/// the other gates.
fn check(rest: &[String]) -> Option<i32> {
    if let Some(a) = without(rest, "--visual") {
        return visual::run(&a);
    }
    if without(rest, "--drift").is_some_and(|a| a.is_empty()) {
        return Some(drift());
    }
    if let Some(left) = without(rest, "--dead-refs") {
        if left.is_empty() || left == ["--staged"] {
            return Some(dead_refs::run(&wf_kit::root::repo_root(), !left.is_empty()));
        }
    }
    if rest == ["--arch"] {
        return Some(arch_rules::run(&wf_kit::root::repo_root()));
    }
    let args = rest.to_vec();
    // The mode is the one whose option is on the line, wherever it stands.
    let modes = probe(&args, &[&verify::STAGED, &verify::BUDGET, &pipeline::layout::LAYOUT])?;
    if modes.flag("layout") {
        pipeline::layout::run(&args)
    } else if modes.flag("staged") {
        verify::staged(&args, |root| dead_refs::gate(root).or_else(|| arch_rules::gate(root)))
    } else if verify::asks_for_a_report(&modes) {
        verify::budget(&args)
    } else {
        None
    }
}

/// `check --drift`: the generated agent config, the editor bundle, the Pyodide bundle, the JavaScript runner's page (the app's own `check:editor-bundle`, `check:pyodide` and `check:js-runner` scripts) and the VNC viewer's keyboard bundle (`@lib/mock-keyboard`'s `check:bundle`) are all fresh.
fn drift() -> i32 {
    let config = agent_config_sync::verb::run(&words(&["sync", "--check"], &[])).unwrap_or(2);
    let check = |package: &str, script: &str| {
        waits::status(&mut toolchain::packages::script(&wf_kit::root::repo_root(), package, script), std::time::Duration::from_secs(1800))
            .map_or(2, |s| s.code().unwrap_or(2))
    };
    let (keyboard, bundle, pyodide, js_runner) = (
        check("@lib/mock-keyboard", "check:bundle"),
        check("mla-tamagui", "check:editor-bundle"),
        check("mla-tamagui", "check:pyodide"),
        check("mla-tamagui", "check:js-runner"),
    );
    [config, bundle, pyodide, js_runner, keyboard].into_iter().find(|code| *code != 0).unwrap_or(0)
}

/// `test`: planning and running the CI stages (`pipeline`), the e2e runner, preparing the web export, publishing a run, and the results of runs.
fn test(rest: &[String]) -> Option<i32> {
    match rest.first().map(String::as_str) {
        Some("metrics") => {
            println!("wf test metrics is gone: `wf test publish <run dir>` uploads the run and posts its test_runs row in one call");
            return Some(2);
        }
        Some("prepare") => {
            if std::env::var("WF_UI_TELEMETRY").as_deref() == Ok("betterstack")
                && rest.iter().any(|arg| arg == "--web") && !rest.iter().any(|arg| matches!(arg.as_str(), "--help" | "-h"))
            {
                let pair = [("EXPO_PUBLIC_BETTERSTACK_HOST", "BETTERSTACK_INGEST_HOST"),
                            ("EXPO_PUBLIC_BETTERSTACK_TOKEN", "EXPO_PUBLIC_BETTERSTACK_TOKEN")];
                let missing: Vec<_> = pair.iter().filter(|(env, _)| std::env::var(env).map_or(true, |v| v.is_empty()))
                    .map(|&(_, key)| key).collect();
                if !missing.is_empty() {
                    let loaded = secrets::load_values(&missing);
                    for (env, key) in pair {
                        if let Some(Some(value)) = loaded.get(key) {
                            std::env::set_var(env, value);
                        } else if missing.contains(&key) {
                            println!("{}", serde_json::json!({"ok":false,"error":format!("Missing {key} for the Better Stack app export")}));
                            return Some(1);
                        }
                    }
                }
            }
            return Some(export_site::run(&rest[1..]));
        }
        Some("export") => {
            println!("wf test export is now `wf test prepare --web`: it prepares what the browser e2e tests run against, which is not a test");
            return Some(2);
        }
        Some("drift" | "backends" | "deployed" | "prepare-deployment-probe") => return pipeline::run_test(rest),
        Some("publish") => return pipeline::run_test(rest),
        Some("goldens" | "ios-visual" | "prepare-ios") => return wf_harness::run_test(rest),
        Some("run") if rest.get(1).is_some_and(|a| a == "--performance") => return crate::infrastructure::perf_capture::integration(&rest[1..]),
        Some("run") => return Some(e2e_run::run(&rest[1..])),
        Some("record") => {
            println!("wf test record is gone: the published bundles are the record, and the test-report skill writes the report");
            return Some(2);
        }
        _ => {}
    }
    let p = parse_spec(rest, &Spec { values: &["query"], flags: &["json"], positional: Positional::Any, ..Spec::NONE })?;
    Some(match p.positional.first().map(String::as_str).unwrap_or("") {
        "results" => test_results::run(p.val("query").unwrap_or(""), p.flag("json")),
        gone @ ("device" | "enqueue" | "worker" | "list" | "status" | "result" | "logs" | "wait" | "cancel" | "fetch" | "sync-wf") => {
            println!("{}", serde_json::json!({ "error": format!("wf test {gone} is gone: e2e tests run in the e2e-tests workflow (wf test run), no queue"), "next": "wf test run <test>... | --changed [--base <ref>] | --all [-- <run flags>]" }));
            2
        }
        other => {
            println!("{}", serde_json::json!({ "error": format!("unknown action '{other}'"), "next": "wf test --help" }));
            2
        }
    })
}

/// `ask`, `plan` and `worker` live under `rca` now: each prints the spelling that replaced it and exits 2.
fn moved(old: &str, new: &str, rest: &[String]) -> Option<i32> {
    println!("{}", serde_json::json!({ "error": format!("wf {old} is gone: it is `wf rca {new}`"), "next": format!("wf rca {new} {}", rest.join(" ")).trim() }));
    Some(2)
}

fn ask_gone(rest: &[String]) -> Option<i32> {
    moved("ask", "ask", rest)
}

fn plan_gone(rest: &[String]) -> Option<i32> {
    moved("plan", "plan", rest)
}

/// `worker visual` was the vision judge, which is `check --visual`; every other `worker` shape is the git-state worker.
fn worker_gone(rest: &[String]) -> Option<i32> {
    match rest.split_first() {
        Some((sub, tail)) if sub == "visual" => {
            println!("{}", serde_json::json!({ "error": "wf worker visual is gone: it is `wf check --visual`", "next": format!("wf check --visual {}", tail.join(" ")).trim() }));
            Some(2)
        }
        _ => moved("worker", "worker", rest),
    }
}

/// `secret`: the vault, and `login`, which captures a tool's own login.
fn secret(rest: &[String]) -> Option<i32> {
    match rest.split_first() {
        Some((sub, tail)) if sub == "login" => wf_login::run(tail),
        _ => secrets::run(rest),
    }
}

/// `repo` is gone: each of its verbs lives with the concept it belongs to.
fn repo(rest: &[String]) -> Option<i32> {
    let new = match rest.split_first()? {
        (verb, tail) if verb == "bench" => format!("wf bench {}", tail.join(" ")),
        (verb, tail) if verb == "knowledge" => format!("wf knowledge {}", tail.join(" ")),
        (verb, tail) if verb == "sync" => format!("wf agent-config sync {}", tail.join(" ")),
        (verb, tail) if verb == "ladder" => format!("wf rca ladder {}", tail.join(" ")),
        (verb, _) if verb == "bundle" => "pnpm --filter mla-tamagui run build:editor-bundle (or check:editor-bundle)".to_string(),
        _ => return None,
    };
    println!("{}", serde_json::json!({ "error": "wf repo is gone: its verbs live with what they work on", "next": new.trim() }));
    Some(2)
}

/// `wf log emit ...`; every other `log` shape is unsupported.
fn log(args: &[String]) -> Option<i32> {
    match args.split_first() {
        Some((sub, rest)) if sub == "emit" => log_emit::run(rest),
        _ => None,
    }
}

/// `mcp-guard` is the hook plumbing's old spelling of `agent-config mcp-guard`.
fn mcp_guard(rest: &[String]) -> Option<i32> {
    println!("{}", serde_json::json!({ "error": "wf mcp-guard is gone", "next": format!("wf agent-config mcp-guard {}", rest.join(" ")).trim() }));
    Some(2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn given_a_fixture_server_and_a_visit_of_a_list_when_timed_then_neither_ends_after_half_an_hour() {
        // Given the server of a fixture build, a visit of a whole screen list, and a crawl
        let words = |line: &str| line.split(' ').map(str::to_string).collect::<Vec<_>>();
        let hours = |line: &str| super::ui_timeout(&words(line)).as_secs_f64() / 3600.0;
        // When each is given its time
        let [server, visit, crawl] = ["crawl fixture serve --export site", "crawl --targets list.json --platform ios", "crawl --platform ios --device one"].map(hours);
        // Then the server outlives every visit it serves, the visit has hours, and the crawl its half hour
        assert!(server > visit && visit >= 3.0, "{server} {visit}");
        assert_eq!(crawl, 0.5);
    }

    #[test]
    fn given_a_large_crawl_archive_when_staging_then_the_cli_has_time_for_all_parts() {
        // Given a screenshot archive and both forms of SQLite evidence
        let directory = tempfile::tempdir().unwrap();
        let file = |name, bytes| {
            std::fs::File::create(directory.path().join(name)).unwrap().set_len(bytes).unwrap();
        };
        let mib = 1024 * 1024;
        file("screenshots.tar", 635 * mib);
        file("crawl.sqlite", 1500 * mib);
        file("crawl.sqlite.gz", 135 * mib);
        file("fixtures.tar", 2 * mib);
        let path = directory.path().to_str().unwrap();

        // When the stage arguments are parsed
        let stage = super::words(&["crawl", "dataset", "stage", "--directory", path], &[]);
        let stage_inline = super::words(&["crawl", "dataset", "stage"], &[format!("--directory={path}")]);
        let other = super::words(&["crawl", "dataset", "verify", "--directory", path], &[]);

        // Then only staging uses the size of the selected transport files
        let budget = 1800 + 772 * 16;
        assert_eq!(super::ui_timeout(&stage).as_secs(), budget);
        assert_eq!(super::ui_timeout(&stage_inline).as_secs(), budget);
        assert_eq!(super::ui_timeout(&other).as_secs(), 1800);

        std::fs::remove_file(directory.path().join("crawl.sqlite.gz")).unwrap();
        assert_eq!(super::ui_timeout(&stage).as_secs(), 1800 + 2137 * 16);
    }

    #[test]
    fn the_thin_pipeline_binary_knows_every_word_the_router_routes() {
        // Given the router's table and the word list the thin binary scans dead references with
        let routed: Vec<&str> = super::COMMANDS.iter().map(|(n, _)| *n).collect();

        // When they are compared
        // Then they are the same words in the same order
        assert_eq!(routed, pipeline::ROUTER_WORDS);
    }
}
