use serde_json::json;
use std::io::{self, ErrorKind};
use std::os::fd::AsFd;
use std::process::{Command, Stdio};
use std::time::Duration;
use wf_kit::args::parse_none;

pub(super) const TOOLS: [&str; 2] = ["cf", "az"];
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

pub(super) fn run(tool: &str, args: &[String]) -> Option<i32> {
    let tool = TOOLS.into_iter().find(|id| *id == tool)?;
    let options = parse_none(args, &[], &["browser", "json"])?;
    let browser = options.flag("browser");
    let mut command = Command::new(tool);
    let install = match tool {
        "cf" => {
            command.args(["auth", "login"]);
            if !browser {
                command.args(["--device", "--no-browser"]);
            }
            for key in ["CLOUDFLARE_API_TOKEN", "CLOUDFLARE_API_KEY", "CLOUDFLARE_EMAIL"] {
                command.env_remove(key);
            }
            "npm install --global cf"
        }
        "az" => {
            command.args(["login", "--output", "none"]);
            if !browser {
                command.arg("--use-device-code");
            }
            "Install Azure CLI and put az on PATH"
        }
        _ => return None,
    };
    let _span = wf_kit::performance::external(tool);
    let result = io::stderr().as_fd().try_clone_to_owned().and_then(|output| {
        waits::status(command.stdout(Stdio::from(output)), SIGN_IN_TIMEOUT)
    });
    match result {
        Ok(status) => {
            let code = status.code().unwrap_or(1);
            println!("{}", json!({"ok": status.success(), "tool": tool, "mode": "local", "exitCode": code}));
            Some(code)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            println!("{}", json!({"ok": false, "tool": tool, "mode": "local", "error": "Provider CLI is missing from PATH", "next": install}));
            Some(127)
        }
        Err(error) => {
            println!("{}", json!({"ok": false, "tool": tool, "mode": "local", "error": error.to_string()}));
            Some(1)
        }
    }
}
