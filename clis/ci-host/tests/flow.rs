//! A job of the CI host against a loopback stand-in for its API: what a verb reads, writes and tells the runner.
use ci_host::{job, Host, Thread};
use serde_json::{json, Value};
use std::sync::mpsc;
use tiny_http::{Response, Server};

/// Answers each request from `route` and records `METHOD path body`.
fn host_api(route: impl Fn(&str, &str) -> (u16, Value) + Send + 'static) -> (String, mpsc::Receiver<String>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    let (seen, requests) = mpsc::channel();
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let mut body = String::new();
            request.as_reader().read_to_string(&mut body).unwrap();
            let (method, path) = (request.method().to_string(), request.url().to_string());
            let (status, answer) = route(&method, &path);
            seen.send(format!("{method} {path} {body}").trim_end().to_string()).unwrap();
            request.respond(Response::from_string(answer.to_string()).with_status_code(status)).unwrap();
        }
    });
    (url, requests)
}

fn jobs(ids: std::ops::Range<u64>) -> Value {
    json!({ "total_count": 130, "jobs": ids.map(|id| json!({ "id": id })).collect::<Vec<_>>() })
}

#[test]
fn given_a_job_of_a_run_when_a_verb_reads_and_reports_then_the_host_and_the_runner_get_what_it_said() {
    // Given a run of 130 jobs, a change with a comment of CI and one of a person, and a comment somebody already deleted
    let bot = json!({ "login": "github-actions[bot]", "type": "Bot" });
    let comments = json!([{ "id": 7, "user": bot, "body": "ours" }, { "id": 8, "user": { "login": "a-person", "type": "User" }, "body": "theirs" }]);
    let (url, requests) = host_api(move |method, path| match (method, path) {
        ("GET", "/repos/acme/app/actions/runs/77/jobs?per_page=100&page=1") => (200, jobs(0..100)),
        ("GET", "/repos/acme/app/actions/runs/77/jobs?per_page=100&page=2") => (200, jobs(100..130)),
        ("GET", "/repos/acme/app/issues/5/comments?per_page=100&page=1") => (200, comments.clone()),
        ("POST", "/repos/acme/app/commits/abc/comments") => (201, json!({ "id": 9 })),
        ("GET", "/repos/acme/app/actions/runs/1") => (403, json!({ "message": "forbidden" })),
        _ => (404, json!({ "message": "Not Found" })),
    });
    let dir = tempfile::tempdir().unwrap();
    let (summary, outputs) = (dir.path().join("summary"), dir.path().join("outputs"));
    for (name, value) in [("GITHUB_TOKEN", "t0ken"), ("GITHUB_REPOSITORY", "acme/app"), ("GITHUB_RUN_ID", "77"), ("GITHUB_SHA", "abc"), ("GITHUB_API_URL", &url), ("GITHUB_SERVER_URL", "https://ci.example"), ("GITHUB_EVENT_NAME", "workflow_dispatch")] {
        std::env::set_var(name, value);
    }
    std::env::set_var("GITHUB_STEP_SUMMARY", &summary);
    std::env::set_var("GITHUB_OUTPUT", &outputs);
    let host = Host::of_job().unwrap();

    // When the jobs are listed, Then both pages come back and no third is asked for
    assert_eq!(host.jobs("77").unwrap().len(), 130);
    assert_eq!(requests.try_iter().count(), 2);

    // When CI's comments of the change are read, Then the person's is not among them
    let own: Vec<u64> = host.own_comments(Thread::Change(5)).unwrap().iter().filter_map(|comment| comment["id"].as_u64()).collect();
    assert_eq!(own, [7]);

    // When a commit gets a comment and the deleted one is deleted again, Then the first is written and the second is no failure
    assert_eq!(host.comment(Thread::Commit("abc"), "red").unwrap(), json!(9));
    host.delete_comment(Thread::Change(5), 3).unwrap();
    let sent: Vec<String> = requests.try_iter().skip(1).collect();
    assert_eq!(sent, ["POST /repos/acme/app/commits/abc/comments {\"body\":\"red\"}", "DELETE /repos/acme/app/issues/comments/3"]);

    // When the host refuses, Then the error says what was asked and why it failed
    assert_eq!(host.run("1").unwrap_err(), "reading the run: HTTP 403: forbidden");

    // When the job reports, Then the summary and the outputs hold it, and an output of two lines is refused
    assert_eq!(job::summarize("### Done"), Ok(true));
    job::set_outputs(&[("jobs", 3)]).unwrap();
    assert!(job::set_outputs(&[("jobs", "3\ngo=true")]).is_err());
    assert_eq!((std::fs::read_to_string(&summary).unwrap().as_str(), std::fs::read_to_string(&outputs).unwrap().as_str()), ("### Done\n", "jobs=3\n"));

    // When the run is named, Then its trigger and its page are the host's
    assert_eq!(job::trigger(), Some(job::Trigger::Manual));
    assert_eq!(job::run_url().as_deref(), Some("https://ci.example/acme/app/actions/runs/77"));
    assert_eq!(job::error_line("cache", "50% lost\nstop"), "::error title=cache::50%25 lost%0Astop");
}
