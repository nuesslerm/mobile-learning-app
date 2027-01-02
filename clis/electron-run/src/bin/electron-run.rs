use electron_run::pool::{self, Runner};
use electron_run::run;
use std::time::Duration;
use std::env;
use std::process::{Command, ExitCode};

fn is_root() -> bool {
    waits::output(Command::new("id").arg("-u"), waits::TOOL_DEADLINE).map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0").unwrap_or(false)
}

fn main() -> ExitCode {
    wf_kit::cli::traced("electron-run", run_command)
}

fn run_command() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let verb = args.first().map(String::as_str).unwrap_or("");
    let result = match verb {
        "status" => {
            println!("{}", pool::status());
            Ok(())
        }
        "setup" | "teardown" => {
            if !dry_run && !is_root() {
                eprintln!("run with sudo, or pass --dry-run to print the plan");
                return ExitCode::from(2);
            }
            let runner = Runner { dry_run };
            if verb == "setup" {
                match env::var("SUDO_USER").or_else(|_| env::var("USER")) {
                    Ok(owner) => pool::setup(&owner, &runner),
                    Err(_) => Err("no SUDO_USER or USER to put in the sudoers entry".into()),
                }
            } else {
                pool::teardown(&runner)
            }
        }
        "start" | "stop" => return lifecycle(verb, &args[1..]),
        _ => {
            eprintln!("usage: electron-run <setup|teardown|status> [--dry-run]\n       electron-run start [--slot N] [--app PATH] [--cdp-port P] [--timeout S]\n       electron-run stop [--slot N]");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}


fn lifecycle(verb: &str, args: &[String]) -> ExitCode {
    let result = parse_run(verb, args).and_then(|spec| {
        if verb == "start" {
            run::start(&spec)
        } else {
            run::stop(spec.slot)?;
            Ok(serde_json::json!({"ok": true, "stopped": spec.slot}))
        }
    });
    let (output, code) = match result {
        Ok(value) => (value, ExitCode::SUCCESS),
        Err(error) => (serde_json::json!({"ok": false, "error": error}), ExitCode::FAILURE),
    };
    println!("{output}");
    code
}

fn positive<T: std::str::FromStr + PartialEq + Default>(value: &str, flag: &str) -> Result<T, String> {
    value.parse::<T>().ok().filter(|n| *n != T::default())
        .ok_or_else(|| format!("{flag} requires a positive integer"))
}

fn parse_run(verb: &str, args: &[String]) -> Result<run::Start, String> {
    let mut slot = 1;
    let mut app = "/Applications/Conductor.app".into();
    let mut cdp_port = None;
    let mut timeout = 30;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} requires a value"))?;
        match (verb, flag.as_str()) {
            (_, "--slot") => slot = positive(value, flag)?,
            ("start", "--app") if !value.starts_with("--") => app = value.clone(),
            ("start", "--cdp-port") => cdp_port = Some(positive(value, flag)?),
            ("start", "--timeout") => timeout = positive(value, flag)?,
            _ => return Err(format!("unknown option for {verb}: {flag}")),
        }
    }
    run::validate_slot(slot)?;
    Ok(run::Start {
        slot, app, cdp_port: cdp_port.unwrap_or(9410 + slot as u16 * 10),
        timeout: Duration::from_secs(timeout),
    })
}
