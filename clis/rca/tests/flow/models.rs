//! `wf rca models --test`: a model works through the cases of a job type on a fake rca service, and what its checks say is recorded.
use crate::support::{run_wf, MockReply, MockServer, RunOpts, RunResult};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const RECORD: &str = "libraries/rca-core/plugins/ladder/data/entry-results.json";
const TESTS: &str = "libraries/rca-core/plugins/ladder/data/entry-tests";
const MODEL: &str = "minimax/MiniMax-M4";

struct World {
    repo: tempfile::TempDir,
    service: MockServer,
}

fn put(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

impl World {
    /// A repository with two document cases: one asks for a word in the answer, one for a file.
    fn new() -> Self {
        let repo = tempfile::tempdir().unwrap();
        let at = repo.path();
        std::fs::create_dir(at.join(".git")).unwrap();
        put(at, RECORD, "{}\n");
        put(at, &format!("{TESTS}/kit.mts"), "export function must(what: string, holds: boolean) {\n  if (!holds) {\n    process.stdout.write(`${what}\\n`);\n    process.exitCode = 1;\n  }\n}\n");
        for (case, writes, check) in [("says-yes", false, "must('never says yes', readFileSync('answer.txt', 'utf8').includes('yes'));"), ("writes-it", true, "must('the note is wrong', readFileSync('note.md', 'utf8') === 'new');")] {
            put(at, &format!("{TESTS}/document/{case}/case.json"), &json!({ "prompt": format!("do {case}"), "writes": writes }).to_string());
            put(at, &format!("{TESTS}/document/{case}/files/note.md"), "old");
            put(at, &format!("{TESTS}/document/{case}/hidden/check.mts"), &format!("import {{ readFileSync }} from 'node:fs';\nimport {{ must }} from './kit.mts';\n\n{check}\n"));
        }
        World { repo, service: MockServer::start(None) }
    }

    fn answers(&self, status: u16, body: Value) {
        self.service.clear();
        self.service.routes(&[("POST /runs", MockReply::json(status, body))]);
    }

    fn models(&self, args: &[&str]) -> RunResult {
        let port = self.service.port.to_string();
        let opts = RunOpts::default().cwd(self.repo.path()).clean_env().timeout(Duration::from_secs(60));
        let env = [("CHAT_AGENT_API_SECRET", "s3cret"), ("RCA_HOST", "127.0.0.1"), ("RCA_PORT", port.as_str()), ("WF_TAILNET_SOCKS", "")];
        run_wf(&[&["rca", "models"], args].concat(), &env.iter().fold(opts, |opts, (key, value)| opts.env(key, value)))
    }

    fn record(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.repo.path().join(RECORD)).unwrap()).unwrap()
    }
}

fn served(text: &str, note: &str) -> Value {
    json!({ "ok": true, "output": { "text": text }, "attempts": [], "changes": [{ "path": "note.md", "content": note }] })
}

fn printed(r: &RunResult) -> Value {
    serde_json::from_str(&r.stdout).unwrap_or_else(|e| panic!("{e}: {} {}", r.stdout, r.stderr))
}

#[test]
fn given_a_model_when_it_passes_every_case_of_a_job_type_then_the_record_says_so_and_one_failed_case_takes_it_back() {
    // Given a service on which the model answers and writes what both checks want
    let w = World::new();
    w.answers(200, served("yes", "new"));

    // When the model is tested on documents
    let r = w.models(&["--test", MODEL, "--job", "document"]);

    // Then it has passed them, in the answer and in the record
    assert_eq!(r.exit_code, 0, "{} {}", r.stdout, r.stderr);
    assert_eq!(printed(&r)["results"][MODEL]["passed"], json!(["document"]));
    assert_eq!(w.record()[MODEL]["passed"], json!(["document"]));

    // And each run was pinned to the model, under a shape of its own, without the check the model is not to see
    let mut bodies: Vec<Value> = w.service.requests().iter().map(|q| serde_json::from_str(&q.body).unwrap()).collect();
    bodies.sort_by_key(|b| b["prompt"].to_string());
    let sent = |prompt: &str, auto: bool| json!({ "prompt": prompt, "shape": "entry:document", "files": [{ "path": "note.md", "content": "old" }], "caller": "entry-test", "models": [MODEL], "auto": auto });
    assert_eq!(bodies, [sent("do says-yes", false), sent("do writes-it", true)]);

    // And a test of what is missing has nothing left to run
    w.service.clear();
    let again = w.models(&["--test", MODEL, "--job", "document", "--missing"]);
    assert_eq!((again.exit_code, w.service.requests().len(), printed(&again)["results"][MODEL]["passed"].clone()), (0, 0, json!(["document"])), "{}", again.stderr);

    // When it later answers one case wrong
    w.answers(200, served("no", "new"));
    let r = w.models(&["--test", MODEL, "--job", "document"]);

    // Then it has not passed documents any more, and the record says what was wrong
    assert_eq!(r.exit_code, 0, "{} {}", r.stdout, r.stderr);
    assert_eq!((w.record()[MODEL]["passed"].clone(), w.record()[MODEL]["failed"].clone()), (json!([]), json!({ "document": "says-yes: never says yes" })));
}

#[test]
fn given_a_model_that_passed_when_its_subscription_does_not_answer_then_the_record_stays_and_the_reason_is_given() {
    // Given a model with a passed job type
    let w = World::new();
    w.answers(200, served("yes", "new"));
    w.models(&["--test", MODEL, "--job", "document"]);
    let before = w.record();

    // When its runs fail for a reason that is not its work
    let verdict = json!({ "ok": false, "failureClass": "cap", "reason": "usage limit reached" });
    w.answers(200, json!({ "ok": false, "attempts": [{ "index": 0, "choice": { "model": MODEL }, "verdict": verdict }] }));
    let r = w.models(&["--test", MODEL, "--job", "document"]);

    // Then nothing is forgotten, and the answer says which cases got none
    assert_eq!(r.exit_code, 1, "{} {}", r.stdout, r.stderr);
    let unanswered = printed(&r)["unanswered"].clone();
    assert_eq!((printed(&r)["ok"].clone(), unanswered.as_array().unwrap().len(), unanswered[0]["why"].clone()), (json!(false), 2, json!("usage limit reached")));
    assert_eq!(w.record(), before);
}

#[test]
fn given_a_name_no_ladder_could_use_when_it_is_tested_then_it_is_refused_before_any_run() {
    let w = World::new();
    for args in [&["--test", "MiniMax-M4"][..], &["--test", MODEL, "--job", "poetry"], &["--test", MODEL, "--jobs", "0"]] {
        let r = w.models(args);
        assert!(r.exit_code == 1 && printed(&r)["ok"] == json!(false), "{args:?}: {} {}", r.stdout, r.stderr);
    }
    assert!(w.service.requests().is_empty());
}

#[test]
fn given_the_services_table_when_it_is_printed_then_each_model_has_its_subscription_price_and_job_types_and_a_job_type_keeps_only_its_ladder() {
    // Given a service that looked up two models, one of them for callers that name it, and one source that did not answer
    let w = World::new();
    let row = |model: &str, subscription: &str, automatic: bool| {
        let facts = json!({ "image": true, "tools": true, "context": 200_000, "price": { "input": 0.1, "output": 0.5 } });
        json!({ "subscription": subscription, "model": model, "billing": "flat-rate", "facts": facts, "automatic": automatic, "passed": ["document"] })
    };
    let rows = [row(MODEL, "minimax", true), row("anthropic/claude-opus-5-6", "claude-max", false)];
    let table = json!({ "askedAt": 1_798_761_600_000_i64, "rows": rows, "ladderFile": { "pools": {}, "models": {}, "ladders": { "document": [MODEL] } }, "misses": [{ "source": "codex", "why": "not logged in" }] });
    w.service.routes(&[("GET /runs/models?refresh=1", MockReply::json(200, table.clone())), ("GET /runs/models", MockReply::json(200, table))]);

    // When the table is printed
    let r = w.models(&["--refresh"]);

    // Then the service was told to ask its sources, and each model says what it is good for
    assert_eq!(r.exit_code, 0, "{} {}", r.stdout, r.stderr);
    assert_eq!(w.service.requests()[0].url, "/runs/models?refresh=1");
    let all = printed(&r);
    assert_eq!(all["models"][0], json!({ "subscription": "minimax", "model": MODEL, "billing": "flat-rate", "automatic": true, "image": true, "tools": true, "context": 200_000, "price": { "input": 0.1, "output": 0.5 }, "qualifiedFor": ["document"] }));
    assert_eq!((all["askedAt"].clone(), all["models"].as_array().unwrap().len(), all["misses"][0]["source"].clone()), (json!("2027-01-01T00:00:00.000Z"), 2, json!("codex")));

    // And without an option the same table is printed, from what the service knows
    assert_eq!(printed(&w.models(&[]))["models"], all["models"]);
    assert_eq!(w.service.requests()[1].url, "/runs/models");

    // And a job type shows its ladder, without the model nobody may pick
    let of_job = printed(&w.models(&["--job", "document"]))["models"].clone();
    assert_eq!((of_job.as_array().unwrap().len(), of_job[0]["model"].clone()), (1, json!(MODEL)));
}
