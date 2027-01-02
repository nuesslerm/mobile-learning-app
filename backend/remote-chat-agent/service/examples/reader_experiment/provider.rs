use super::*;
use std::process::Stdio;

pub(super) struct Local;

#[async_trait]
impl Linker for Local {
    async fn open(&self, driver: Driver, cwd: &Path, args: &[String]) -> Result<Link, String> {
        use futures_util::StreamExt;
        let mut cmd = tokio::process::Command::new(driver.program());
        cmd.args(driver.server_args().ok_or("unsupported CLI")?)
            .args(args)
            .current_dir(cwd)
            .env_clear();
        for key in ["PATH", "HOME", "USER", "LANG", "TMPDIR", "SHELL"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        if driver == Driver::ClaudeAgent {
            cmd.args(["--tools", "", "--strict-mcp-config"]);
        }
        let child = cmd
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut process = remote_chat_agent_host::supervise(child, false)?;
        let tx = process.input.ok_or("CLI input unavailable")?;
        process.running.lines = Box::pin(process.running.lines.inspect(|line| {
            if let Ok(data) = serde_json::from_str::<Value>(line) {
                observe(&data);
            }
        }));
        Ok(Link {
            running: process.running,
            send: Arc::new(move |line| tx.send(line).is_ok()),
            checkout_path_check: None,
        })
    }
}

fn observe(data: &Value) {
    let params = &data["params"];
    let result = &data["result"];
    if let Some(m) = result["model"]
        .as_str()
        .or_else(|| data["message"]["model"].as_str())
        .or_else(|| data["model"].as_str())
    {
        println!("{}", json!({"event":"identity","model":m}));
    }
    let event = match data["type"].as_str().or_else(|| data["method"].as_str()) {
        Some("result") => {
            json!({"event":"consumption","usage":data["usage"],"reportedCost":data["total_cost_usd"],"turns":data["num_turns"]})
        }
        Some("thread/tokenUsage/updated") => {
            json!({"event":"consumption","usage":params["tokenUsage"]["total"]})
        }
        Some("rate_limit_event") => json!({"event":"quota","window":data["rate_limit_info"]}),
        Some("account/rateLimits/updated") => {
            json!({"event":"quota","window":params["rateLimits"]})
        }
        Some("model/rerouted") => json!({"event":"rerouted"}),
        _ => return,
    };
    println!("{event}");
}
