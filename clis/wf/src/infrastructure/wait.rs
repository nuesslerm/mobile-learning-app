//! `wf wait`: the shell's event waits (issue 128). `until` runs a probe command until it succeeds, `retry` runs an operation until it
//! succeeds with a named backoff; both name what they wait for, and a miss says what never happened. The command's own output passes through.
use std::process::Command;
use std::time::{Duration, Instant};
use wf_kit::args::{parse_spec, Positional, Spec};

const UNTIL: Spec = Spec { values: &["within", "every"], required: &["within"], positional: Positional::Exactly(1), ..Spec::NONE };
const RETRY: Spec = Spec { values: &["attempts", "first", "longest"], required: &["attempts", "first"], positional: Positional::Exactly(1), ..Spec::NONE };

const DEFAULT_EVERY: Duration = Duration::from_secs(1);

/// `500ms`, `30s`, `2m`.
fn duration(text: &str) -> Option<Duration> {
    let (number, unit) = text.find(|c: char| !c.is_ascii_digit()).map_or((text, "s"), |at| text.split_at(at));
    let n: u64 = number.parse().ok()?;
    match unit {
        "ms" => Some(Duration::from_millis(n)),
        "s" => Some(Duration::from_secs(n)),
        "m" => Some(Duration::from_secs(n * 60)),
        _ => None,
    }
}

fn split_command(args: &[String]) -> Option<(&[String], &[String])> {
    let at = args.iter().position(|a| a == "--")?;
    let (options, command) = (&args[..at], &args[at + 1..]);
    (!command.is_empty()).then_some((options, command))
}

fn runs(command: &[String]) -> Result<(), i32> {
    match Command::new(&command[0]).args(&command[1..]).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(status.code().unwrap_or(1)),
        Err(error) => {
            wf_kit::wf_err!("wf wait: {} could not start: {error}", command[0]);
            Err(127)
        }
    }
}

fn usage(what: &str) -> Option<i32> {
    wf_kit::wf_err!("wf wait: {what}; see `wf wait --help`");
    Some(2)
}

pub fn run(args: &[String]) -> Option<i32> {
    let (mode, rest) = args.split_first()?;
    let Some((options, command)) = split_command(rest) else { return usage("the command to run follows `--`") };
    match mode.as_str() {
        "until" => {
            let p = parse_spec(options, &UNTIL)?;
            let Some(within) = p.val("within").and_then(duration) else { return usage("--within takes 500ms, 30s or 2m") };
            // a probe is a process, often a remote call: it runs at most once per --every, never at the helper's polling pace
            let Some(every) = p.val("every").map_or(Some(DEFAULT_EVERY), duration) else { return usage("--every takes 500ms, 30s or 2m") };
            let what = p.positional.first()?.clone();
            let mut last: Option<Instant> = None;
            let probe = || {
                if last.is_some_and(|at| at.elapsed() < every) {
                    return None;
                }
                last = Some(Instant::now());
                runs(command).ok()
            };
            match waits::wait_until(&what, within, probe) {
                Ok(()) => Some(0),
                Err(missed) => {
                    wf_kit::wf_err!("wf wait: {missed}");
                    Some(1)
                }
            }
        }
        "retry" => {
            let p = parse_spec(options, &RETRY)?;
            let attempts = p.val("attempts").and_then(|n| n.parse().ok());
            let first = p.val("first").and_then(duration);
            let longest = p.val("longest").map_or(first, duration);
            let (Some(attempts), Some(first), Some(longest)) = (attempts, first, longest) else { return usage("--attempts takes a count, --first and --longest 500ms, 30s or 2m") };
            let what = p.positional.first()?.clone();
            match waits::retry(&what, waits::Backoff { first, longest, attempts }, || runs(command)) {
                Ok(()) => Some(0),
                Err(exhausted) => {
                    wf_kit::wf_err!("wf wait: {exhausted}");
                    Some(exhausted.last)
                }
            }
        }
        _ => None,
    }
}
