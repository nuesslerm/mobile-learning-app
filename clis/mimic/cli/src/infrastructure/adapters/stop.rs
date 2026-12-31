use super::status::{processes, services, Job};
use crate::infrastructure::child_env::command;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

const GRACE: Duration = Duration::from_secs(30);

fn proxy(job: &Job<'_>, uid: u32, pid: Option<u32>) -> bool {
    job.uid == uid
        && pid.is_none_or(|pid| job.pid == pid)
        && matches!(
            job.kind,
            "proxy gateway" | "proxy record" | "proxy replay" | "proxy observer"
        )
}

fn same_process(job: &Job<'_>, snapshot: &str) -> bool {
    snapshot.lines().filter_map(Job::parse).any(|current| {
        current.pid == job.pid
            && current.uid == job.uid
            && current.started == job.started
            && current.kind == job.kind
    })
}

fn terminate(job: &Job<'_>) -> Result<(), &'static str> {
    if !same_process(job, &processes()?) {
        return Ok(());
    }
    let result = waits::output(command("/bin/kill")
        .args(["-TERM", &job.pid.to_string()]), waits::TOOL_DEADLINE)
        .map_err(|_| "Could not send SIGTERM")?;
    if result.status.success() || !same_process(job, &processes()?) {
        Ok(())
    } else {
        Err("Could not send SIGTERM")
    }
}

fn unload(uid: u32, label: &str) -> Result<(), &'static str> {
    for domain in ["gui", "user"] {
        let target = format!("{domain}/{uid}/{label}");
        let _ = waits::output(command("/bin/launchctl")
            .args(["bootout", &target]), waits::TOOL_DEADLINE);
        if !services()?.contains_key(label) {
            return Ok(());
        }
    }
    Err("Could not unload the launch agent")
}

fn selected_services(pid: Option<u32>) -> Result<BTreeMap<String, Option<u32>>, &'static str> {
    let mut agents = services()?;
    agents.retain(|_, current| pid.is_none() || *current == pid);
    Ok(agents)
}

fn describe(job: &Job<'_>) -> Value {
    json!({"pid": job.pid, "job": job.kind})
}

pub(crate) fn stop(pid: Option<u32>) -> Result<(Value, i32), &'static str> {
    let id = waits::output(command("/usr/bin/id")
        .arg("-u"), waits::TOOL_DEADLINE)
        .map_err(|_| "Could not identify the current account")?;
    let uid = std::str::from_utf8(&id.stdout)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|_| id.status.success())
        .ok_or("Could not identify the current account")?;
    let snapshot = processes()?;
    let jobs: Vec<_> = snapshot
        .lines()
        .filter_map(Job::parse)
        .filter(|job| proxy(job, uid, pid))
        .collect();
    let agents = selected_services(pid)?;
    let services_by_pid: BTreeMap<_, _> = agents
        .iter()
        .filter_map(|(label, pid)| Some(((*pid)?, label)))
        .collect();
    let mut errors = Vec::new();
    let mut unloaded = Vec::new();

    for gateways in [true, false] {
        let phase: Vec<_> = jobs
            .iter()
            .filter(|job| (job.kind == "proxy gateway") == gateways)
            .collect();
        for (label, pid) in &agents {
            let gateway = jobs.iter().find(|job| Some(job.pid) == *pid).map_or_else(
                || label.contains("gateway"),
                |job| job.kind == "proxy gateway",
            );
            if gateway == gateways {
                match unload(uid, label) {
                    Ok(()) => unloaded.push(label),
                    Err(error) => errors.push(json!({"service": label, "error": error})),
                }
            }
        }
        for job in &phase {
            if !services_by_pid.contains_key(&job.pid) {
                if let Err(error) = terminate(job) {
                    errors.push(json!({"pid": job.pid, "job": job.kind, "error": error}));
                }
            }
        }
        if !phase.is_empty() {
            let _ = waits::wait_until("Mimic proxy exit", GRACE, || {
                let snapshot = processes().ok()?;
                phase
                    .iter()
                    .all(|job| !same_process(job, &snapshot))
                    .then_some(())
            });
        }
    }

    let final_snapshot = processes()?;
    let remaining: Vec<_> = final_snapshot
        .lines()
        .filter_map(Job::parse)
        .filter(|job| proxy(job, uid, pid))
        .map(|job| describe(&job))
        .collect();
    let remaining_agents: Vec<_> = selected_services(pid)?.into_keys().collect();
    let stopped: Vec<_> = jobs
        .iter()
        .filter(|job| !same_process(job, &final_snapshot))
        .map(describe)
        .collect();
    let ok = remaining.is_empty() && remaining_agents.is_empty() && errors.is_empty();
    Ok((
        json!({
            "ok": ok, "stopped": stopped, "unloadedServices": unloaded,
            "remaining": remaining, "remainingServices": remaining_agents, "errors": errors,
            "warnings": if ok { vec![] } else { vec!["Some shutdown operations failed or jobs are still running. Check status and the jobs' logs."] },
            "next": "wf mimic status",
        }),
        i32::from(!ok),
    ))
}
