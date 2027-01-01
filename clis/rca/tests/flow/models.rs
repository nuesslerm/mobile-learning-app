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
