#[path = "infrastructure/launch_agent.rs"]
mod launch_agent;
#[path = "infrastructure/processes.rs"]
mod processes;
#[path = "infrastructure/traffic.rs"]
pub mod traffic;

use serde_json::{json, Value};
use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;
use wf_kit::args::{parse_spec, Spec};

pub struct LocalService {
    binary: &'static str,
    command: &'static str,
    launch_label: &'static str,
}

impl LocalService {
    pub const T3: Self = Self {
        binary: "t3-serve",
        command: "wf t3",
        launch_label: "dev.mla.rca-local.t3",
    };
    pub const ORCA: Self = Self {
        binary: "orca-serve",
        command: "wf orca-serve",
        launch_label: "dev.mla.rca-local.orca",
    };
    pub const CONDUCTOR: Self = Self {
        binary: "conductor-serve",
        command: "wf conductor-serve",
        launch_label: "dev.mla.rca-local.conductor",
    };
    pub const RCA_EXEC: Self = Self {
        binary: "rca-exec",
        command: "wf exec",
        launch_label: "dev.mla.rca-local.executor",
    };
    pub const RCA_SERVICE: Self = Self {
        binary: "rca-service",
        command: "wf rca service",
        launch_label: "dev.mla.rca-local.service",
    };

    pub fn control(&self, verb: &str, args: &[String]) -> Option<i32> {
        let parsed = parse_spec(
            args,
            &Spec {
                values: &["pid"],
                ..Spec::NONE
            },
        )?;
        let next = format!("{} status", self.command);
        let schema = format!("{}-{verb}/1", self.binary);
        let pid = match parsed.val("pid").map(str::parse::<i32>).transpose() {
            Ok(pid) if pid.is_none_or(|pid| pid > 0) => pid,
            _ => {
                println!(
                    "{}",
                    json!({"schema": schema, "ok": false, "error": "--pid needs a positive process ID", "next": next})
                );
                return Some(2);
            }
        };
        Some(self.control_for(verb, pid, &next))
    }

    pub fn control_for(&self, verb: &str, pid: Option<i32>, next: &str) -> i32 {
        let schema = format!("{}-{verb}/1", self.binary);
        let report = if verb == "status" {
            self.inspect(pid).map(|body| (body, true))
        } else {
            self.shutdown(pid)
        };
        let (body, code) = match report {
            Ok((body, clean)) => (body, i32::from(!clean)),
            Err(error) => (json!({"ok": false, "error": error.to_string()}), 1),
        };
        let mut body = body;
        body["schema"] = json!(schema);
        body["next"] = json!(next);
        println!("{body}");
        code
    }

    pub fn inspect(&self, pid: Option<i32>) -> io::Result<Value> {
        let active = processes::scan(self.binary, pid)?;
        let agent = launch_agent::find(self.launch_label, pid)?;
        Ok(json!({
            "ok": true, "active": !active.is_empty(), "instances": processes::describe(&active),
            "launchAgent": agent.as_ref().map(launch_agent::Agent::describe)
        }))
    }

    fn shutdown(&self, pid: Option<i32>) -> io::Result<(Value, bool)> {
        let scan = || processes::scan(self.binary, pid);
        let before = scan()?;
        let agent = launch_agent::find(self.launch_label, pid)?;
        let mut errors = Vec::new();
        let mut unloaded = None;
        if let Some(agent) = &agent {
            match agent.unload() {
                Ok(()) => unloaded = Some(self.launch_label),
                Err(error) => {
                    errors.push(json!({"label": self.launch_label, "error": error.to_string()}))
                }
            }
        }
        for process in &before {
            if agent.as_ref().and_then(|agent| agent.pid) != Some(process.pid)
                && scan()?.contains(process)
            {
                if let Err(error) = process.terminate() {
                    errors.push(json!({"pid": process.pid, "error": error.to_string()}));
                }
            }
        }
        if !before.is_empty() {
            let _ = waits::wait_until("server shutdown", Duration::from_secs(15), || {
                let current = scan().ok()?;
                before
                    .iter()
                    .all(|process| !current.contains(process))
                    .then_some(())
            });
        }
        let remaining = scan()?;
        let remaining_agent =
            launch_agent::find(self.launch_label, if agent.is_some() { None } else { pid })?;
        let stopped: Vec<_> = before
            .iter()
            .filter(|process| !remaining.contains(process))
            .map(|process| process.pid)
            .collect();
        let ok = remaining.is_empty() && remaining_agent.is_none() && errors.is_empty();
        Ok((
            json!({
                "ok": ok, "stopped": stopped, "remaining": processes::describe(&remaining), "errors": errors,
                "unloadedLaunchAgent": unloaded, "remainingLaunchAgent": remaining_agent.as_ref().map(launch_agent::Agent::describe)
            }),
            ok,
        ))
    }
}

pub fn stop_on_signal(flag: &Arc<AtomicBool>) -> io::Result<()> {
    for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        signal_hook::flag::register(signal, Arc::clone(flag))?;
    }
    Ok(())
}
