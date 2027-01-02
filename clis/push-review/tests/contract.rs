//! A push reviewed from end to end: a real git repository, an rca service and a CI host that stand in on loopback.
use push_review::infrastructure::verb;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::{accept, Message};

fn git(repo: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=dev"];
    let out = waits::output(Command::new("git").arg("-C").arg(repo).args(who).args(args), Duration::from_secs(30)).unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(repo: &Path, path: &str, text: &str) -> String {
    std::fs::write(repo.join(path), text).unwrap();
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-qm", path]);
    git(repo, &["rev-parse", "HEAD"])
}

/// Mints a bearer over HTTP and answers each `runs.ask` on the socket with `run`, one connection at a time.
fn rca_service(run: impl Fn(&str) -> Value + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut start = [0u8; 4];
            stream.peek(&mut start).unwrap();
            if &start == b"POST" {
                mint(&mut stream);
                continue;
            }
            let mut socket = accept(stream).unwrap();
            while let Ok(Message::Text(text)) = socket.read() {
                let request: Value = serde_json::from_str(text.as_str()).unwrap();
                let answer = json!({ "id": request["id"], "result": { "run": run(request["params"]["prompt"].as_str().unwrap()) } });
                socket.send(Message::Text(answer.to_string().into())).unwrap();
            }
        }
    });
    url
}

fn mint(stream: &mut TcpStream) {
    let mut request = String::new();
    let mut chunk = [0u8; 1024];
    while !request.ends_with('}') {
        let read = stream.read(&mut chunk).unwrap();
        request.push_str(&String::from_utf8_lossy(&chunk[..read]));
    }
    assert!(request.starts_with("POST /agent/v1/bearers ") && request.contains("s3cret"), "{request}");
    let body = json!({ "token": "bearer" }).to_string();
    write!(stream, "HTTP/1.1 201 Created\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
}

/// A host with one open change, a finished run at `base`, and the reviews it was given. It refuses a comment on a line of a file named `hidden.rs`.
fn ci_host(base: String) -> (String, Arc<Mutex<Vec<Value>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    let reviews: Arc<Mutex<Vec<Value>>> = Arc::default();
    let kept = Arc::clone(&reviews);
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let mut body = String::new();
            request.as_reader().read_to_string(&mut body).unwrap();
            let path = request.url().split('?').next().unwrap().trim_start_matches("/repos/acme/app/").to_string();
            let bot = json!({ "login": "github-actions[bot]", "type": "Bot" });
            let mut kept = kept.lock().unwrap();
            let (status, answer) = match (request.method().as_str(), path.as_str()) {
                ("GET", "actions/runs/9") => (200, json!({ "id": 9, "workflow_id": 4 })),
                ("GET", "actions/workflows/4/runs") => (
                    200,
                    json!({ "workflow_runs": [
                        { "id": 9, "conclusion": null, "head_sha": "now" },
                        { "id": 8, "conclusion": "cancelled", "head_sha": "replaced" },
                        { "id": 7, "conclusion": "failure", "head_sha": base },
                        { "id": 6, "conclusion": "success", "head_sha": "older" },
                    ] }),
                ),
                ("GET", "pulls") => (200, json!([{ "number": 5, "head": { "sha": "head" } }])),
                ("GET", "pulls/5/reviews") => (200, kept.iter().map(|review| json!({ "user": bot, "body": review["body"] })).collect()),
                ("GET", "pulls/5/comments") => (200, kept.iter().flat_map(|review| review["comments"].as_array().unwrap()).map(|comment| json!({ "user": bot, "body": comment["body"] })).collect()),
                ("POST", "pulls/5/reviews") => {
                    let review: Value = serde_json::from_str(&body).unwrap();
                    if review["comments"].as_array().unwrap().iter().any(|comment| comment["path"] == "hidden.rs") {
                        (422, json!({ "message": "Line could not be resolved" }))
                    } else {
                        kept.push(review);
                        (200, json!({ "html_url": "https://ci.example/review" }))
                    }
                }
                other => panic!("{other:?}"),
            };
            request.respond(tiny_http::Response::from_string(answer.to_string()).with_status_code(status)).unwrap();
        }
    });
    (url, reviews)
}

fn backends(dir: &Path, url: &str) -> std::path::PathBuf {
    let file = dir.join("backends.json");
    std::fs::write(&file, json!({ "ok": true, "backends": [{ "name": "rca-service", "url": url, "env": { "CHAT_AGENT_API_SECRET": "s3cret" } }] }).to_string()).unwrap();
    file
}

fn passed(findings: Value) -> Value {
    json!({ "ok": true, "output": { "text": json!({ "findings": findings }).to_string() } })
}

#[test]
fn given_two_pushes_since_the_last_finished_run_when_reviewed_twice_then_each_finding_is_posted_once_on_its_line() {
    // Given a finished run, then a push whose run was replaced and one more, and a model that finds something in each
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    git(repo, &["init", "-q"]);
    let base = commit(repo, "a.rs", "fn a() {}\n");
    commit(repo, "a.rs", "fn a() {}\nfn wait() { sleep(5) }\n");
    let head = commit(repo, "hidden.rs", "fn b() { boom() }\n");
    let (host, reviews) = ci_host(base.clone());
    for (name, value) in [("GITHUB_TOKEN", "t"), ("GITHUB_REPOSITORY", "acme/app"), ("GITHUB_RUN_ID", "9"), ("GITHUB_SHA", &head), ("GITHUB_REF_NAME", "dev"), ("GITHUB_API_URL", &host)] {
        std::env::set_var(name, value);
    }
    let service = rca_service(|prompt| {
        assert!(prompt.contains("## a.rs") && prompt.contains("2 +fn wait() { sleep(5) }"), "{prompt}");
        passed(json!([{ "path": "a.rs", "line": 2, "rule": "waits", "message": "A fixed wait." }]))
    });
    let backends = backends(repo, &service);

    // When the push is planned, Then it starts at the last run that finished and holds both pushes
    let plan = verb::plan(repo, None, None).unwrap();
    assert_eq!((&plan["base"], &plan["head"], &plan["files"], &plan["parts"]), (&json!(base), &json!(head), &json!(2), &json!(1)));

    // When the model is asked and its finding posted, Then the change has one review with the finding on its line
    let review = verb::ask(repo, &base, &head, &backends, Duration::from_secs(10)).unwrap();
    assert_eq!(review["ok"], true, "{review}");
    assert_eq!(verb::post(&review, true).unwrap()["posted"], 0);
    assert_eq!(verb::post(&review, false).unwrap(), json!({ "ok": true, "findings": 1, "posted": 1, "change": 5, "review": "https://ci.example/review" }));
    {
        let reviews = reviews.lock().unwrap();
        let on_line = &reviews[0]["comments"][0];
        assert_eq!((reviews.len(), &reviews[0]["commit_id"], &reviews[0]["event"], &on_line["path"], &on_line["line"]), (1, &json!(head), &json!("COMMENT"), &json!("a.rs"), &json!(2)));
    }

    // When the same finding comes again with one on a file the change does not show, Then only the new one is posted, in the review's text
    let again = json!({ "base": base, "head": head, "findings": [
        review["findings"][0],
        { "path": "hidden.rs", "line": 1, "rule": "bug", "message": "It fails.", "added": true, "fingerprint": "00aa" },
    ] });
    assert_eq!(verb::post(&again, false).unwrap()["posted"], 1);
    assert_eq!(verb::post(&again, false).unwrap()["posted"], 0);
    let reviews = reviews.lock().unwrap();
    assert_eq!((reviews.len(), &reviews[1]["comments"]), (2, &json!([])));
    assert!(reviews[1]["body"].as_str().unwrap().contains("`hidden.rs:1` **bug** It fails."), "{}", reviews[1]);
}

#[test]
fn given_a_model_that_does_not_answer_when_asked_then_the_review_says_why_and_a_push_without_code_asks_nobody() {
    // Given a push with code and a service whose ladder is spent
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    git(repo, &["init", "-q"]);
    let base = commit(repo, "a.rs", "fn a() {}\n");
    let code = commit(repo, "b.rs", "fn b() {}\n");
    let docs = commit(repo, "README.md", "Hello\n");
    let backends = backends(repo, &rca_service(|_| {
        let failed = |model: &str, reason: &str| json!({ "choice": { "model": model }, "verdict": { "ok": false, "reason": reason } });
        json!({ "ok": false, "attempts": [failed("first", "no answer in time"), failed("second", "no key")] })
    }));
    // When it is reviewed
    let review = verb::ask(repo, &base, &code, &backends, Duration::from_secs(10)).unwrap();
    // Then it is not ok and names what each model failed with
    assert_eq!((&review["ok"], &review["errors"], &review["findings"]), (&json!(false), &json!(["first: no answer in time; second: no key"]), &json!([])));
    // And a push of documents is a finished review without a service
    let review = verb::ask(repo, &code, &docs, Path::new("/nowhere"), Duration::from_secs(10)).unwrap();
    assert_eq!((&review["ok"], &review["parts"]), (&json!(true), &json!(0)));
}

#[test]
fn given_a_model_that_answers_in_prose_when_asked_then_it_is_asked_once_more_and_no_more() {
    // Given a push, and one model that keeps to the form the second time and one that never does
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    git(repo, &["init", "-q"]);
    let base = commit(repo, "a.rs", "fn a() {}\n");
    let head = commit(repo, "a.rs", "fn a() {}\nfn wait() { sleep(5) }\n");
    let review_by = |prose: usize| {
        let asked = Arc::new(Mutex::new(0));
        let count = asked.clone();
        let service = rca_service(move |_| {
            let mut count = count.lock().unwrap();
            *count += 1;
            if *count <= prose {
                return json!({ "ok": true, "output": { "text": "All good." } });
            }
            passed(json!([{ "path": "a.rs", "line": 2, "rule": "waits", "message": "A fixed wait." }]))
        });
        let review = verb::ask(repo, &base, &head, &backends(repo, &service), Duration::from_secs(10)).unwrap();
        let asked = *asked.lock().unwrap();
        (review["ok"].clone(), review["findings"].as_array().unwrap().len(), asked)
    };
    // When each is asked, Then the first gives its finding and the second is given up after two answers
    assert_eq!(review_by(1), (json!(true), 1, 2));
    assert_eq!(review_by(9), (json!(false), 0, 2));
}
