use serde_json::{json, Value};
use std::io;
use std::path::Path;
use std::process::Command;

#[derive(PartialEq, Eq)]
pub(super) struct Instance {
    pub pid: i32,
    start: String,
}

impl Instance {
    pub(super) fn terminate(&self) -> io::Result<()> {
        // SAFETY: the PID is positive and the caller has verified its executable and start time.
        if unsafe { libc::kill(self.pid, libc::SIGTERM) } == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(())
        } else {
            Err(error)
        }
    }
}

fn binary_matches(path: &str, binary: &str) -> bool {
    let Some(name) = Path::new(path).file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if name == binary {
        return true;
    }
    // wf-lazy runs an immutable copy named <binary>-<bytes>-<timestamp>.
    name.strip_prefix(binary)
        .and_then(|suffix| suffix.strip_prefix('-'))
        .and_then(|suffix| suffix.split_once('-'))
        .is_some_and(|(len, stamp)| len.parse::<u64>().is_ok() && stamp.parse::<u128>().is_ok())
}

fn serving<'a>(binary: &str, args: impl Iterator<Item = &'a str>) -> bool {
    let mut args = args.peekable();
    if binary == "rca-service" {
        return args.next().is_none();
    }
    let prefix = match binary {
        "t3-serve" => "t3",
        "rca-exec" => "exec",
        _ => binary,
    };
    if args.peek() == Some(&prefix) {
        args.next();
    } else if binary == "t3-serve" {
        return false;
    }
    args.next() == Some("serve")
        && !args.any(|arg| matches!(arg, "--healthcheck" | "--help" | "-h"))
}

pub(super) fn scan(binary: &str, pid: Option<i32>) -> io::Result<Vec<Instance>> {
    let mut rows = scan_host(binary, uid(), pid)?;
    rows.sort_by_key(|row| row.pid);
    Ok(rows)
}

pub(super) fn uid() -> u32 {
    // SAFETY: geteuid has no arguments or preconditions.
    unsafe { libc::geteuid() }
}

#[cfg(target_os = "linux")]
fn scan_host(binary: &str, uid: u32, pid: Option<i32>) -> io::Result<Vec<Instance>> {
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    use std::path::PathBuf;
    let paths = match pid {
        Some(pid) => vec![PathBuf::from(format!("/proc/{pid}"))],
        None => fs::read_dir("/proc")?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect(),
    };
    Ok(paths
        .into_iter()
        .filter_map(|path| {
            let pid = path
                .file_name()?
                .to_str()?
                .parse::<i32>()
                .ok()
                .filter(|pid| *pid > 0)?;
            if path.metadata().ok()?.uid() != uid {
                return None;
            }
            let executable = path.join("exe").read_link().ok()?;
            let executable = executable.to_str()?;
            if !binary_matches(executable.trim_end_matches(" (deleted)"), binary) {
                return None;
            }
            let cmdline = fs::read(path.join("cmdline")).ok()?;
            let args = std::str::from_utf8(&cmdline)
                .ok()?
                .strip_suffix('\0')?
                .split('\0')
                .skip(1);
            if !serving(binary, args) {
                return None;
            }
            let stat = fs::read_to_string(path.join("stat")).ok()?;
            let (_, fields) = stat.rsplit_once(") ")?;
            let start = fields.split_whitespace().nth(19)?.into();
            Some(Instance { pid, start })
        })
        .collect())
}

#[cfg(not(target_os = "linux"))]
fn scan_host(binary: &str, uid: u32, only: Option<i32>) -> io::Result<Vec<Instance>> {
    let out = waits::output(Command::new("/bin/ps")
        .args(["-axww", "-o", "pid=,uid=,lstart=,ucomm=,command="])
        .env("LC_ALL", "C"), waits::TOOL_DEADLINE)?;
    if !out.status.success() {
        return Err(io::Error::other("Could not read the process table"));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|row| {
            let (pid, rest) = word(row)?;
            let pid = pid
                .parse::<i32>()
                .ok()
                .filter(|pid| *pid > 0 && only.is_none_or(|only| only == *pid))?;
            let (owner, start) = word(rest)?;
            if owner.parse::<u32>().ok()? != uid {
                return None;
            }
            let mut rest = start;
            for _ in 0..5 {
                (_, rest) = word(rest)?;
            }
            let start = start[..start.len() - rest.len()].trim_end().into();
            let (comm, command) = word(rest)?;
            if !comm.starts_with(binary) {
                return None;
            }
            let matched = command
                .match_indices(' ')
                .map(|(index, _)| index)
                .chain(std::iter::once(command.len()))
                .any(|index| {
                    binary_matches(&command[..index], binary)
                        && serving(binary, command[index..].split_whitespace())
                });
            matched.then_some(Instance { pid, start })
        })
        .collect())
}

#[cfg(not(target_os = "linux"))]
fn word(line: &str) -> Option<(&str, &str)> {
    line.trim_start()
        .split_once(char::is_whitespace)
        .map(|(word, rest)| (word, rest.trim_start()))
}

pub(super) fn describe(instances: &[Instance]) -> Vec<Value> {
    if instances.is_empty() {
        return Vec::new();
    }
    let ids = instances
        .iter()
        .map(|instance| instance.pid.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let out = waits::output(Command::new("lsof")
        .args(["-nP", "-a", "-p", &ids, "-iTCP", "-sTCP:LISTEN", "-Fpn"]), waits::TOOL_DEADLINE)
        .ok();
    let listeners = out
        .as_ref()
        .filter(|out| {
            out.status.success() || (out.status.code() == Some(1) && out.stderr.is_empty())
        })
        .map(|out| String::from_utf8_lossy(&out.stdout));
    instances
        .iter()
        .map(|instance| {
            let prefix = format!("p{}", instance.pid);
            let addresses = listeners.as_ref().map(|output| {
                output
                    .lines()
                    .skip_while(|line| *line != prefix)
                    .skip(1)
                    .take_while(|line| !line.starts_with('p'))
                    .filter_map(|line| line.strip_prefix('n'))
                    .collect::<Vec<_>>()
            });
            json!({"pid": instance.pid, "listeners": addresses})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{binary_matches, serving};

    #[test]
    fn recognizes_the_packaged_and_lazy_executables() {
        // Given a packaged executable, a lazy copy and a similarly named helper
        let packaged = "/usr/local/bin/conductor-serve";
        let lazy = "/workspace with spaces/target/lazy/conductor-serve-123-456";
        let helper = "/usr/local/bin/conductor-serve-helper";

        // When the process executable is compared with the mapper binary name
        // Then only the packaged executable and its lazy copy match
        assert!(binary_matches(packaged, "conductor-serve"));
        assert!(binary_matches(lazy, "conductor-serve"));
        assert!(!binary_matches(helper, "conductor-serve"));
    }

    #[test]
    fn finds_serving_commands_and_excludes_healthchecks_and_other_verbs() {
        // Given the mapper's direct and wf command lines
        for (binary, line, expected) in [
            ("t3-serve", "t3 serve --port 0", true),
            ("rca-exec", "exec serve --reconnect", true),
            ("rca-exec", "serve --rca-url http://127.0.0.1:9881", true),
            ("rca-service", "", true),
            ("rca-service", "--healthcheck", false),
            ("t3-serve", "t3 serve --healthcheck", false),
            ("orca-serve", "orca-serve serve --port 0", true),
            ("orca-serve", "serve --healthcheck", false),
            ("conductor-serve", "serve --listen 127.0.0.1:0", true),
            (
                "conductor-serve",
                "inspect-cassette --interactions serve",
                false,
            ),
        ] {
            // When the arguments are inspected, only long-running serve commands match
            assert_eq!(serving(binary, line.split_whitespace()), expected, "{line}");
        }
    }
}
