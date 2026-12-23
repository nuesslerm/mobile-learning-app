//! `wf ci plan tags` and `wf ci plan mimic` through the built binary: the commit tags that shape a run and the capture marker that starts a
//! reference-capture job, with the step outputs the workflows read. The plan of the tests and the legs is held by `pipeline.rs` and `deploy`.
use crate::support::{run_wf, RunOpts, RunResult};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const PROVISION: &str = "[provision]\n[provision.toolchain]\nnode = \"24\"\n[[provision.step]]\nname = \"build\"\nrun = [\"true\"]\n";

fn reporoot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn add_set(root: &Path, rel: &str, extra: &str) {
    let set = root.join(rel);
    std::fs::create_dir_all(&set).unwrap();
    std::fs::write(set.join("pin.json"), r#"{"version":"1"}"#).unwrap();
    std::fs::write(set.join("corpus.json"), "{}").unwrap();
    std::fs::write(set.join("mimic.toml"), format!("[reference]\ncommand = [\"true\"]\npin = \"pin.json\"\n[candidate.main]\ncommand = [\"true\"]\n{extra}")).unwrap();
}

/// A checkout with sets of the given names: each a directory with a mimic.toml, a corpus and a provision block.
fn checkout(sets: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for s in sets {
        add_set(dir.path(), s, PROVISION);
    }
    dir
}

struct Plan {
    run: RunResult,
    json: Value,
    output: String,
}

fn out(plan: &Plan, key: &str) -> Option<String> {
    plan.output.lines().find_map(|l| l.strip_prefix(&format!("{key}=")).map(str::to_string))
}

/// `wf ci plan mimic --root <root> --message <message> --github-output`
fn mimic(root: &Path, message: &str) -> Plan {
    let outdir = tempfile::tempdir().unwrap();
    let gh = outdir.path().join("gh-output");
    let run = run_wf(&["ci", "plan", "mimic", "--root", &root.display().to_string(), "--message", message, "--github-output"], &RunOpts::default().env("GITHUB_OUTPUT", &gh.display().to_string()));
    let json = serde_json::from_str(run.stdout.trim()).unwrap_or_else(|_| panic!("{}{}", run.stdout, run.stderr));
    Plan { run, json, output: std::fs::read_to_string(gh).unwrap_or_default() }
}

fn names(p: &Plan) -> Vec<String> {
    p.json["sets"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

#[test]
fn a_record_marker_names_its_sets_chunk_and_fresh_and_a_replay_marker_only_its_sets() {
    // Given a checkout with three sets, one of them reachable by path only because two directories share its name
    let root = checkout(&["a/alpha", "b/beta", "c/gamma"]);
    add_set(root.path(), "d/beta", PROVISION);
    // When the head commit of a push carries a record marker with several sets, a chunk and fresh
    let r = mimic(root.path(), "re-record\n\n[record alpha b/beta gamma chunk=15 fresh]\n");
    // Then every set is a job, in order, with the chunk and fresh the marker gave and the node its provision block pins
    assert_eq!((r.run.exit_code, r.json["go"].clone(), r.json["action"].clone()), (0, json!(true), json!("record")), "{}", r.json);
    assert_eq!((names(&r), r.json["chunk"].clone(), r.json["fresh"].clone()), (vec!["alpha".into(), "beta".into(), "gamma".into()], json!(15), json!(true)));
    let jobs = r.json["matrix"]["include"].as_array().unwrap();
    assert_eq!((jobs[1]["dir"].clone(), jobs[0]["node"].clone(), jobs[0]["drivers"].clone()), (json!("b/beta"), json!("24"), json!(true)));
    // and the step outputs carry the same plan for the jobs that read it
    assert_eq!((out(&r, "action"), out(&r, "chunk"), out(&r, "fresh"), out(&r, "go")), (Some("record".into()), Some("15".into()), Some("true".into()), Some("true".into())));
    assert_eq!(serde_json::from_str::<Value>(&out(&r, "matrix").unwrap()).unwrap(), r.json["matrix"]);
    // When a record marker gives neither, and a replay marker names a recorded set
    let defaults = mimic(root.path(), "[record alpha]");
    std::fs::write(root.path().join("a/alpha/cassette.json"), "{}").unwrap();
    let replay = mimic(root.path(), "[replay alpha]");
    // Then the chunk is ten minutes and nothing starts over, and the replay is a job for the candidates of the set
    assert_eq!((defaults.json["chunk"].clone(), defaults.json["fresh"].clone()), (json!(10), json!(false)));
    assert_eq!((replay.run.exit_code, replay.json["action"].clone(), replay.json["matrix"]["include"][0]["candidates"].clone()), (0, json!("replay"), json!(["main"])), "{}", replay.json);
}

#[test]
fn a_replay_marker_with_rows_hands_the_prefixes_to_the_capture_and_one_without_hands_none() {
    // Given a recorded set, and the workflow that runs the capture
    let root = checkout(&["a/alpha"]);
    std::fs::write(root.path().join("a/alpha/cassette.json"), "{}").unwrap();
    // When a replay marker names two row prefixes, and another names none
    let sliced = mimic(root.path(), "[replay alpha rows=orca.settings.,orca.state.get]");
    let whole = mimic(root.path(), "[replay alpha]");
    // Then the plan carries the prefixes as one comma-joined value in the JSON and the step outputs, and the whole replay an empty one
    assert_eq!((sliced.run.exit_code, sliced.json["rows"].clone(), out(&sliced, "rows")), (0, json!("orca.settings.,orca.state.get"), Some("orca.settings.,orca.state.get".into())), "{}", sliced.json);
    assert_eq!((whole.run.exit_code, whole.json["rows"].clone(), out(&whole, "rows")), (0, json!(""), Some(String::new())));
}

#[test]
fn a_message_without_a_marker_plans_no_mimic_run() {
    // Given a checkout
    let root = checkout(&["a/alpha"]);
    for message in ["fix the recorder", "mention [recording] and [records alpha] in prose", "", "notes [record alpha", "we write [record alpha] or [replay alpha] after the subject", "subject\n\n  [record alpha]\n"] {
        // When a commit message that is not a marker is planned
        let r = mimic(root.path(), message);
        // Then it succeeds, asks for no job, and the step outputs say go=false with an empty matrix
        assert_eq!((r.run.exit_code, r.json["ok"].clone(), r.json["go"].clone(), r.json["matrix"]["include"].clone()), (0, json!(true), json!(false), json!([])), "{message:?}: {}", r.json);
        assert_eq!((out(&r, "go"), out(&r, "action"), out(&r, "matrix")), (Some("false".into()), Some(String::new()), Some("{\"include\":[]}".into())), "{message:?}: {}", r.output);
    }
}

#[test]
fn a_malformed_marker_or_an_unknown_set_is_refused_with_the_rule_it_breaks() {
    // Given a checkout whose sets are alpha and gamma, gamma without a provision block, and a twin directory name
    let root = checkout(&["a/alpha", "x/twin", "y/twin"]);
    add_set(root.path(), "c/gamma", "");
    let cases = [
        ("[record]", "names no set"),
        ("[record alpha", "not closed"),
        ("[record alpha chunk=0]", "outside 1..="),
        ("[record alpha chunk=x]", "not a number"),
        ("[record alpha chunk=5 chunk=6]", "twice"),
        ("[record alpha]\n[replay alpha]", "more than one"),
        ("[replay alpha chunk=5]", "takes sets and rows= only"),
        ("[replay alpha fresh]", "takes sets and rows= only"),
        ("[record alpha rows=M5]", "rows= belongs to [replay"),
        ("[replay alpha rows=M5 rows=M6]", "rows= is given twice"),
        ("[replay alpha rows=M5,]", "not a row prefix"),
        ("[replay alpha rows=a;b]", "not a row prefix"),
        ("[record ../etc]", "neither a set name"),
        ("[record nope]", "unknown set \"nope\""),
        ("[record twin]", "names 2 sets"),
        ("[record gamma]", "no [provision]"),
        ("[replay alpha]", "no cassette.json"),
    ];
    for (message, reason) in cases {
        // When the message is planned
        let r = mimic(root.path(), message);
        // Then it is refused, the error says why (and an unknown set lists the known ones), no job is planned and no output is written
        assert_eq!((r.run.exit_code, r.json["ok"].clone()), (2, json!(false)), "{message}: {}", r.json);
        assert!(r.json["error"].as_str().unwrap().contains(reason), "{message}: {}", r.json["error"]);
        assert!(r.json["next"].as_str().is_some_and(|n| !n.is_empty()));
        assert_eq!(r.output, "", "{message}: a refused marker wrote outputs");
    }
    let unknown = mimic(root.path(), "[record nope]");
    assert!(unknown.json["error"].as_str().unwrap().contains("alpha"), "{}", unknown.json["error"]);
}

#[test]
fn a_set_with_a_broken_mimic_toml_or_two_provision_sources_is_refused_naming_the_set() {
    // Given a checkout whose set has a mimic.toml that is not TOML, and another that names both an inline block and a provision_file
    let root = checkout(&["a/broken", "b/twice"]);
    std::fs::write(root.path().join("a/broken/mimic.toml"), "[reference\n").unwrap();
    std::fs::write(root.path().join("b/twice/mimic.toml"), format!("provision_file = \"p.toml\"\n[reference]\ncommand = [\"true\"]\n{PROVISION}")).unwrap();
    for (message, reason) in [("[record broken]", "set broken"), ("[record twice]", "both [provision] and provision_file")] {
        // When it is planned
        let r = mimic(root.path(), message);
        // Then it is refused with the set and the reason
        assert_eq!(r.run.exit_code, 2, "{message}: {}", r.json);
        assert!(r.json["error"].as_str().unwrap().contains(reason), "{message}: {}", r.json["error"]);
    }
}

#[test]
fn every_set_of_the_repository_that_can_record_is_planned_with_its_provision_block() {
    // Given this repository, whose sets that declare provisioning are the ones a record marker can name
    let root = reporoot();
    for app in ["clis/t3-serve/cassettes", "clis/orca-serve/cassettes"] {
        let sets: Vec<PathBuf> = std::fs::read_dir(root.join(app)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("mimic.toml").is_file()).collect();
        for set in sets.iter().filter(|s| std::fs::read_to_string(s.join("mimic.toml")).is_ok_and(|t| t.contains("provision"))) {
            let rel = set.strip_prefix(&root).unwrap().display().to_string();
            // When a record marker names it by path
            let r = mimic(&root, &format!("[record {rel}]"));
            // Then it is a job with its provisioning, or refused for a missing reference or corpus, never for the block
            let error = r.json["error"].as_str().unwrap_or("");
            assert!(r.run.exit_code == 0 || !error.contains("provision"), "{rel}: {}", r.json);
        }
    }
}

/// A repository whose head commit has the message, and `wf ci plan tags` over it.
fn tags(message: &str, extra: &[&str]) -> Plan {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let ok = crate::support::git_command().args(args).current_dir(dir.path()).status().unwrap().success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", message]);
    let gh = dir.path().join("gh-output");
    let mut args = vec!["ci", "plan", "tags", "--github-output"];
    args.extend_from_slice(extra);
    let run = run_wf(&args, &RunOpts::default().cwd(dir.path()).env("GITHUB_OUTPUT", &gh.display().to_string()));
    let json = serde_json::from_str(run.stdout.trim()).unwrap_or_else(|_| panic!("{}{}", run.stdout, run.stderr));
    Plan { run, json, output: std::fs::read_to_string(gh).unwrap_or_default() }
}

#[test]
fn a_commit_without_tags_runs_every_job_plans_what_changed_and_keeps_the_caches() {
    // Given a commit message with no tag, When it is planned
    let r = tags("fix a thing", &[]);
    // Then every test job runs, nothing is forced and the caches stay on
    assert_eq!(r.run.exit_code, 0, "{}", r.json);
    assert_eq!(r.output, "run_flow=true\nrun_unit=true\nrun_service=true\nrun_browser=true\nrun_android=true\nforce_tests=\nforce_ship=\n");
    assert_eq!(r.json["services"], json!(["changed"]));
}

#[test]
fn the_ci_and_services_tags_limit_the_jobs_and_force_services_and_a_cache_tag_turns_no_cache_off() {
    // Given a commit limited to two jobs, naming two services next to changed, that asks for the caches off
    let r = tags("x\n\n[ci:flow,unit] [services:changed,vm-ops-api,@lib/logging] [cache:no]", &[]);
    // Then only those jobs run, the named services are forced (changed is not a name), and the cache tag only warns
    assert_eq!(out(&r, "run_flow").as_deref(), Some("true"));
    assert_eq!((out(&r, "run_service").as_deref(), out(&r, "run_browser").as_deref(), out(&r, "run_android").as_deref()), (Some("false"), Some("false"), Some("false")));
    assert_eq!((out(&r, "force_tests").as_deref(), out(&r, "force_ship").as_deref(), out(&r, "fresh")), (Some("vm-ops-api,@lib/logging"), Some("--also vm-ops-api,@lib/logging"), None), "{}", r.output);
    assert_eq!(r.json["warnings"], json!(["[cache:] is ignored: every run reads and writes the caches"]));
    // When the commit asks for all, and the caller adds a service
    let all = tags("[services:all]", &["--services", "deploy;rm"]);
    // Then everything is forced, and the name that is no name is ignored with a warning
    assert_eq!((out(&all, "force_tests").as_deref(), out(&all, "force_ship").as_deref()), (Some("all"), Some("--force")));
    assert_eq!(all.json["warnings"], json!(["[services:] ignores the name 'deploy;rm'"]));
}

#[test]
fn a_legs_plan_lists_every_leg_as_unknown_and_takes_the_update_from_the_pointer() {
    // Given a pointer directory for the latest update and a checkout with no git history
    let dir = tempfile::tempdir().unwrap();
    let pointers = dir.path().join("pointers");
    std::fs::create_dir_all(&pointers).unwrap();
    std::fs::write(pointers.join("latest-dev.json"), r#"{"commit":"0000000000000000000000000000000000000000"}"#).unwrap();
    let gh = dir.path().join("gh-output");

    // When the legs are planned
    let run = run_wf(
        &["ci", "plan", "legs", "--github-output"],
        &RunOpts::default().cwd(dir.path()).env("GITHUB_OUTPUT", &gh.display().to_string()).env("WF_EAS_POINTER_DIR", &pointers.display().to_string()),
    );

    // Then it succeeds, every leg is listed with its running commit unknown, and the update's decision still comes from the pointer
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let plan: Value = serde_json::from_str(run.stdout.trim()).unwrap_or_else(|_| panic!("{}{}", run.stdout, run.stderr));
    let legs = plan["legs"].as_array().unwrap();
    assert!(!legs.is_empty());
    assert!(legs.iter().all(|l| l["why"] == json!(["its running commit is unknown"])), "{plan}");
    assert!(plan["easUpdate"]["why"][0].as_str().unwrap().contains("0000000000000000000000000000000000000000"), "{plan}");
    assert!(!run.stderr.contains("status unavailable"), "{}", run.stderr);
}

const CODEX_PROVISION: &str = "[provision]\nreal_agents = [\"claude\", \"codex\"]\nreal_agents_pin = \"p.json\"\n[provision.toolchain]\nnode = \"24\"\n";
const OPENCODE_PROVISION: &str = "[provision]\nreal_agents = [\"opencode\"]\nreal_agents_pin = \"p.json\"\n[provision.toolchain]\nnode = \"24\"\n";

#[test]
fn a_record_marker_holds_at_most_one_set_that_runs_codex_for_real_because_its_login_rotates_and_is_written_back() {
    // Given a checkout with two sets that run Codex for real, one that runs only opencode, and one with no real agent
    let root = checkout(&["a/plain"]);
    add_set(root.path(), "b/one", CODEX_PROVISION);
    add_set(root.path(), "c/two", CODEX_PROVISION);
    add_set(root.path(), "d/oc", OPENCODE_PROVISION);
    // When a marker names both Codex sets
    let both = mimic(root.path(), "[record one two]");
    // Then it is refused naming the sets and the reason, and no job is planned
    assert_eq!(both.run.exit_code, 2, "{}", both.json);
    let error = both.json["error"].as_str().unwrap();
    assert!(error.contains("one") && error.contains("two") && error.contains("single-use"), "{error}");
    // And one Codex set with the others is planned with exactly one job that holds the codex credential
    let one = mimic(root.path(), "[record one oc plain]");
    assert_eq!(one.run.exit_code, 0, "{}", one.json);
    let jobs = one.json["matrix"]["include"].as_array().unwrap();
    let codex: Vec<&str> = jobs.iter().filter(|j| j["codex"] == json!(true)).map(|j| j["name"].as_str().unwrap()).collect();
    assert_eq!(codex, ["one"], "{jobs:?}");
    // And two Codex sets are fine to replay (a replay installs no real agent, so no login is held)
    std::fs::write(root.path().join("b/one/cassette.json"), "{}").unwrap();
    std::fs::write(root.path().join("c/two/cassette.json"), "{}").unwrap();
    assert_eq!(mimic(root.path(), "[replay one two]").run.exit_code, 0);
}
