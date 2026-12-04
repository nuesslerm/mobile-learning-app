//! `wf mimic proxy replay`: a cassette set answers an unmodified client on a loopback address. The verb opens no connection of
//! its own, and a request the recording lacks fails the run.
use super::proxy_record_verb::masks;
use super::proxy_session_verb::DeviceSession;
use super::proxy_verb::{capture_listen, serve_until};
use super::{fail, load_config, set_ref, Done};
use crate::adapters::conn;
use crate::adapters::replay_server::{Explicit, ReplayServer};
use crate::adapters::tls::Authority;
use mimic_proxy_core::domain::host_policy::{gaps, HostPolicy};
use mimic_proxy_core::application::record::policy_for;
use mimic_proxy_core::application::replay::Replayer;
use mimic_proxy_core::domain::matching::Tolerance;
use mimic_proxy_core::domain::sanitize::Policy;
use serde_json::{json, Value};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use wf_kit::args::Parsed;

const NEXT: &str = "wf mimic proxy replay <set> --listen 127.0.0.1:<port>";
const SETTLE_MS: u64 = 300;
const MAX_REPORTED: usize = 20;

/// `$WF_TEST_OUTPUT_DIR/<suite>/report.json`: the run as the harness record the CI bundle collects.
fn write_report(suite: &str, set: &str, summary: &Value, mismatches: &[Value], started: i64) -> Result<PathBuf, String> {
    let base = std::env::var_os("WF_TEST_OUTPUT_DIR").filter(|d| !d.is_empty()).ok_or("--suite needs WF_TEST_OUTPUT_DIR")?;
    let dir = PathBuf::from(base).join(suite);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (finished, ok) = (wf_kit::time::now_ms(), mismatches.is_empty());
    let verdict = if ok { "pass" } else { "fail" };
    let mut cases = vec![json!({"name": format!("{set}::replay"), "verdict": verdict, "ms": (finished - started).max(0), "message": Value::Null})];
    cases.extend(mismatches.iter().map(|m| json!({"name": format!("{set}::{}", m["what"].as_str().unwrap_or("request")), "verdict": "fail", "ms": 0, "message": m["reason"]})));
    let report = json!({
        "schema": 1, "verdict": verdict, "ok": ok, "exitCode": i32::from(!ok), "message": Value::Null, "expectedCases": cases.len(), "script": suite,
        "platform": "integration", "sha": Value::Null, "startedMs": started, "finishedMs": finished, "started": wf_kit::time::iso(started),
        "finished": wf_kit::time::iso(finished), "durationS": ((finished - started).max(0) as f64 / 100.0).round() / 10.0, "recordDir": dir.display().to_string(),
        "cases": cases, "summary": summary, "mismatches": mismatches, "warnings": [],
    });
    let path = dir.join("report.json");
    std::fs::write(&path, serde_json::to_string_pretty(&report).expect("prints") + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

pub fn replay_verb(p: &Parsed) -> Done {
    DeviceSession::validate(p)?;
    let set = set_ref(&p.positional[0]);
    let content = set.read()?;
    let (listen, client_ip) = capture_listen(p)?;
    let number = |name: &str| p.val(name).map(|v| v.parse::<u64>().map_err(|_| fail(format!("--{name} is not a number"), "wf mimic proxy replay --help"))).transpose();
    let (duration, settle) = (number("duration")?.filter(|d| *d > 0), number("settle-ms")?.unwrap_or(SETTLE_MS));
    let policy = policy_for(&content.rules, Policy::default());
    let toml = set.dir.join("mimic.toml");
    let (ignore_keys, rebase_time) = if toml.is_file() {
        let config = load_config(&toml)?;
        (config.replay_ignore_keys, config.replay_rebase_time)
    } else {
        (Vec::new(), Vec::new())
    };
    let tolerance = Tolerance { ignore_keys, machine: masks(p)? };
    let mut replayer = Replayer::new(&content, &policy.secret_keys, tolerance, settle).map_err(|e| fail(e, format!("fix {}", set.dir.join("rules.json").display())))?;
    let started = wf_kit::time::now_ms();
    replayer.rebase_reply_time(rebase_time, content.cassette.header.provenance.recorded_at.as_deref(), started)
        .map_err(|e| fail(e, "check the cassette provenance before setting [proxy.replay] rebase_time"))?;
    if let Some(raw) = p.val("reply-path") {
        let invalid = || fail(
            "--reply-path expects fixture-path=absolute-path or fixture-path=http://127.0.0.1:port pairs",
            "wf mimic proxy replay --help",
        );
        let paths = raw.split(',').map(|pair| {
            let (fixture, local) = pair.split_once('=').ok_or_else(invalid)?;
            let absolute_path = Path::new(local).is_absolute() && local != "/";
            let loopback_origin = local.strip_prefix("http://")
                .and_then(|authority| authority.parse::<SocketAddrV4>().ok())
                .is_some_and(|address| *address.ip() == Ipv4Addr::LOCALHOST && address.port() != 0);
            if !fixture.starts_with("/fixture/") || !(absolute_path || loopback_origin) {
                return Err(invalid());
            }
            Ok((fixture.to_owned(), local.to_owned()))
        }).collect::<Result<Vec<_>, _>>()?;
        replayer.bind_reply_paths(paths);
    }
    let replayer = Arc::new(Mutex::new(replayer));
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        let _ = signal_hook::flag::register(signal, stop.clone());
    }
    let explicit = match p.val("allow-host") {
        None => None,
        Some(hosts) => {
            let Some(ca_out) = p.val("ca-out") else {
                return Err(fail("--allow-host needs --ca-out <file>: where the test CA's certificate is written for the client to trust", "wf mimic proxy replay <set> --allow-host <host[:port]>,... --ca-out <file>"));
            };
            let authority = Authority::new().map_err(|e| fail(format!("the test CA could not be made: {e}"), NEXT))?;
            std::fs::write(ca_out, authority.certificate_pem()).map_err(|e| fail(format!("{ca_out}: {e}"), "name a writable --ca-out file"))?;
            let policy = HostPolicy { approved: hosts.split(',').filter(|h| !h.is_empty()).map(String::from).collect(), refuse_unapproved: true };
            Some(Arc::new(Explicit { client_ip, policy, authority, seen: Mutex::default() }))
        }
    };
    let server = ReplayServer::listen(listen, replayer.clone(), stop.clone(), explicit.clone()).map_err(|e| fail(format!("the replay did not listen on {listen}: {e}"), NEXT))?;
    let bound = server.addr();
    let mut session = match &explicit {
        Some(config) => DeviceSession::start(p, bound, &config.authority)?,
        None => None,
    };
    let enrollment = explicit.as_ref().map(|e| e.authority.enrollment(bound));
    if let Some(ready) = p.val("ready") {
        let mut note = json!({"listen": bound.to_string(), "set": set.dir.display().to_string()});
        if let Some(enrollment) = &enrollment {
            note["enrollment"] = enrollment.clone();
        }
        if let Some(session) = &session {
            note["device_session"] = session.evidence();
        }
        std::fs::write(ready, format!("{note}\n")).map_err(|e| fail(format!("{ready}: {e}"), "name a writable --ready file"))?;
    }
    eprintln!("mimic proxy replay: listening on {bound}, answering from {}", set.dir.display());
    if let Some(enrollment) = &enrollment {
        eprintln!("mimic proxy replay: enrollment {enrollment}");
    }
    let fail_fast = p.flag("fail-fast");
    serve_until(&stop, duration, &|| {
        if fail_fast && !replayer.lock().unwrap_or_else(|e| e.into_inner()).mismatches().is_empty() {
            stop.store(true, Ordering::SeqCst);
        }
        server.live()
    });
    if let Some(session) = &mut session {
        session.finish()?;
    }
    drop(server);
    let replayer = replayer.lock().unwrap_or_else(|e| e.into_inner());
    let summary = replayer.summary();
    let mismatches: Vec<Value> = replayer.mismatches().iter().map(|m| serde_json::to_value(m).expect("a mismatch serialises")).collect();
    let ok = mismatches.is_empty();
    let report = match p.val("suite") {
        Some(suite) => Some(write_report(suite, &set.name, &summary, &mismatches, started).map_err(|e| fail(e, "set WF_TEST_OUTPUT_DIR to a writable directory"))?),
        None => None,
    };
    let next = match mismatches.first() {
        None => "nothing to do".to_string(),
        Some(first) => format!("read mismatches[0] ({}): record the journey again with wf mimic proxy record, or fix the client", first["what"].as_str().unwrap_or("request")),
    };
    let uncovered = explicit.map_or_else(|| json!({}), |e| json!(gaps(&e.policy, &e.seen.lock().unwrap_or_else(|e| e.into_inner()))));
    let mut out = json!({
        "ok": ok, "set": set.name, "kind": content.cassette.header.provenance.kind, "listen": bound.to_string(), "upstream_connections": conn::dials(), "gaps": uncovered,
        "http": summary["http"], "ws": summary["ws"], "mismatch_count": mismatches.len(), "mismatches": mismatches.iter().take(MAX_REPORTED).collect::<Vec<_>>(),
        "unused": summary["unused"], "evidence": {"report": report.map(|r| r.display().to_string())}, "warnings": [], "next": next,
    });
    if let Some(enrollment) = enrollment {
        out["enrollment"] = enrollment;
    }
    if let Some(session) = session {
        out["device_session"] = session.evidence();
        out["device_session"]["restored"] = json!(true);
    }
    Ok((out, i32::from(!ok)))
}
