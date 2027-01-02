use crate::domain::ports::{HostProbe, HostReading};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Reads the processes whose command contains `needle` with `ps`; on macOS that sees a simulator's app process from the host.
/// CPU is the change in CPU time between two reads over the wall time between them, since `ps %cpu` is a decayed average.
pub struct PsProbe {
    needle: String,
    last: Mutex<Option<(Instant, f64)>>,
}

impl PsProbe {
    pub fn new(needle: &str) -> Self {
        Self { needle: needle.to_string(), last: Mutex::new(None) }
    }
}

/// `1:02.34` or `1:02:03.45` as seconds.
fn seconds(cputime: &str) -> Option<f64> {
    cputime.split(':').try_fold(0.0, |total, part| part.parse::<f64>().ok().map(|v| total * 60.0 + v))
}

/// Total CPU seconds and resident MB of the matching lines of `ps -A -o rss=,cputime=,command=`.
pub fn totals_of(ps_output: &str, needle: &str) -> Option<(f64, f64)> {
    let rows: Vec<(f64, f64)> = ps_output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let rss_kb: f64 = fields.next()?.parse().ok()?;
            let cpu_seconds = seconds(fields.next()?)?;
            let command = line.split_whitespace().skip(2).collect::<Vec<_>>().join(" ");
            command.contains(needle).then_some((cpu_seconds, rss_kb / 1024.0))
        })
        .collect();
    (!rows.is_empty()).then(|| (rows.iter().map(|r| r.0).sum(), rows.iter().map(|r| r.1).sum()))
}

impl HostProbe for PsProbe {
    fn read(&self) -> Option<HostReading> {
        let output = waits::output(Command::new("ps").args(["-A", "-o", "rss=,cputime=,command="]), Duration::from_secs(5)).ok()?;
        let (cpu_seconds, mem_mb) = totals_of(&String::from_utf8_lossy(&output.stdout), &self.needle)?;
        let now = Instant::now();
        let previous = self.last.lock().ok()?.replace((now, cpu_seconds));
        let cpu = previous.and_then(|(then, before)| {
            let wall = now.duration_since(then).as_secs_f64();
            (wall > 0.0).then(|| ((cpu_seconds - before) / wall * 100.0).max(0.0))
        });
        Some(HostReading { cpu, mem_mb })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_ps_output_when_totalled_then_only_matching_processes_count_and_cpu_time_parses() {
        let ps = " 20480   0:03.50 /x/Expo Go.app/Expo Go\n 99999   9:00.00 /usr/bin/other\n 10240 1:01:01.50 /x/Expo Go.app/Expo Go --child\n";
        let (cpu, mem) = totals_of(ps, "Expo Go.app").unwrap();
        assert!((cpu - (3.5 + 3661.5)).abs() < 1e-9);
        assert!((mem - 30.0).abs() < 1e-9);
        assert_eq!(totals_of(ps, "nothing"), None);
    }
}
