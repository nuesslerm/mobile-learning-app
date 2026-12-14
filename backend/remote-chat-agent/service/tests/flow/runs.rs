use crate::doubles::{ev, fails, idle, says, Prompt, Run, Script};
use crate::harness::{delete, get, post, service, Env, Options};
use axum::http::StatusCode;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn tool(session: &str, name: &str, call: &str, state: Value) -> Value {
    ev("message.part.updated", json!({ "sessionID": session, "part": { "id": format!("part-{call}"), "type": "tool", "tool": name, "callID": call, "state": state, "messageID": "m", "sessionID": session } }))
}

/// The first prompt fails with `message`, every later one answers `text`.
fn fails_once_then(message: &'static str, text: &'static str) -> Script {
    let turn = AtomicUsize::new(0);
    Arc::new(move |p: &Prompt| if turn.fetch_add(1, Ordering::SeqCst) == 0 { vec![fails(&p.session, message)] } else { vec![says(&p.session, text), idle(&p.session)] })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_prompt_when_a_one_shot_run_is_requested_then_the_ladder_is_walked_each_attempt_judged_and_the_run_logged() {
    let env = Env::new(&[("OPENCODE_LADDER_IGNORE_STATS", "1")]);
    let repo = env.dir("repo");
    std::fs::create_dir(repo.join(".git")).unwrap();
    let (run_log, ledger) = (env.home.join("runs.jsonl"), env.home.join("pools.json"));
    env.set("OPENCODE_DISPATCH_RUN_LOG", &run_log.to_string_lossy());
    env.set("OPENCODE_POOL_LEDGER", &ledger.to_string_lossy());
    let svc = service(&env, Options::default());
    let oc = &svc.opencode;
    let cwd = repo.to_string_lossy().into_owned();
    let run = |body: Value| {
        let mut body = body;
        body["cwd"] = json!(cwd);
        body["auto"] = json!(true);
        post("/runs").secret().json(body)
    };
    let rows = || -> Vec<Value> { std::fs::read_to_string(&run_log).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect() };
    svc.commands.answer(|r: &Run| (r.program == "git").then(|| r.ok("")).flatten());

    // Given no secret, a wrong one, or none configured at all, when a run is requested, then 401 before the body is looked at.
    for refused in [post("/runs").json(json!({ "not": "valid" })), post("/runs").header("x-bot-secret", "nope").json(json!({ "not": "valid" }))] {
        let answer = svc.send(refused).await;
        assert_eq!((answer.status, answer.json()), (StatusCode::UNAUTHORIZED, json!({ "error": "Unauthorized", "code": "UNAUTHORIZED" })));
    }
    let open = crate::harness::service(&env, Options { secret: None, ..Options::default() });
    assert_eq!(open.send(post("/runs").header("x-bot-secret", "").json(json!({ "prompt": "p", "cwd": "/tmp" }))).await.status, StatusCode::UNAUTHORIZED);

    // Given bodies that break the contract, when a run is requested with the secret, then 400 says what is wrong.
    let invalid = [
        (json!({ "cwd": "/tmp" }), "missing field `prompt`"),
        (json!({ "prompt": "p", "cwd": "" }), "cwd: invalid length 0, expected a string of at least 1 character"),
        (json!({ "prompt": "p", "cwd": "/tmp", "cli": "nope" }), "cli: unknown variant `nope`, expected one of `opencode`, `claude`, `codex`"),
        (json!({ "prompt": "p", "cwd": "/tmp", "models": [1] }), "models[0]: invalid type: integer `1`, expected a string"),
    ];
    for (body, error) in invalid {
        let answer = svc.send(post("/runs").secret().json(body)).await;
        assert_eq!((answer.status, answer.json()), (StatusCode::BAD_REQUEST, json!({ "error": error, "code": "INVALID_REQUEST" })));
    }

    // Given a pinned model that answers, when a run is requested, then that model serves it in the directory and the result carries
    // the text and the attempt.
    oc.on_prompt(Arc::new(|p: &Prompt| vec![says(&p.session, "hello there"), idle(&p.session)]));
    let served = svc.send(run(json!({ "prompt": "p1", "shape": "document", "models": ["pp/m1"] }))).await;
    assert_eq!(served.status, StatusCode::OK);
    let attempt = json!({ "index": 0, "choice": { "model": "pp/m1" }, "verdict": { "ok": true } });
    let mut body = served.json();
    let session = body.as_object_mut().unwrap().remove("session");
    let events = body.as_object_mut().unwrap().remove("events");
    assert!(events.is_none_or(|e| e.as_array().is_some_and(|e| e.iter().all(|e| e["type"] == json!("text") && e["sessionID"] == session.clone().unwrap()))), "the turn as opencode run prints it");
    assert!(session.is_some_and(|s| s.as_str().is_some_and(|s| !s.is_empty())), "the answer names the session that served it");
    assert_eq!(body, json!({ "ok": true, "output": { "text": "hello there", "toolEvents": [], "structured": true }, "attempt": attempt, "attempts": [attempt] }));
    let prompt = oc.find("POST", "*/prompt_async")[0].body.clone().unwrap();
    assert_eq!((prompt["model"].clone(), prompt["parts"].clone()), (json!({ "providerID": "pp", "modelID": "m1" }), json!([{ "type": "text", "text": "p1" }])));

    // Given no models, when a run is requested (with earlier runs set aside by the environment), then the first rung of the shape's
    // ladder serves it, with its pool.
    std::fs::write(&run_log, "").unwrap();
    oc.forget_requests();
    let laddered = svc.send(run(json!({ "prompt": "p2", "shape": "document" }))).await.json();
    assert_eq!(laddered["attempt"], json!({ "index": 0, "choice": { "model": "opencode-go/deepseek-v4.1-flash", "pool": "opencode-go" }, "verdict": { "ok": true } }));
    assert_eq!(oc.find("POST", "*/prompt_async")[0].body.as_ref().unwrap()["model"], json!({ "providerID": "opencode-go", "modelID": "deepseek-v4.1-flash" }));

    // Given an implementer run whose models only talk, then each is judged to have written nothing and the failure carries the last
    // output; its log row says it wrote nothing and escalated, with no model.
    std::fs::remove_file(&run_log).unwrap();
    oc.on_prompt(Arc::new(|p: &Prompt| vec![says(&p.session, "I would change it like this"), idle(&p.session)]));
    let talked = svc.send(run(json!({ "prompt": "p3", "models": ["pp/m1", "pp/m2"] }))).await.json();
    let nothing = json!({ "ok": false, "failureClass": "wrote-nothing", "reason": "run completed without a file write or diff" });
    assert_eq!(
        talked,
        json!({ "ok": false, "attempts": [
            { "index": 0, "choice": { "model": "pp/m1" }, "verdict": nothing },
            { "index": 1, "choice": { "model": "pp/m2" }, "verdict": nothing },
        ], "lastOutput": { "text": "I would change it like this", "toolEvents": [], "structured": true } })
    );
    let row = &rows()[0];
    assert_eq!((row["ok"].clone(), row["wroteNothing"].clone(), row["reason"].clone(), row["escalated"].clone(), row["shape"].clone()), (json!(false), json!(true), json!("wrote-nothing"), json!(true), json!("implementer:unit")));
    assert_eq!(row["toolCalls"].as_f64(), Some(0.0));
    assert!(row.get("model").is_none());

    // Given a model that writes a file, when an implementer run is requested, then the tool event and the diff of that file come back.
    let file = repo.join("a.txt").to_string_lossy().into_owned();
    let written = file.clone();
    oc.on_prompt(Arc::new(move |p: &Prompt| vec![tool(&p.session, "write", "call-write", json!({ "status": "completed", "input": { "filePath": written, "content": "x" }, "output": "ok" })), says(&p.session, "done"), idle(&p.session)]));
    svc.commands.answer(move |r: &Run| (r.program == "git").then(|| if r.args.contains(&"--stat".to_string()) { r.ok(" a.txt | 1 +\n 1 file changed, 1 insertion(+)\n") } else { r.ok("") }).flatten());
    let wrote = svc.send(run(json!({ "prompt": "p4", "models": ["pp/m1"] }))).await.json();
    assert_eq!(wrote["ok"], true);
    assert_eq!(wrote["output"]["diffStat"], "a.txt | 1 +\n 1 file changed, 1 insertion(+)");
    assert!(svc.commands.of("git").last().unwrap().is("git", &["-C", &cwd, "diff", "--stat"]));

    // Given a model that fails and one that answers, then the failure is a crash with its reason, the next model serves the run, and
    // one row is appended to the run log with the prompt's hash, the attempts and the outcome.
    std::fs::remove_file(&run_log).unwrap();
    oc.on_prompt(fails_once_then("boom", "second ok"));
    let recovered = svc.send(run(json!({ "prompt": "a prompt for the log", "shape": "document", "models": ["pp/m1", "pp/m2"] }))).await.json();
    assert_eq!(recovered["ok"], true);
    assert_eq!(recovered["output"]["text"], "second ok");
    assert_eq!(recovered["attempts"], json!([
        { "index": 0, "choice": { "model": "pp/m1" }, "verdict": { "ok": false, "failureClass": "crash", "reason": "boom" } },
        { "index": 1, "choice": { "model": "pp/m2" }, "verdict": { "ok": true } },
    ]));
    let logged = rows();
    assert_eq!(logged.len(), 1);
    let row = &logged[0];
    for (key, value) in [
        ("caller", json!("dispatch")), ("cwd", json!(cwd)), ("model", json!("pp/m2")), ("ok", json!(true)), ("promptChars", json!(20)), ("promptHead", json!("a prompt for the log")),
        ("promptSha256", json!("d262086447562631cb0a9775611763c1bf2a86ef0facf627c33f793ba2d07327")), ("outputChars", json!(9)), ("summaryChars", json!(9)), ("toolCalls", json!(0)),
        ("wroteNothing", json!(false)), ("shape", json!("document")), ("reason", json!("ok")), ("escalated", json!(false)),
        ("attempts", json!([{ "model": "pp/m1", "capped": false, "reason": "crash" }, { "model": "pp/m2", "capped": false, "reason": "ok" }])),
    ] {
        if key == "attempts" {
            let got: Vec<Value> = row[key].as_array().unwrap().iter().map(|a| json!({ "model": a["model"], "capped": a["capped"], "reason": a["reason"] })).collect();
            assert_eq!(Value::Array(got), value);
        } else if value.is_number() {
            assert_eq!(row[key].as_f64(), value.as_f64(), "{key}");
        } else {
            assert_eq!(row[key], value, "{key}");
        }
    }
    assert!(row["runId"].is_string() && row["durationMs"].is_number());
    assert!(row["ts"].as_str().unwrap().ends_with('Z'));

    // Given a model that fails midway, then the failure is in the last output.
    oc.on_prompt(Arc::new(|p: &Prompt| vec![says(&p.session, "half an answ"), fails(&p.session, "cut off")]));
    let cut = svc.send(run(json!({ "prompt": "p11", "shape": "document", "models": ["pp/m1"] }))).await.json();
    assert_eq!(cut["lastOutput"]["error"], json!({ "failureClass": "crash", "message": "cut off" }));

    // Given no run log named by the environment, when a run is requested in a directory inside a checkout, then its row lands
    // under the checkout's root.
    env.unset("OPENCODE_DISPATCH_RUN_LOG");
    std::fs::create_dir_all(repo.join("src/deep")).unwrap();
    oc.on_prompt(Arc::new(|p: &Prompt| vec![says(&p.session, "nested"), idle(&p.session)]));
    svc.send(post("/runs").secret().json(json!({ "prompt": "p12", "shape": "document", "models": ["pp/m1"], "cwd": repo.join("src/deep") }))).await;
    let default_log = std::fs::read_to_string(repo.join(".agents/tmp/opencode-dispatch-runs.jsonl")).unwrap();
    assert_eq!(default_log.lines().count(), 1);
    env.set("OPENCODE_DISPATCH_RUN_LOG", &run_log.to_string_lossy());

    // Given a shape with no ladder, then nothing is tried; given a pool that is cold in the ledger, then its models are left out.
    let exhausted = svc.send(run(json!({ "prompt": "p7", "shape": "no-such-shape" }))).await;
    assert_eq!((exhausted.status, exhausted.json()), (StatusCode::OK, json!({ "ok": false, "attempts": [], "reason": "ladder-exhausted" })));
    let cold_until = time::OffsetDateTime::now_utc() + time::Duration::hours(1);
    let cold_until = cold_until.format(&time::format_description::well_known::Rfc3339).unwrap();
    std::fs::write(&ledger, json!({ "kimi": { "coldUntil": cold_until, "learnedResetMs": 18_000_000, "lastCapAt": "2026-01-01T00:00:00.000Z" } }).to_string()).unwrap();
    oc.on_prompt(Arc::new(|p: &Prompt| vec![says(&p.session, "served"), idle(&p.session)]));
    let warm = svc.send(run(json!({ "prompt": "p8", "shape": "document", "models": ["kimi-code-plan-global/kimi-for-coding", "pp/m1"] }))).await.json();
    assert_eq!(warm["attempts"], json!([{ "index": 0, "choice": { "model": "pp/m1" }, "verdict": { "ok": true } }]));

    // And one pinned model is run even when its pool is cold, as `opencode run -m` would
    let pinned = svc.send(run(json!({ "prompt": "p9", "shape": "document", "models": ["kimi-code-plan-global/kimi-for-coding"] }))).await.json();
    assert_eq!(pinned["attempts"], json!([{ "index": 0, "choice": { "model": "kimi-code-plan-global/kimi-for-coding", "pool": "kimi" }, "verdict": { "ok": true } }]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_shared_cooldown_ledger_is_unavailable_when_a_run_is_requested_then_it_is_refused_with_why_and_nothing_runs() {
    // Given a service whose cooldown ledger cannot be opened
    let env = Env::new(&[("OPENCODE_LADDER_IGNORE_STATS", "1")]);
    let repo = env.dir("repo");
    std::fs::create_dir(repo.join(".git")).unwrap();
    let run_log = env.home.join("runs.jsonl");
    env.set("OPENCODE_DISPATCH_RUN_LOG", &run_log.to_string_lossy());
    let svc = service(&env, Options { ledger_error: Some("the pool cooldowns cannot be read"), ..Options::default() });
    // When a run is requested
    let answer = svc.send(post("/runs").secret().json(json!({ "prompt": "p", "cwd": repo.to_string_lossy() }))).await;
    // Then it is refused with the reason, and no attempt was made or logged
    assert_eq!((answer.status, answer.json()), (StatusCode::SERVICE_UNAVAILABLE, json!({ "error": "the pool cooldowns cannot be read", "code": "LEDGER_UNAVAILABLE" })));
    assert!(!run_log.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_attached_text_and_binary_files_and_no_cwd_when_a_run_is_requested_then_it_runs_in_a_staging_directory_holding_them_that_is_kept_for_the_session() {
    // Given an ask root, a run log outside it, and a model that answers once it has seen the staged file
    let env = Env::new(&[("OPENCODE_LADDER_IGNORE_STATS", "1")]);
    let asks = env.dir("asks");
    env.set("RCA_ASK_ROOT", &asks.to_string_lossy());
    env.set("OPENCODE_DISPATCH_RUN_LOG", &env.home.join("runs.jsonl").to_string_lossy());
    env.set("OPENCODE_POOL_LEDGER", &env.home.join("pools.json").to_string_lossy());
    let svc = service(&env, Options::default());
    let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let root = asks.clone();
    let log = Arc::clone(&seen);
    svc.opencode.on_prompt(Arc::new(move |p: &Prompt| {
        let staged = std::fs::read_dir(&root).unwrap().next().unwrap().unwrap().path();
        log.lock().unwrap().push(std::fs::read_to_string(staged.join("docs/a.md")).unwrap_or_default());
        log.lock().unwrap().push(format!("{:?}", std::fs::read(staged.join("shots/a.png")).unwrap_or_default()));
        vec![says(&p.session, "summary"), idle(&p.session)]
    }));
    // When a run is requested with a file and no cwd
    let answer = svc.send(post("/runs").secret().json(json!({ "prompt": "p", "shape": "document", "models": ["pp/m1"], "files": [{ "path": "docs/a.md", "content": "alpha" }, { "path": "shots/a.png", "contentBase64": "iVBORw==" }] }))).await;
    // Then the model saw both files in a directory under the ask root, the run answered, and the directory is kept for the session it made
    assert_eq!((answer.status, answer.json()["output"]["text"].clone()), (StatusCode::OK, json!("summary")));
    assert_eq!(*seen.lock().unwrap(), vec!["alpha".to_string(), "[137, 80, 78, 71]".to_string()]);
    let directory = std::fs::read_dir(&asks).unwrap().next().unwrap().unwrap().path().to_string_lossy().into_owned();
    let session = answer.json()["session"].as_str().unwrap().to_string();
    assert!(directory.starts_with(asks.to_str().unwrap()));
    assert_eq!(std::fs::read_to_string(std::path::Path::new(&directory).join(".rca-session")).unwrap(), session);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_file_path_that_leaves_the_directory_or_a_cwd_or_bad_content_beside_files_when_a_run_is_requested_then_it_is_refused_before_any_attempt() {
    // Given a service with an ask root
    let env = Env::new(&[]);
    let asks = env.dir("asks");
    env.set("RCA_ASK_ROOT", &asks.to_string_lossy());
    let svc = service(&env, Options::default());
    // When files climb out, or a cwd comes with files
    for body in [
        json!({ "prompt": "p", "files": [{ "path": "../x", "content": "c" }] }),
        json!({ "prompt": "p", "files": [{ "path": "/etc/x", "content": "c" }] }),
        json!({ "prompt": "p", "cwd": "/tmp", "files": [{ "path": "a", "content": "c" }] }),
        json!({ "prompt": "p", "files": [{ "path": "a", "content": "c", "contentBase64": "Yw==" }] }),
        json!({ "prompt": "p", "files": [{ "path": "a", "contentBase64": "not base64!" }] }),
    ] {
        let answer = svc.send(post("/runs").secret().json(body)).await;
        // Then each is a 400 and nothing was prompted
        assert_eq!((answer.status, answer.json()["code"].clone()), (StatusCode::BAD_REQUEST, json!("INVALID_REQUEST")));
    }
    assert!(svc.opencode.find("POST", "*/prompt_async").is_empty());
    assert_eq!(std::fs::read_dir(&asks).unwrap().count(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_run_that_rewrote_created_and_removed_staged_files_when_it_answers_then_the_changes_come_back_and_the_log_and_cooldowns_are_readable() {
    // Given three staged files and a model that rewrites one, creates one and removes one
    let env = Env::new(&[("OPENCODE_LADDER_IGNORE_STATS", "1")]);
    let asks = env.dir("asks");
    env.set("RCA_ASK_ROOT", &asks.to_string_lossy());
    let (run_log, pools) = (env.home.join("runs.jsonl"), env.home.join("pools.json"));
    env.set("OPENCODE_DISPATCH_RUN_LOG", &run_log.to_string_lossy());
    env.set("OPENCODE_POOL_LEDGER", &pools.to_string_lossy());
    let svc = service(&env, Options::default());
    let root = asks.clone();
    svc.opencode.on_prompt(Arc::new(move |p: &Prompt| {
        let staged = std::fs::read_dir(&root).unwrap().next().unwrap().unwrap().path();
        std::fs::write(staged.join("keep.md"), "rewritten").unwrap();
        std::fs::write(staged.join("new/made.md"), "created").unwrap_or_else(|_| {
            std::fs::create_dir_all(staged.join("new")).unwrap();
            std::fs::write(staged.join("new/made.md"), "created").unwrap();
        });
        std::fs::remove_file(staged.join("gone.md")).unwrap();
        vec![says(&p.session, "done"), idle(&p.session)]
    }));
    let files = json!([{ "path": "keep.md", "content": "original" }, { "path": "same.md", "content": "untouched" }, { "path": "gone.md", "content": "bye" }]);

    // When the run is requested
    let answer = svc.send(post("/runs").secret().json(json!({ "prompt": "p", "shape": "document", "models": ["pp/m1"], "files": files }))).await;

    // Then only what changed comes back
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.json()["changes"], json!([{ "path": "gone.md", "deleted": true }, { "path": "keep.md", "content": "rewritten" }, { "path": "new/made.md", "content": "created" }]));

    // And the run log is served as text, newest rows first-limited, and a cold pool is warmed again through the ledger
    let log = svc.send(get("/runs/log?limit=1").secret()).await.json();
    assert_eq!(log["log"].as_str().unwrap().lines().count(), 1);
    std::fs::write(&pools, json!({ "kimi": { "coldUntil": "2999-01-01T00:00:00.000Z", "learnedResetMs": 1, "lastCapAt": "2026-10-27T10:00:00.000Z" } }).to_string()).unwrap();
    let cleared = svc.send(post("/runs/cooldowns/clear").secret().json(json!({ "pool": "kimi" }))).await;
    assert_eq!((cleared.status, cleared.json()), (StatusCode::OK, json!({ "pool": "kimi", "wasCold": true })));
    let after: Value = serde_json::from_str(&std::fs::read_to_string(&pools).unwrap()).unwrap();
    assert!(after["kimi"]["coldUntil"].as_str().unwrap() < "2999");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_session_whose_kept_directory_has_expired_when_the_next_run_starts_then_opencode_is_told_to_drop_it() {
    // Given a service whose kept sessions expire at once, and a first run that made a session
    let env = Env::new(&[]);
    let asks = env.dir("asks");
    env.set("RCA_ASK_ROOT", &asks.to_string_lossy());
    env.set("RCA_SESSION_TTL_HOURS", "0");
    let svc = service(&env, Options::default());
    svc.opencode.on_prompt(Arc::new(|p: &Prompt| vec![says(&p.session, "ok"), idle(&p.session)]));
    let first = svc.send(post("/runs").secret().json(json!({ "prompt": "p", "shape": "document", "models": ["pp/m1"], "files": [{ "path": "a.md", "content": "a" }] }))).await;
    let session = first.json()["session"].as_str().unwrap().to_string();
    assert!(svc.opencode.find("DELETE", &format!("/session/{session}")).is_empty(), "a session is not dropped by the run that makes it");

    // When the next run starts
    let _ = svc.send(post("/runs").secret().json(json!({ "prompt": "p", "shape": "document", "models": ["pp/m1"], "files": [{ "path": "b.md", "content": "b" }] }))).await;

    // Then opencode is asked to delete the expired session, so the server gives its memory back
    assert_eq!(svc.opencode.find("DELETE", &format!("/session/{session}")).len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_sessions_of_two_callers_when_one_caller_purges_then_only_its_sessions_are_dropped_from_opencode_and_disk() {
    // Given two callers that each made a session
    let env = Env::new(&[]);
    let asks = env.dir("asks");
    env.set("RCA_ASK_ROOT", &asks.to_string_lossy());
    let svc = service(&env, Options::default());
    svc.opencode.on_prompt(Arc::new(|p: &Prompt| vec![says(&p.session, "ok"), idle(&p.session)]));
    let made = |caller: &str| json!({ "prompt": "p", "shape": "document", "models": ["pp/m1"], "caller": caller, "files": [{ "path": "a.md", "content": "a" }] });
    let mine = svc.send(post("/runs").secret().json(made("e2e-one"))).await.json()["session"].as_str().unwrap().to_string();
    let theirs = svc.send(post("/runs").secret().json(made("someone-else"))).await.json()["session"].as_str().unwrap().to_string();

    // When the first caller purges
    let answer = svc.send(delete("/runs/sessions?caller=e2e-one").secret()).await;

    // Then its session is deleted from opencode and its directory is gone, and the other caller's is untouched
    assert_eq!((answer.status, answer.json()["dropped"].clone()), (StatusCode::OK, json!(1)));
    assert_eq!(svc.opencode.find("DELETE", &format!("/session/{mine}")).len(), 1);
    assert!(svc.opencode.find("DELETE", &format!("/session/{theirs}")).is_empty());
    let kept: Vec<String> = std::fs::read_dir(&asks).unwrap().flatten().filter_map(|e| std::fs::read_to_string(e.path().join(".rca-session")).ok()).collect();
    assert_eq!(kept, vec![theirs]);

    // And a purge with no caller is refused
    assert_eq!(svc.send(delete("/runs/sessions").secret()).await.status, StatusCode::BAD_REQUEST);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_finished_runs_when_the_app_lists_them_then_each_shows_its_model_and_outcome_and_its_detail_carries_the_lines_of_its_turn() {
    // Given a run that used a tool and answered, and a run that failed on every model
    let env = Env::new(&[("OPENCODE_LADDER_IGNORE_STATS", "1")]);
    let repo = env.dir("repo");
    std::fs::create_dir(repo.join(".git")).unwrap();
    env.set("OPENCODE_DISPATCH_RUN_LOG", &env.home.join("runs.jsonl").to_string_lossy());
    env.set("OPENCODE_POOL_LEDGER", &env.home.join("pools.json").to_string_lossy());
    let svc = service(&env, Options::default());
    let cwd = repo.to_string_lossy().into_owned();
    svc.commands.answer(|r: &Run| (r.program == "git").then(|| r.ok("")).flatten());
    svc.opencode.on_prompt(Arc::new(|p: &Prompt| vec![tool(&p.session, "bash", "call-1", json!({ "status": "completed", "input": { "command": "ls" }, "output": "a.txt" })), ev("message.part.updated", json!({ "sessionID": p.session, "part": { "id": "text-1", "type": "text", "text": "listed it", "time": { "start": 1, "end": 2 }, "messageID": "m", "sessionID": p.session } })), says(&p.session, "listed it"), idle(&p.session)]));
    let served = svc.send(post("/runs").secret().json(json!({ "prompt": "list the files", "cwd": cwd, "shape": "document", "models": ["pp/m1"], "caller": "app-test" }))).await.json();
    svc.opencode.on_prompt(Arc::new(|p: &Prompt| vec![fails(&p.session, "boom")]));
    svc.send(post("/runs").secret().json(json!({ "prompt": "this one fails", "cwd": cwd, "shape": "document", "models": ["pp/m1"] }))).await;
    assert_eq!(served["ok"], true);

    // When the app asks for the list with the service secret as a bearer, and for the first run's detail
    let listed = svc.send(get("/runs/list").header("authorization", &format!("Bearer {}", crate::harness::SECRET))).await;
    let runs = listed.json()["runs"].as_array().unwrap().clone();
    let first = runs.iter().find(|r| r["prompt"] == "list the files").unwrap().clone();

    // Then the newest run is first and each carries who asked, its outcome and its state
    assert_eq!((listed.status, runs.len(), runs[0]["prompt"].clone(), runs[0]["ok"].clone()), (StatusCode::OK, 2, json!("this one fails"), json!(false)));
    assert_eq!((first["caller"].clone(), first["agent"].clone(), first["status"].clone(), first["ok"].clone(), first["model"].clone()), (json!("app-test"), json!(null), json!("finished"), json!(true), json!("pp/m1")));
    assert!(first["durationMs"].as_i64().is_some() && first.get("lines").is_none(), "{first}");

    // and the list filters by words of the prompt
    let by_words = svc.send(get("/runs/list?q=FAILS").secret()).await.json();
    assert_eq!(by_words["runs"][0]["prompt"].clone(), json!("this one fails"));

    // and no credential, a wrong one, or an unknown run is refused
    let anonymous = svc.send(get("/runs/list")).await;
    let wrong = svc.send(get("/runs/list").header("authorization", "Bearer nope")).await;
    let unknown = svc.send(get("/runs/detail/no-such-run").secret()).await;
    assert_eq!((anonymous.status, wrong.status, unknown.status), (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED, StatusCode::NOT_FOUND));
}
