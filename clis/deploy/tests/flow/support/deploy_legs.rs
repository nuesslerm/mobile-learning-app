//! The deploy plan's contract (owner, 18 Oct): a push ships exactly the legs whose image is built from what it changed, and
//! nothing else. The workspace is a git repository made from this repository's files; each case commits one edit on top of
//! the same base and asks `wf ci plan legs --since <base>`, the real planner with real git and pnpm, which legs ship and whether
//! the push publishes an EAS Update (what the app bundles changed since the commit of the latest update, which `--since` stands in for).
use crate::support::{repo_root, run_wf, RunOpts};
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub(crate) struct Repo {
    pub(crate) dir: tempfile::TempDir,
    pub(crate) base: String,
}

pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

impl Repo {
    /// The repository's tracked and new files (not the ignored ones), committed as the base.
    pub(crate) fn copy() -> Repo {
        let repo = repo_root();
        let dir = tempfile::Builder::new().prefix("wf-flow-legs-").tempdir().unwrap();
        let listed = Command::new("git").args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).current_dir(&repo).output().unwrap();
        for file in String::from_utf8_lossy(&listed.stdout).split('\0').filter(|f| !f.is_empty() && !f.starts_with("references/")) {
            let (from, to) = (repo.join(file), dir.path().join(file));
            if from.is_file() && !from.is_symlink() {
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::copy(&from, &to).unwrap();
            }
        }
        for args in [&["init", "-q", "-b", "base"][..], &["config", "user.email", "flow@test"], &["config", "user.name", "flow"], &["config", "commit.gpgsign", "false"], &["add", "-A"], &["commit", "-qm", "base", "--no-verify"]] {
            git(dir.path(), args);
        }
        let base = git(dir.path(), &["rev-parse", "HEAD"]);
        Repo { dir, base }
    }

    /// Commits `edit` on top of the base and returns the plan `wf ci plan legs --since <base>` prints.
    pub(crate) fn plan_after(&self, edit: impl FnOnce(&Path)) -> Value {
        self.plan_with(&[], edit)
    }

    /// The same, with `extra` flags after `--since`.
    pub(crate) fn plan_with(&self, extra: &[&str], edit: impl FnOnce(&Path)) -> Value {
        git(self.dir.path(), &["checkout", "-q", "--detach", &self.base]);
        edit(self.dir.path());
        git(self.dir.path(), &["add", "-A"]);
        git(self.dir.path(), &["commit", "-qm", "case", "--no-verify", "--allow-empty"]);
        let mut args = vec!["ci", "plan", "legs", "--since", self.base.as_str()];
        args.extend_from_slice(extra);
        let r = run_wf(&args, &RunOpts::default().cwd(self.dir.path()).timeout(Duration::from_secs(120)));
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        serde_json::from_str(r.stdout.trim()).unwrap_or_else(|e| panic!("{e}: {}", r.stdout))
    }

    /// The legs of that plan, with why.
    pub(crate) fn legs_after(&self, edit: impl FnOnce(&Path)) -> Vec<(String, Vec<String>)> {
        let plan = self.plan_after(edit);
        plan["legs"].as_array().unwrap().iter().map(|l| (l["app"].as_str().unwrap().to_string(), l["why"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect())).collect()
    }
}

/// Appends a line the file's language ignores.
pub(crate) fn append(dir: &Path, rel: &str) {
    let file = dir.join(rel);
    let mut text = std::fs::read_to_string(&file).unwrap_or_default();
    text.push_str(match Path::new(rel).extension().and_then(|e| e.to_str()) {
        Some("rs" | "ts" | "tsx" | "js") => "\n// deploy legs case\n",
        Some("lua") => "\n-- deploy legs case\n",
        _ => "\n",
    });
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// Rewrites the checksum of `krate` in a Cargo.lock: the lockfile now resolves another build of it.
pub(crate) fn rechecksum(dir: &Path, lock: &str, krate: &str) {
    let file = dir.join(lock);
    let text = std::fs::read_to_string(&file).unwrap();
    let at = text.find(&format!("\nname = \"{krate}\"\n")).unwrap_or_else(|| panic!("no {krate} in {lock}"));
    let sum = at + text[at..].find("checksum = \"").unwrap() + "checksum = \"".len();
    let flipped = if &text[sum..sum + 1] == "0" { "1" } else { "0" };
    std::fs::write(file, format!("{}{flipped}{}", &text[..sum], &text[sum + 1..])).unwrap();
}

pub(crate) fn apps(legs: &[(String, Vec<String>)]) -> Vec<&str> {
    legs.iter().map(|(app, _)| app.as_str()).collect()
}

type PushCase<'a> = (&'a str, &'a str, &'a [&'a str], bool);

pub(crate) fn check_pushes(cases: &[PushCase<'_>]) {
    let repo = Repo::copy();
    let mut wrong = Vec::new();
    for &(what, file, expected, update) in cases {
        // When one file changes, Then exactly the legs built from it ship, and the update is published when the app bundles it
        let plan = repo.plan_after(|dir| append(dir, file));
        let legs: Vec<(String, Vec<String>)> = plan["legs"].as_array().unwrap().iter().map(|l| (l["app"].as_str().unwrap().to_string(), l["why"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect())).collect();
        if apps(&legs) != expected {
            wrong.push(format!("{what}: {file}: expected {expected:?}, shipped {:?}", apps(&legs)));
        }
        if plan["easUpdate"]["publish"] != update {
            wrong.push(format!("{what}: {file}: the update publish flag was {}, expected {update}", plan["easUpdate"]));
        }
    }
    assert!(wrong.is_empty(), "every case is checked before the test fails:\n{}", wrong.join("\n"));
}
