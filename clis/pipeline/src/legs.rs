//! The deploy legs and the planning step CI runs behind `wf ci plan legs`: which services a push deploys and whether it publishes
//! an EAS Update, and the commit a service's deployment verification test should find. A service ships when the hash of what its images are
//! built from (`image_hash`) differs between the commit it runs and HEAD; the app's update when its package graph moved.
use wf_vmops::services::{running_commit, VM_OPS_API};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Leg {
    app: &'static str,
    package: &'static str,
}

/// What the desktop's image is built from besides its own package: the directories of its listener's cargo closure (the path dependencies of
/// `clis/vnc-auth-capture/listener/Cargo.toml`, transitively) and the registry the secrets crate embeds. A flow test of `deploy` compares
/// this list with those manifests and with the Dockerfile's COPY lines.
pub(crate) const DESKTOP_IMAGE_PATHS: [&str; 8] = [
    "clis/cdp",
    "clis/http",
    "clis/wf-kit",
    "clis/wf-login",
    "clis/secrets",
    "clis/wf-testkit",
    "clis/wf-vmops",
    "clis/secrets/src/data/registry.json",
];

/// In priority order: the one runner serves the legs top to bottom. The package names the leg's tests (`expected_revisions`).
const DEPLOY_LEGS: &[Leg] = &[
    Leg { app: "remote-chat-agent", package: "@app/remote-chat-agent" },
    Leg { app: "leetcode-backend", package: "@app/leetcode-backend" },
    Leg { app: "leetcode-auth-cookie-capture", package: "@app/leetcode-auth-cookie-capture" },
    Leg { app: "reporting-service", package: "@backend/reporting-service" },
    Leg { app: "t3-serve", package: "crate-t3-serve" },
    Leg { app: "orca-serve", package: "crate-orca-serve" },
    Leg { app: "vnc-auth-session", package: "@cli/vnc-auth-capture" },
];

/// The mobile app's pnpm package: what the EAS planner counts changes against (no service runs it).
/// The agent workspace: no package of its own, planned from the hash of its image inputs like vm-ops-api, and deployed last so a redeploy that restarts it
/// (which ends the exec jobs running in it) comes after every other leg.
const AGENT_SHELL: &str = "agent-shell";

pub const APP_PACKAGE: &str = "mla-tamagui";

/* ---------- plan ---------- */

/// A command run in the repository at `dir` (the working directory without one).
fn in_repo(program: &str, dir: Option<&Path>) -> Command {
    let mut cmd = Command::new(program);
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    cmd
}

fn git_ok(dir: Option<&Path>, args: &[&str]) -> bool {
    in_repo("git", dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Files no image is built from: a change to only these leaves its package unchanged.
const NOT_SHIPPED: &[&str] = &["**/__tests__/**", "**/*.test.*", "**/*.md"];

/// Packages changed since `sha` and the packages that depend on them (pnpm's `...[sha]`). pnpm runs without its check for another version to
/// switch to (`manage-package-manager-versions`): the one installed is the pinned one, and the check is 0.4 s of every call.
fn affected_since(dir: Option<&Path>, sha: &str) -> Result<Vec<String>, String> {
    let ignore = NOT_SHIPPED.iter().map(|p| format!("--changed-files-ignore-pattern={p}"));
    let out = in_repo("pnpm", dir)
        .env("npm_config_manage_package_manager_versions", "false")
        .args(["--filter".to_string(), format!("...[{sha}]")])
        .args(ignore)
        .args(["list", "--depth", "-1", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run pnpm: {e}"))?;
    let (text, errors) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    // a pnpm that fails prints an error object (or nothing) and must never read as "nothing changed"
    let clip = |s: &str| s.trim().chars().take(200).collect::<String>();
    if !out.status.success() {
        let said = if text.trim().is_empty() { clip(&errors) } else { clip(&text) };
        return Err(format!("pnpm exited {} listing the packages changed since {sha}: {said}", out.status.code().map_or("on a signal".to_string(), |c| c.to_string())));
    }
    let listed: Value = serde_json::from_str(if text.trim().is_empty() { "[]" } else { &text }).map_err(|e| format!("pnpm list printed unreadable JSON: {e}"))?;
    let Some(packages) = listed.as_array() else { return Err(format!("pnpm list printed no package list: {}", clip(&text))) };
    Ok(packages.iter().filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string)).collect())
}

/// Why the app's update is behind: empty when nothing it is built from changed since `sha`, the commit it was published from: its package
/// (or one it depends on), its own `extra` paths, or a lockfile entry its own dependency closure reaches.
struct Reasons {
    affected: Vec<(String, Vec<String>)>,
    /// The repository the commits are compared in (the working directory without one).
    dir: Option<PathBuf>,
}

impl Reasons {
    fn since(&mut self, sha: Option<String>, package: &str, extra: &[&str], importer: &str) -> Result<Vec<String>, String> {
        let Some(sha) = sha else { return Ok(vec!["its running commit is unknown".into()]) };
        let dir = self.dir.as_deref();
        if !git_ok(dir, &["cat-file", "-e", &format!("{sha}^{{commit}}")]) {
            return Ok(vec![format!("its running commit {sha} is not in this checkout")]);
        }
        if !self.affected.iter().any(|(s, _)| *s == sha) {
            self.affected.push((sha.clone(), affected_since(dir, &sha)?));
        }
        let mut why = Vec::new();
        if self.affected.iter().any(|(s, packages)| *s == sha && packages.iter().any(|p| p == package)) {
            why.push(format!("{package} changed since {sha}"));
        }
        let lockfile = "pnpm-lock.yaml";
        let mut args = vec!["diff", "--name-only", sha.as_str(), "HEAD", "--"];
        args.extend(extra);
        args.push(lockfile);
        let out = in_repo("git", dir).args(&args).stdin(Stdio::null()).output().map_err(|e| format!("cannot run git: {e}"))?;
        if !out.status.success() {
            return Err(format!("git diff {sha} HEAD failed: {}", String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>()));
        }
        let changed = String::from_utf8_lossy(&out.stdout).into_owned();
        why.extend(changed.lines().filter(|f| *f != lockfile).take(5).map(|f| format!("{f} changed")));
        // a lockfile edit counts only through the packages this app's own closure reaches
        if changed.lines().any(|f| f == lockfile) {
            let moved = crate::lock_closure::pnpm_changed(dir, &sha, importer)?;
            if !moved.is_empty() {
                let shown: Vec<&str> = moved.iter().take(5).map(String::as_str).collect();
                why.push(format!("{} of its locked dependencies moved: {}", moved.len(), shown.join(", ")));
            }
        }
        Ok(why)
    }
}

/// Why the app's own image is not the one built at `sha`: empty when its hash is the same at `sha` as at HEAD.
fn primary_image_changes(dir: Option<&Path>, sha: &str, image: &str) -> Result<Vec<String>, String> {
    if !git_ok(dir, &["cat-file", "-e", &format!("{sha}^{{commit}}")]) {
        return Ok(vec![format!("its running commit {sha} is not in this checkout")]);
    }
    let now = crate::image_hash::hash(dir, "HEAD", image)?;
    Ok(match crate::image_hash::hash(dir, sha, image) {
        Ok(then) if then == now => Vec::new(),
        Ok(then) => vec![format!("its own image ({image}) inputs changed since {sha}: {then} -> {now}")],
        Err(e) => vec![format!("its own image inputs at {sha} cannot be hashed: {e}")],
    })
}

/// The images among `images` whose hash differs between the commit a service runs and HEAD (`then` and `now` hash one image); an image that cannot be
/// hashed at either commit counts as changed, since nothing shows it unchanged.
fn changed_images<'a>(images: &[&'a str], then: &dyn Fn(&str) -> Result<String, String>, now: &dyn Fn(&str) -> Result<String, String>) -> Vec<&'a str> {
    images.iter().copied().filter(|image| !matches!((then(image), now(image)), (Ok(a), Ok(b)) if a == b)).collect()
}

/// Why a service ships: empty when the hash of what its images are built from is the same at `running`, the commit it runs, as at HEAD.
fn image_changes(dir: Option<&Path>, running: Option<String>, app: &str) -> Result<Vec<String>, String> {
    let Some(sha) = running else { return Ok(vec!["its running commit is unknown".into()]) };
    if !git_ok(dir, &["cat-file", "-e", &format!("{sha}^{{commit}}")]) {
        return Ok(vec![format!("its running commit {sha} is not in this checkout")]);
    }
    let now = crate::image_hash::leg_hash(dir, "HEAD", app)?;
    Ok(match crate::image_hash::leg_hash(dir, &sha, app) {
        Ok(then) if then == now => Vec::new(),
        Ok(then) => {
            let moved = changed_images(&crate::image_hash::images_of(app), &|image| crate::image_hash::hash(dir, &sha, image), &|image| crate::image_hash::hash(dir, "HEAD", image));
            let what = if moved.is_empty() { "its compose project".to_string() } else { moved.join(", ") };
            vec![format!("its image inputs changed since {sha} ({what}): {then} -> {now}")]
        }
        Err(e) => vec![format!("its image inputs at {sha} cannot be hashed: {e}")],
    })
}

/// Why the app's EAS Update is behind: what the app's package graph (and the lockfile entries its closure reaches) changed
/// since `commit`.
fn app_changed(reasons: &mut Reasons, commit: Option<String>) -> Result<Vec<String>, String> {
    reasons.since(commit, APP_PACKAGE, &["pnpm-workspace.yaml"], "frontend/mla-tamagui")
}

/// Whether the update published from `commit` still carries the tree at HEAD of the repository at `dir`: empty when it does.
/// One rule for the planner (publish when it is not empty) and for the Android runner (refuse a pointer that is not empty).
pub fn app_changed_since(commit: &str, dir: Option<&Path>) -> Result<Vec<String>, String> {
    app_changed(&mut Reasons { affected: Vec::new(), dir: dir.map(Path::to_path_buf) }, Some(commit.to_string()))
}

/// The commit a service should run when its deployment verification test asks, and why: `sha` when its image was built from it, else the commit
/// its running image was built from while the hash of what that image is built from is the same at `sha` (the question a leg is planned by);
/// `sha` when its commit is unknown or its inputs moved, which a service still running an older commit fails.
fn expected_commit(dir: &Path, app: &str, running: Option<String>, sha: &str) -> (String, String) {
    let Some(running) = running else { return (sha.to_string(), "its running commit is unknown".into()) };
    if sha.starts_with(&running) {
        return (sha.to_string(), "its image is built from the pushed commit".into());
    }
    // an app whose services run images of their own is checked on its own image alone: a sidecar's change moves that sidecar, not the commit the app reports
    let changes = match crate::image_hash::service_images(app).first() {
        Some(own) => primary_image_changes(Some(dir), &running, own.image),
        None => image_changes(Some(dir), Some(running.clone()), app),
    };
    match changes {
        Ok(why) if why.is_empty() => (running, "nothing its image is built from changed since".into()),
        Ok(why) => (sha.to_string(), why.join("; ")),
        Err(e) => (sha.to_string(), e),
    }
}

/// What each of `apps` runs, asked all at once: a service that answers slowly or not at all costs one request's own deadline (`running_commit` names it on
/// stderr), not the sum of nine, so the planning step stays far under the step bound however many services are silent.
fn running_commits(apps: &[&str], ask: &(dyn Fn(&str) -> Option<String> + Sync)) -> BTreeMap<String, Option<String>> {
    std::thread::scope(|scope| {
        let asked: Vec<_> = apps.iter().map(|app| (*app, scope.spawn(move || ask(app)))).collect();
        asked.into_iter().map(|(app, answer)| (app.to_string(), answer.join().ok().flatten())).collect()
    })
}

/// `{app, commit, why}` for each deploy leg among the packages: what `wf test run --stage deployment-verification-tests` hands the tests as
/// `WF_EXPECTED_REVISIONS`, since a push that leaves a service's image inputs alone ships no leg and the service keeps the commit it was built from.
pub(crate) fn expected_revisions(packages: &[&str], sha: &str, dir: &Path) -> Vec<Value> {
    let legs: Vec<&Leg> = packages.iter().filter_map(|p| DEPLOY_LEGS.iter().find(|l| l.package == *p)).collect();
    let running = running_commits(&legs.iter().map(|l| l.app).collect::<Vec<_>>(), &running_commit);
    legs.iter()
        .map(|leg| {
            let (commit, why) = expected_commit(dir, leg.app, running[leg.app].clone(), sha);
            json!({ "app": leg.app, "commit": commit, "why": why })
        })
        .collect()
}

fn deploy_apps() -> impl Iterator<Item = &'static str> {
    std::iter::once(VM_OPS_API).chain(DEPLOY_LEGS.iter().map(|leg| leg.app)).chain([AGENT_SHELL])
}

pub(crate) fn image_apps(input: &str) -> Result<BTreeSet<String>, String> {
    use crate::image_hash::{images_of, IMAGES};

    let parsed: Value = serde_json::from_str(input).map_err(|e| format!("invalid image map JSON: {e}"))?;
    let map = parsed.as_object().ok_or("image map must be a JSON object")?;
    for image in map.keys() {
        if !IMAGES.iter().any(|spec| spec.name == image) {
            return Err(format!("unknown image in map: {image}"));
        }
    }

    let mut apps = BTreeSet::new();
    for spec in IMAGES {
        let image = spec.name;
        let value = map.get(image).ok_or_else(|| format!("image map must explicitly list {image}"))?;
        if value == &Value::Bool(false) {
            continue;
        }
        let app = value.as_object().filter(|config| config.len() == 1)
            .and_then(|config| config.get("app")).and_then(Value::as_str)
            .ok_or_else(|| format!("image {image} needs false or an object with an app name"))?;
        if !deploy_apps().any(|name| name == app) || !images_of(app).contains(&image) {
            return Err(format!("image {image} cannot deploy as {app}"));
        }
        apps.insert(app.to_owned());
    }
    for app in &apps {
        for image in images_of(app) {
            if map[image]["app"].as_str() != Some(app) {
                return Err(format!("deploying {app} also requires enabling image {image}"));
            }
        }
    }
    Ok(apps)
}

/// The legs a push deploys, each with why (`also` names services that deploy whatever changed), and whether it publishes an EAS Update; `since` stands in for every leg's running
/// commit and for the commit of the latest update (no vm-ops-api and no bucket asked). `latest_update` reads the commit the latest
/// EAS Update was published from and the backend hosts it dials that have moved; `no_lookup` asks no service for its running commit (each reads as unknown, so each leg lists as changed): `deploy` (its `ship_eas`) holds the pointer, which this crate cannot reach.
pub fn plan(force: bool, also: &[String], since: Option<&str>, no_lookup: bool, github_output: bool, images: Option<&BTreeSet<String>>, latest_update: impl FnOnce() -> Result<(String, Vec<String>), String>) -> Result<Option<i32>, String> {
    let apps: Vec<_> = deploy_apps().filter(|app| images.is_none_or(|enabled| enabled.contains(*app))).collect();
    let (legs, update): (Vec<(&str, Vec<String>)>, Vec<String>) = if force {
        (apps.iter().map(|&app| (app, vec!["--force".to_string()])).collect(), vec!["--force".to_string()])
    } else {
        let mut reasons = Reasons { affected: Vec::new(), dir: None };
        let asked = if since.is_some() || no_lookup {
            BTreeMap::new()
        } else {
            running_commits(&apps, &running_commit)
        };
        let mut legs = Vec::new();
        for app in apps {
            let running = since.map(str::to_string).or_else(|| asked.get(app).cloned().flatten());
            let mut why = image_changes(None, running, app)?;
            if why.is_empty() && also.iter().any(|name| name == app) {
                why.push("forced".to_string());
            }
            if !why.is_empty() {
                legs.push((app, why));
            }
        }
        // the update's base is its own latest commit, not a service's: a publish that failed leaves that behind, and the next push repairs it
        // the tailnet names it baked in count too: the runner refuses an update whose backends moved
        let latest = match since {
            Some(s) => Ok((s.to_string(), Vec::new())),
            None => latest_update(),
        };
        // an update that cannot be shown current is published: the runner refuses what it cannot show current too
        let update = match latest {
            Ok((commit, moved)) => {
                let mut why = app_changed(&mut reasons, Some(commit.clone())).unwrap_or_else(|e| vec![format!("cannot tell whether the app changed since the latest update ({commit}): {e}")]);
                why.extend(moved);
                why
            }
            Err(e) => vec![format!("the commit of the latest update is unknown: {e}")],
        };
        (legs, update)
    };
    let legs_json: Vec<Value> = legs.iter().map(|(app, why)| json!({ "app": app, "why": why })).collect();
    let plan = json!({ "legs": legs_json, "easUpdate": { "publish": !update.is_empty(), "why": update } });
    println!("{plan}");
    if let (true, Ok(path)) = (github_output, std::env::var("GITHUB_OUTPUT")) {
        if !path.is_empty() {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(&path)
                .map_err(|e| format!("cannot open {path}: {e}"))?;
            writeln!(f, "legs={}\neas_update={}", plan["legs"], plan["easUpdate"]["publish"])
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(Some(0))
}

#[cfg(test)]
mod changed_images_tests {
    use super::changed_images;

    #[test]
    fn given_the_hashes_of_three_images_when_one_moved_and_one_cannot_be_hashed_then_those_two_are_named() {
        // Given three images, the second moved between the two commits and the third cannot be hashed at the running one
        let then = |image: &str| if image == "stt" { Err("no Dockerfile".to_string()) } else { Ok(format!("{image}-1")) };
        let now = |image: &str| Ok(if image == "opencode-server" { "opencode-server-2".to_string() } else { format!("{image}-1") });

        // When the changed images are listed
        let moved = changed_images(&["remote-chat-agent", "opencode-server", "stt"], &then, &now);

        // Then the moved one and the one that cannot be shown unchanged are named, in order
        assert_eq!(moved, ["opencode-server", "stt"]);
    }
}

#[cfg(test)]
mod running_commits_tests {
    use super::running_commits;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    #[test]
    fn given_services_that_answer_only_once_every_one_has_been_asked_when_their_commits_are_read_then_all_are_asked_at_once_and_a_silent_one_reads_unknown() {
        // Given a probe that answers only after all three services have been asked, and one service that never answers
        let asked = AtomicUsize::new(0);
        let ask = |app: &str| {
            asked.fetch_add(1, Ordering::SeqCst);
            // an asker that went one by one would wait here for services it has not asked yet: the guard makes that a failing answer, never a hang
            let waiting = Instant::now();
            while asked.load(Ordering::SeqCst) < 3 {
                if waiting.elapsed() > Duration::from_secs(30) {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            (app != "silent").then(|| format!("{app}-sha"))
        };

        // When their commits are read
        let known = running_commits(&["alpha", "beta", "silent"], &ask);

        // Then the two that answer have their commits and the silent one reads as unknown
        assert_eq!(known["alpha"].as_deref(), Some("alpha-sha"));
        assert_eq!(known["beta"].as_deref(), Some("beta-sha"));
        assert_eq!(known["silent"], None);
    }

    #[test]
    fn given_a_probe_that_panics_when_commits_are_read_then_that_service_reads_unknown_and_the_others_keep_their_answers() {
        // Given a probe that panics for one service
        let ask = |app: &str| {
            if app == "boom" {
                panic!("the probe broke");
            }
            Some(format!("{app}-sha"))
        };

        // When their commits are read
        let known = running_commits(&["alpha", "boom"], &ask);

        // Then the broken one reads as unknown and the other is unaffected
        assert_eq!((known["alpha"].as_deref(), known["boom"].clone()), (Some("alpha-sha"), None));
    }
}

#[cfg(test)]
mod image_map_tests {
    use super::{image_apps, Value};
    use serde_json::json;

    fn default_map() -> String {
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.github/image-maps/default.json")).unwrap()
    }

    #[test]
    fn given_the_checked_in_image_map_when_validated_then_only_t3_and_orca_are_enabled() {
        let apps = image_apps(&default_map()).unwrap();
        assert_eq!(apps.into_iter().collect::<Vec<_>>(), ["orca-serve", "t3-serve"]);
    }

    #[test]
    fn given_a_missing_unknown_or_partial_image_when_validated_then_the_error_names_it() {
        let default: Value = serde_json::from_str(&default_map()).unwrap();
        let mut missing = default.clone();
        missing.as_object_mut().unwrap().remove("watchdog");
        assert!(image_apps(&missing.to_string()).unwrap_err().contains("explicitly list watchdog"));

        let mut unknown = default.clone();
        unknown["other"] = json!(false);
        assert!(image_apps(&unknown.to_string()).unwrap_err().contains("unknown image in map: other"));

        let mut partial = default;
        partial["remote-chat-agent"] = json!({"app": "remote-chat-agent"});
        assert!(image_apps(&partial.to_string()).unwrap_err().contains("remote-chat-agent-stt"));
    }
}
