use std::path::Path;
use std::process::Command;

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = waits::output(Command::new("git").arg("-C").arg(repo).args(args), waits::TOOL_DEADLINE).map_err(|error| format!("git {}: {error}", args[0]))?;
    if !out.status.success() {
        return Err(format!("git {}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

pub fn commit(repo: &Path, name: &str) -> Result<String, String> {
    git(repo, &["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")]).map_err(|_| format!("no commit {name} in this checkout"))
}

pub fn is_ancestor(repo: &Path, older: &str, newer: &str) -> bool {
    git(repo, &["merge-base", "--is-ancestor", older, newer]).is_ok()
}

pub fn diff(repo: &Path, base: &str, head: &str) -> Result<String, String> {
    git(repo, &["-c", "core.quotepath=off", "diff", "--no-ext-diff", "--no-color", "--src-prefix=a/", "--dst-prefix=b/", base, head])
}
