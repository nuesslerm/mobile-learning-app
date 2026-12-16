use serde_json::{json, Value};
use std::io;
use std::process::Command;

pub(super) struct Agent {
    label: &'static str,
    pub pid: Option<i32>,
}

impl Agent {
    pub(super) fn describe(&self) -> Value {
        json!({"label": self.label, "pid": self.pid})
    }

    pub(super) fn unload(&self) -> io::Result<()> {
        let uid = super::processes::uid();
        for domain in ["gui", "user"] {
            let target = format!("{domain}/{uid}/{}", self.label);
            waits::output(Command::new("/bin/launchctl")
                .args(["bootout", &target]), std::time::Duration::from_secs(600))?;
            if find(self.label, None)?.is_none() {
                return Ok(());
            }
        }
        Err(io::Error::other("Could not unload the launch agent"))
    }
}

pub(super) fn find(label: &'static str, only: Option<i32>) -> io::Result<Option<Agent>> {
    if !cfg!(target_os = "macos") {
        return Ok(None);
    }
    let output = waits::output(Command::new("/bin/launchctl").arg("list"), std::time::Duration::from_secs(600))?;
    if !output.status.success() {
        return Err(io::Error::other("Could not list macOS launch agents"));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            let mut columns = line.split_whitespace();
            let pid = columns.next()?.parse().ok();
            columns.next()?;
            (columns.next()? == label && (only.is_none() || only == pid))
                .then_some(Agent { label, pid })
        }))
}
