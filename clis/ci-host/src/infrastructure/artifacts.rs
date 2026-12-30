//! The files a run kept, read with the host's command line client.
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

/// The runs that still hold an artifact called `name`, newest first.
pub fn runs_with(name: &str) -> Result<Vec<String>, String> {
    let listing = client(&["api", &format!("repos/{{owner}}/{{repo}}/actions/artifacts?name={name}&per_page=50")], Duration::from_secs(60))?;
    let catalog: Value = serde_json::from_str(&listing).map_err(|error| format!("the artifact listing is not JSON: {error}"))?;
    let kept = catalog["artifacts"].as_array().into_iter().flatten().filter(|artifact| artifact["expired"] == false);
    Ok(kept.filter_map(|artifact| artifact["workflow_run"]["id"].as_u64()).map(|run| run.to_string()).collect())
}

/// Unpacks the artifact `name` of `run` into `into`.
pub fn download(run: &str, name: &str, into: &Path) -> Result<(), String> {
    let into = into.to_str().ok_or("the download folder is not UTF-8")?;
    client(&["run", "download", run, "--name", name, "--dir", into], Duration::from_secs(600)).map(|_| ())
}

fn client(args: &[&str], deadline: Duration) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let out = wf_kit::proc::capture("gh", &args, None, Some(deadline));
    if out.code == 0 { Ok(out.stdout) } else { Err(out.stderr.lines().next().unwrap_or("the CI host's client failed").to_string()) }
}
