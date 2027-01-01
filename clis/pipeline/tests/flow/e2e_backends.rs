//! `wf test backends up|down` with stand-in binaries (a python server answering /health on $PORT, or one that dies): what it prints, what it
//! leaves running, and what `down` stops. The real build and start of rca-service and leetcode-backend is a hosted run's.
use crate::support::{last_json, run_wf, RunOpts};
use serde_json::{json, Value};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const SERVER: &str = "#!/usr/bin/env python3\nimport http.server, os\nclass H(http.server.BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200 if self.path == '/health' else 404)\n        self.end_headers()\n        self.wfile.write(b'{\"status\":\"ok\"}')\n    def log_message(self, *a): pass\nhttp.server.ThreadingHTTPServer(('127.0.0.1', int(os.environ['PORT'])), H).serve_forever()\n";
const DIES: &str = "#!/bin/sh\necho 'config missing' >&2\nexit 3\n";

struct Sandbox {
    root: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Sandbox { root: tempfile::Builder::new().prefix("e2e-backends-").tempdir().unwrap() }
    }

    fn stub(&self, name: &str, body: &str) -> PathBuf {
        let path = self.root.path().join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn state(&self) -> PathBuf {
        self.root.path().join("state")
    }

    fn wf(&self, args: &[&str], rca: &Path, leetcode: &Path) -> (i32, Value) {
        self.wf_env(args, rca, leetcode, &[])
    }

    fn wf_env(&self, args: &[&str], rca: &Path, leetcode: &Path, env: &[(&str, &str)]) -> (i32, Value) {
        let state = self.state().display().to_string();
        let mut all = vec!["test", "backends"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--dir", &state]);
        let mut opts = RunOpts::default().env("RCA_SERVICE_BIN", &rca.display().to_string()).env("LEETCODE_BACKEND_BIN", &leetcode.display().to_string());
        for (k, v) in env {
            opts = opts.env(k, v);
        }
        let r = run_wf(&all, &opts);
        (r.exit_code, last_json(&r))
    }
}

fn up(url: &str) -> bool {
    TcpStream::connect(url.trim_start_matches("http://")).is_ok()
}

fn alive(pid: u64) -> bool {
    let state = std::process::Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().unwrap().stdout;
    String::from_utf8_lossy(&state).trim().chars().next().is_some_and(|s| s != 'Z')
}

fn health(url: &str) -> u16 {
    use std::io::{Read, Write};
    let mut s = TcpStream::connect(url.trim_start_matches("http://")).unwrap();
    s.write_all(b"GET /health HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out.split(' ').nth(1).unwrap().parse().unwrap()
}

#[test]
fn given_two_backends_when_up_runs_then_one_json_names_urls_pids_and_env_and_down_stops_them() {
    // Given stand-in binaries for rca-service and leetcode-backend
    let sb = Sandbox::new();
    let (rca, leetcode) = (sb.stub("rca", SERVER), sb.stub("leetcode", SERVER));
    // When up runs
    let (code, out) = sb.wf(&["up"], &rca, &leetcode);
    // Then it prints ok with a url, pid and health url for each, in a fixed order
    assert_eq!(code, 0, "{out}");
    assert_eq!(out["ok"], json!(true));
    let backends = out["backends"].as_array().unwrap();
    let names: Vec<&str> = backends.iter().map(|b| b["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["rca-service", "leetcode-backend"]);
    for b in backends {
        let mut keys: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["bin", "env", "health", "host", "log", "name", "pid", "port", "url"], "{b}");
        // And the health probe answers 200 on the url it printed
        assert_eq!(health(b["url"].as_str().unwrap()), 200);
        assert_eq!(b["health"], json!(format!("{}/health", b["url"].as_str().unwrap())));
    }
    // And the env a test points at each carries its host, port and a secret of this run
    let rca_env = &backends[0]["env"];
    assert_eq!((rca_env["RCA_HOST"].as_str(), rca_env["RCA_PORT"].as_str()), (Some("127.0.0.1"), Some(backends[0]["port"].to_string().as_str())));
    assert_eq!(rca_env["CHAT_AGENT_API_SECRET"].as_str().unwrap().len(), 32);
    assert_eq!(backends[1]["env"]["EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL"], backends[1]["url"]);
    assert_eq!(backends[1]["env"]["EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN"].as_str().unwrap().len(), 32);
    // And a second up refuses while they run
    let (code, again) = sb.wf(&["up"], &rca, &leetcode);
    assert_eq!((code, again["ok"].clone()), (1, json!(false)), "{again}");
    assert!(again["error"].as_str().unwrap().contains("already up"), "{again}");

    // When down runs
    let pids: Vec<u64> = backends.iter().map(|b| b["pid"].as_u64().unwrap()).collect();
    let urls: Vec<String> = backends.iter().map(|b| b["url"].as_str().unwrap().to_string()).collect();
    let (code, down) = sb.wf(&["down"], &rca, &leetcode);
    // Then it names each as stopped, the processes are gone and nothing listens
    assert_eq!(code, 0, "{down}");
    let stopped: Vec<(&str, &str)> = down["stopped"].as_array().unwrap().iter().map(|s| (s["name"].as_str().unwrap(), s["how"].as_str().unwrap())).collect();
    assert_eq!(stopped, [("rca-service", "term"), ("leetcode-backend", "term")]);
    assert!(pids.iter().all(|p| !alive(*p)));
    assert!(urls.iter().all(|u| !up(u)));
    // And a down with nothing running is still ok
    let (code, none) = sb.wf(&["down"], &rca, &leetcode);
    assert_eq!((code, none["stopped"].clone()), (0, json!([])));
}

#[test]
fn given_a_backend_that_dies_when_up_runs_then_it_fails_naming_it_and_stops_the_ones_already_started() {
    // Given an rca-service that serves and a leetcode-backend that exits at once
    let sb = Sandbox::new();
    let (rca, leetcode) = (sb.stub("rca", SERVER), sb.stub("leetcode", DIES));
    // When up runs
    let (code, out) = sb.wf(&["up"], &rca, &leetcode);
    // Then it fails with the backend named and its log's last lines
    assert_eq!((code, out["ok"].clone()), (1, json!(false)), "{out}");
    let error = out["error"].as_str().unwrap();
    assert!(error.contains("leetcode-backend") && error.contains("config missing"), "{error}");
    // And nothing is left running or recorded
    let (_, down) = sb.wf(&["down"], &rca, &leetcode);
    assert_eq!(down["stopped"], json!([]));
}

#[test]
fn given_only_one_backend_named_when_up_runs_then_just_that_one_starts_and_an_unknown_name_is_refused() {
    let sb = Sandbox::new();
    let (rca, leetcode) = (sb.stub("rca", SERVER), sb.stub("leetcode", SERVER));
    // When only the leetcode backend is asked for
    let (code, out) = sb.wf(&["up", "--only", "leetcode-backend"], &rca, &leetcode);
    // Then it is the only one printed
    assert_eq!(code, 0, "{out}");
    assert_eq!(out["backends"].as_array().unwrap().len(), 1);
    assert_eq!(out["backends"][0]["name"], json!("leetcode-backend"));
    sb.wf(&["down"], &rca, &leetcode);
    // And a name that is no backend is refused before anything starts
    let (code, bad) = sb.wf(&["up", "--only", "nope"], &rca, &leetcode);
    assert_eq!((code, bad["ok"].clone()), (1, json!(false)), "{bad}");
}

#[test]
fn given_a_named_binary_that_is_no_file_when_up_runs_then_it_fails_naming_the_variable() {
    let sb = Sandbox::new();
    let leetcode = sb.stub("leetcode", SERVER);
    let (code, out) = sb.wf(&["up"], &sb.root.path().join("missing"), &leetcode);
    assert_eq!(code, 1, "{out}");
    assert!(out["error"].as_str().unwrap().contains("RCA_SERVICE_BIN="), "{out}");
}

#[test]
fn given_the_leetcode_backend_up_when_its_env_is_read_then_every_name_is_one_the_web_export_bakes_and_the_app_reads() {
    // Given the leetcode backend started on its own, as the browser e2e job does
    let sb = Sandbox::new();
    let (rca, leetcode) = (sb.stub("rca", SERVER), sb.stub("leetcode", SERVER));
    let (code, out) = sb.wf(&["up", "--only", "leetcode-backend"], &rca, &leetcode);
    assert_eq!(code, 0, "{out}");
    // When the job reads its EXPO_PUBLIC_ env (what `wf test prepare --web` bakes into the export)
    let env = out["backends"][0]["env"].as_object().unwrap();
    let mut names: Vec<&str> = env.keys().map(String::as_str).collect();
    names.sort();
    // Then they are exactly the backend's base url and token, a loopback url and a token of this run
    assert_eq!(names, ["EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL", "EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN"]);
    assert!(env["EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL"].as_str().unwrap().starts_with("http://127.0.0.1:"));
    assert_eq!(env["EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN"].as_str().unwrap().len(), 32);
    // And the app reads each name
    let config = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../frontend/libraries/app-config/src/adapters/appConfig.ts")).unwrap();
    assert!(names.iter().all(|n| config.contains(n)), "appConfig.ts does not read every name in {names:?}");
    sb.wf(&["down"], &rca, &leetcode);
}

const EXEC: &str = "#!/usr/bin/env python3\nimport json, os, sys, time\nopen('@SEEN@', 'w').write(json.dumps({'key': os.environ.get('OPENCODE_API_KEY', ''), 'bearer': os.environ.get('CHAT_AGENT_API_SECRET', ''), 'args': sys.argv[1:]}))\nprint(json.dumps({'ok': True, 'event': 'attached'}), flush=True)\ntime.sleep(600)\n";
const RCA_SEEN: &str = "#!/usr/bin/env python3\nimport http.server, json, os\nopen('@SEEN@', 'w').write(json.dumps({k: os.environ.get(k) for k in ['RCA_ASK_EXECUTOR', 'STT_URL']}))\nclass H(http.server.BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200)\n        self.end_headers()\n    def log_message(self, *a): pass\nhttp.server.ThreadingHTTPServer(('127.0.0.1', int(os.environ['PORT'])), H).serve_forever()\n";

#[test]
fn given_the_voice_stack_when_up_runs_then_rca_service_is_started_with_its_executor_and_the_stt_sidecar_and_the_key_is_never_printed() {
    // Given stand-ins for every piece and a model key in the environment
    let sb = Sandbox::new();
    let (rca_seen, exec_seen) = (sb.root.path().join("rca.seen"), sb.root.path().join("exec.seen"));
    let baked = |body: &str, seen: &Path| body.replace("@SEEN@", &seen.display().to_string());
    let (rca, leetcode, exec, stt) = (sb.stub("rca", &baked(RCA_SEEN, &rca_seen)), sb.stub("leetcode", SERVER), sb.stub("exec", &baked(EXEC, &exec_seen)), sb.stub("stt.py", SERVER));
    let state = sb.state().display().to_string();
    let run = |args: &[&str], key: Option<&str>| {
        let mut all = vec!["test", "backends"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--dir", &state]);
        let mut opts = RunOpts::default()
            .env("RCA_SERVICE_BIN", &rca.display().to_string())
            .env("LEETCODE_BACKEND_BIN", &leetcode.display().to_string())
            .env("RCA_EXEC_BIN", &exec.display().to_string())
            .env("STT_SERVER", &stt.display().to_string())
            .env("STT_PYTHON", "python3");
        if let Some(k) = key {
            opts = opts.env("OPENCODE_GO_API_KEY", k);
        }
        let r = run_wf(&all, &opts);
        (r.exit_code, last_json(&r), r.stdout.clone())
    };
    // When the executor is asked for without a key
    let (code, out, _) = run(&["up", "--only", "rca-service,rca-exec"], None);
    // Then it fails naming the variable and nothing is left running
    assert_eq!((code, out["ok"].clone()), (1, json!(false)), "{out}");
    assert!(out["error"].as_str().unwrap().contains("OPENCODE_GO_API_KEY"), "{out}");
    // When the stack is started with a key
    let (code, out, stdout) = run(&["up", "--only", "stt,rca-service,rca-exec"], Some("sk-secret-key-123"));
    // Then the three answer, in start order
    assert_eq!(code, 0, "{out}");
    let names: Vec<&str> = out["backends"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["stt", "rca-service", "rca-exec"]);
    let (stt_url, rca_url) = (out["backends"][0]["url"].as_str().unwrap(), out["backends"][1]["url"].as_str().unwrap());
    // And rca-service was started with the speech sidecar's url and the workspace its executor attaches as
    let seen: Value = serde_json::from_str(&std::fs::read_to_string(&rca_seen).unwrap()).unwrap();
    assert_eq!(seen["STT_URL"], json!(format!("{stt_url}/transcribe")));
    assert_eq!(seen["RCA_ASK_EXECUTOR"], json!("e2e"), "{seen}");
    // And the executor attached to that service as that workspace with the service's bearer, and got the provider key in its environment only
    let exec_said: Value = serde_json::from_str(&std::fs::read_to_string(&exec_seen).unwrap()).unwrap();
    assert_eq!((exec_said["key"].as_str(), exec_said["bearer"].as_str()), (Some("sk-secret-key-123"), out["backends"][1]["env"]["CHAT_AGENT_API_SECRET"].as_str()));
    let args: Vec<&str> = exec_said["args"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(args.windows(2).any(|w| w == ["--rca-url", rca_url]) && args.windows(2).any(|w| w == ["--workspace", "e2e"]), "{args:?}");
    // And the app export is pointed at rca-service on loopback
    assert!(out["backends"][1]["env"]["EXPO_PUBLIC_AGENT_BASE_URL"].as_str().unwrap().starts_with("http://127.0.0.1:"));
    // And the key is in neither the printed JSON nor the state file
    assert!(!stdout.contains("sk-secret-key-123"));
    assert!(!std::fs::read_to_string(sb.state().join("backends.json")).unwrap().contains("sk-secret-key-123"));
    run(&["down"], None);
}

#[test]
fn given_a_named_bearer_and_ports_when_up_runs_then_the_leetcode_backend_takes_both_so_a_baked_update_can_reach_it() {
    // Given an EAS Update baked with a fixed bearer and the ports the emulator dials on 10.0.2.2
    let sb = Sandbox::new();
    let (rca, leetcode) = (sb.stub("rca", SERVER), sb.stub("leetcode", SERVER));
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string();
    // When up runs with that bearer and port
    let (code, out) = sb.wf_env(&["up", "--only", "leetcode-backend", "--leetcode-port", &port], &rca, &leetcode, &[("E2E_LEETCODE_BEARER", "e2e-fixed")]);
    // Then the printed env carries the fixed bearer and the url names that port
    assert_eq!(code, 0, "{out}");
    let env = &out["backends"][0]["env"];
    assert_eq!(env["EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN"], json!("e2e-fixed"));
    assert_eq!(env["EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL"], json!(format!("http://127.0.0.1:{port}")));
    sb.wf(&["down"], &rca, &leetcode);
}

#[test]
fn given_a_backend_that_logs_when_down_runs_then_the_last_80_lines_print_in_a_group_with_the_token_masked() {
    // Given a leetcode stand-in that writes 100 lines, one with its own token, then serves /health
    let sb = Sandbox::new();
    let logging = format!("#!/usr/bin/env python3\nimport os\nfor i in range(100):\n    print('line %d' % i, flush=True)\nprint('auth ' + os.environ['VM_GATEWAY_AUTH_SEED'], flush=True)\n{}", SERVER.trim_start_matches("#!/usr/bin/env python3\n"));
    let (rca, leetcode) = (sb.stub("rca", SERVER), sb.stub("leetcode", &logging));
    let secret = "s3cretbearervalue0123456789abcdef";
    let env = [("E2E_LEETCODE_BEARER", secret)];
    let (code, up) = sb.wf_env(&["up"], &rca, &leetcode, &env);
    assert_eq!(code, 0, "{up}");
    // When down runs
    let state = sb.state().display().to_string();
    let r = run_wf(&["test", "backends", "down", "--dir", &state], &RunOpts::default());
    // Then the tail is in a group named after the backend, holds the last lines only and never the token
    let out = r.stdout.clone();
    assert!(out.contains("::group::leetcode-backend"), "{out}");
    assert!(out.contains("line 99") && !out.contains("line 10\n") && out.contains("auth [REDACTED]"), "{out}");
    assert!(!out.contains(secret), "{out}");
    assert!(out.contains("::endgroup::"));
}

/// A stand-in for the chain: it picks its port, says the line the chain says when it listens, and answers the environment descriptor.
const DESKTOP: &str = "#!/usr/bin/env python3\nimport http.server, json, os, sys\nopen('@SEEN@', 'w').write(json.dumps({'argv': sys.argv[1:], 'service': os.environ.get('RCA_SERVICE_BIN')}))\nclass H(http.server.BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200 if self.path == '/.well-known/t3/environment' else 404)\n        self.end_headers()\n        self.wfile.write(b'{}')\n    def log_message(self, *a): pass\nserver = http.server.HTTPServer(('127.0.0.1', 0), H)\nprint(json.dumps({'ok': True, 'event': 'listening', 'addr': '127.0.0.1:%d' % server.server_port, 'mint': 't3-serve t3 pair --state-dir /tmp/x'}), flush=True)\nserver.serve_forever()\n";

#[test]
fn given_the_agent_desktop_when_up_runs_then_it_serves_with_a_scripted_reply_and_its_address_and_mint_command_are_printed() {
    let sb = Sandbox::new();
    let (rca, leetcode) = (sb.stub("rca", SERVER), sb.stub("leetcode", SERVER));
    let seen = sb.root.path().join("desktop.seen");
    let desktop = sb.stub("desktop", &DESKTOP.replace("@SEEN@", &seen.display().to_string()));
    // When the rca service and the desktop are asked for
    let (code, out) = sb.wf_env(&["up", "--only", "rca-service,agent-desktop"], &rca, &leetcode, &[("AGENT_DESKTOP_BIN", &desktop.display().to_string())]);
    // Then the desktop is printed with the address it chose, the command that mints a pairing link and what its agent answers
    assert_eq!(code, 0, "{out}");
    let entry = &out["backends"][1];
    assert_eq!((entry["name"].clone(), entry["mint"].clone(), entry["reply"].clone()), (json!("agent-desktop"), json!("t3-serve t3 pair --state-dir /tmp/x"), json!("Hello from the scripted agent")), "{out}");
    let url = entry["url"].as_str().unwrap().to_string();
    assert!(up(&url), "{out}");
    // And it was told to answer with that text, to stay with no stdin, and to use the rca service this run already has
    let told: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();
    assert_eq!(told, json!({"argv": ["--claude-says", "Hello from the scripted agent", "--stay"], "service": rca.display().to_string()}));
    // And down stops it with the rest
    let pid = entry["pid"].as_u64().unwrap();
    let (code, down) = sb.wf(&["down"], &rca, &leetcode);
    assert_eq!(code, 0, "{down}");
    assert!(!alive(pid) && !up(&url), "{down}");
}

/// The build engine's run: it says which targets it was asked for, and leaves a server where the leetcode backend's target does.
const ENGINE: &str = r#"import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
const { targets, results } = JSON.parse(readFileSync(process.argv[2], 'utf8'));
writeFileSync('built.json', JSON.stringify(targets));
const passed = !process.env.STUB_BUILD_FAILS;
if (passed) {
  mkdirSync('.agents/tmp/native-bins', { recursive: true });
  writeFileSync('.agents/tmp/native-bins/leetcode-backend-rs', readFileSync('server.py'), { mode: 0o755 });
}
writeFileSync(results, JSON.stringify(targets.map((id: string) => ({ id, outcome: 'ran', passed, ms: 1 }))));
process.exit(passed ? 0 : 1);
"#;

#[test]
fn given_a_backend_no_variable_names_when_up_runs_then_its_target_is_built_and_started_and_a_failed_build_starts_nothing() {
    // Given a repository whose build engine makes the leetcode backend, and a prebuilt rca-service
    let sb = Sandbox::new();
    let repo = sb.root.path().join("repo");
    std::fs::create_dir_all(repo.join("tooling/build-engine")).unwrap();
    std::fs::write(repo.join("tooling/build-engine/run.ts"), ENGINE).unwrap();
    std::fs::write(repo.join("server.py"), SERVER).unwrap();
    std::fs::write(repo.join("pnpm-workspace.yaml"), "packages: []\n").unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
    let rca = sb.stub("rca", SERVER);
    let state = sb.state().display().to_string();
    let run = |args: &[&str], env: &[(&str, &str)]| {
        let mut all = vec!["test", "backends"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--dir", &state]);
        let opts = env.iter().fold(RunOpts::default().cwd(&repo).env("RCA_SERVICE_BIN", &rca.display().to_string()), |opts, (k, v)| opts.env(k, v));
        let r = run_wf(&all, &opts);
        (r.exit_code, last_json(&r))
    };

    // When both are started, and once more with a build that fails
    let (code, out) = run(&["up"], &[]);
    let (stopped, _) = run(&["down"], &[]);
    let (failed, why) = run(&["up"], &[("STUB_BUILD_FAILS", "1")]);

    // Then only the one no variable names was built, and it answers; the failure names the target and leaves nothing running
    assert_eq!((code, out["ok"].clone()), (0, json!(true)), "{out}");
    assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(repo.join("built.json")).unwrap()).unwrap(), json!(["crate-leetcode-backend-rs:build-native"]));
    assert!(out["backends"][1]["bin"].as_str().unwrap().ends_with(".agents/tmp/native-bins/leetcode-backend-rs"), "{out}");
    assert_eq!((stopped, failed), (0, 1), "{why}");
    assert!(why["error"].as_str().unwrap().contains("crate-leetcode-backend-rs:build-native failed") && why["backends"].is_null(), "{why}");
}

/// A service stand-in that sends one use case span, with a database call in it, to the receiver it was given, and then answers /health.
const TRACED: &str = r##"#!/usr/bin/env python3
import http.server, json, os, urllib.request
def span(name, sid, start, end, parent=None, **attrs):
    s = dict(traceId='a' * 32, spanId=sid * 16, name=name, startTimeUnixNano=str(start), endTimeUnixNano=str(end), kind=2, attributes=[dict(key=k.replace('_', '.'), value=dict(stringValue=v)) for k, v in attrs.items()])
    return dict(s, parentSpanId=parent * 16) if parent else s
spans = [span('app.list_turns', '1', 0, 30_000_000, app_outcome='error'), span('db.rca.select', '2', 0, 10_000_000, parent='1'), span('ui.lcp', '3', 0, 900_000_000, screen='leetcode/library')]
body = dict(resourceSpans=[dict(resource=dict(attributes=[dict(key='service.name', value=dict(stringValue='rca')), dict(key='platform', value=dict(stringValue='web'))]), scopeSpans=[dict(spans=spans)])])
urllib.request.urlopen(urllib.request.Request(os.environ['WF_PERFORMANCE_ENDPOINT'] + '/v1/traces', json.dumps(body).encode(), {'Content-Type': 'application/json'})).read()
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.end_headers()
    def log_message(self, *a):
        pass
http.server.HTTPServer(('127.0.0.1', int(os.environ['PORT'])), H).serve_forever()
"##;

#[test]
fn given_the_span_receiver_started_with_a_service_when_the_spans_are_counted_then_the_ci_database_holds_the_use_case_and_the_screen() {
    // Given the receiver and a service that sends its spans to it
    let sb = Sandbox::new();
    let (rca, leetcode) = (sb.stub("rca", TRACED), sb.stub("leetcode", SERVER));
    let (code, out) = sb.wf(&["up", "--only", "traces,rca-service"], &rca, &leetcode);
    assert_eq!(code, 0, "{out}");
    let traces = &out["backends"][0];
    assert_eq!((traces["name"].as_str(), traces["env"]["EXPO_PUBLIC_TRACE_LOOPBACK_URL"].as_str()), (Some("traces"), traces["url"].as_str()), "{out}");
    let (_, down) = sb.wf(&["down"], &rca, &leetcode);
    assert!(down["stopped"].as_array().unwrap().iter().all(|s| s["how"] == "term"), "{down}");

    // When the job counts what the receiver kept
    let rows = sb.root.path().join("rows.sqlite").display().to_string();
    let counted = last_json(&run_wf(&["ci", "db", "traces", traces["db"].as_str().unwrap(), "--db-file", &rows], &RunOpts::default()));
    // Then it holds the failed call with its database call and own time, and the screen's timing
    assert_eq!((counted["ok"].clone(), counted["recorded"].clone(), counted["useCases"].clone(), counted["screens"].clone()), (json!(true), json!(true), json!(1), json!(1)), "{counted}");
    let report = last_json(&run_wf(&["ci", "db", "report", "--db-file", &rows], &RunOpts::default()));
    let used = &report["traces"]["useCases"][0];
    assert_eq!((used["service"].as_str(), used["useCase"].as_str(), used["calls"].as_i64(), used["failed"].as_i64()), (Some("rca"), Some("list_turns"), Some(1), Some(1)), "{report}");
    assert_eq!((used["io"].clone(), used["ownMs"].as_f64(), used["totalMs"].as_f64()), (json!([{ "kind": "database", "calls": 1 }]), Some(20.0), Some(30.0)), "{used}");
    let screen = &report["traces"]["screens"][0];
    assert_eq!((screen["platform"].as_str(), screen["screen"].as_str(), screen["lcp"]["p50Ms"].as_f64(), screen["fcp"].clone()), (Some("web"), Some("leetcode/library"), Some(900.0), Value::Null), "{screen}");
}
