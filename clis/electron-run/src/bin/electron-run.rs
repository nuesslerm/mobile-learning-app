use electron_run::pool::{self, Runner};
use std::env;
use std::process::{Command, ExitCode};

fn is_root() -> bool {
    Command::new("id").arg("-u").output().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0").unwrap_or(false)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let verb = args.iter().find(|a| !a.starts_with("--")).map(String::as_str).unwrap_or("");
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
        _ => {
            eprintln!("usage: electron-run <setup|teardown|status> [--dry-run]");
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
