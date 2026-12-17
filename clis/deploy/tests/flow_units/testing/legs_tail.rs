use crate::support::deploy_legs::{append, apps, git, rechecksum, Repo};
use crate::support::{run_wf, RunOpts};
use serde_json::{json, Value};
use std::time::Duration;

const OWN_WORKSPACE: [&str; 4] = ["reporting-service", "leetcode-backend", "leetcode-auth-cookie-capture", "remote-chat-agent"];

#[test]
fn given_a_patched_package_the_ci_outputs_the_services_lockfiles_and_a_broken_pnpm_workspace_when_planned_then_the_right_legs_ship_and_the_update_says_why() {
    let repo = Repo::copy();

    // When a package the app bundles is patched anew (pnpm writes the new patch hash wherever the lockfile names it), Then
    // no leg ships and the update is published, saying which package moved
    let plan = repo.plan_after(|dir| {
        let lock = std::fs::read_to_string(dir.join("pnpm-lock.yaml")).unwrap();
        let hash = lock.lines().find_map(|l| l.strip_prefix("  sonner-native@0.26.4: ")).unwrap().to_string();
        std::fs::write(dir.join("pnpm-lock.yaml"), lock.replace(&hash, &format!("{}0", &hash[..hash.len() - 1]))).unwrap();
    });
    assert_eq!(plan["legs"], json!([]));
    assert_eq!(plan["easUpdate"], json!({ "publish": true, "why": ["1 of its locked dependencies moved: sonner-native"] }));

    // When the plan is written for CI's jobs (--github-output) after an app change and after a backend change, and with --force
    let out = repo.dir.path().join("gh-output");
    let gh = |edit: &str| {
        let _ = std::fs::remove_file(&out);
        git(repo.dir.path(), &["checkout", "-q", "--detach", &repo.base]);
        append(repo.dir.path(), edit);
        git(repo.dir.path(), &["add", "-A"]);
        git(repo.dir.path(), &["commit", "-qm", "case", "--no-verify"]);
        let r = run_wf(&["ci", "plan", "legs", "--since", &repo.base, "--github-output"], &RunOpts::default().cwd(repo.dir.path()).env("GITHUB_OUTPUT", &out.display().to_string()).timeout(Duration::from_secs(120)));
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        std::fs::read_to_string(&out).unwrap()
    };
    let (app, backend) = (gh("frontend/mla-tamagui/features/tamil-writing/data/tamilCourse.ts"), gh("backend/leetcode-backend/service/src/main.rs"));
    // Then the eas-update job's condition is a line of its own beside the legs
    assert!(app.lines().any(|l| l == "eas_update=true") && app.lines().any(|l| l.starts_with("legs=")), "{app}");
    assert!(backend.lines().any(|l| l == "eas_update=false") && backend.contains("leetcode-backend"), "{backend}");
    let forced = run_wf(&["ci", "plan", "legs", "--force"], &RunOpts::default().cwd(repo.dir.path()).timeout(Duration::from_secs(120)));
    assert_eq!(serde_json::from_str::<Value>(forced.stdout.trim()).unwrap()["easUpdate"], json!({ "publish": true, "why": ["--force"] }), "{}", forced.stdout);

    // When the lockfile of a service with its own workspace moves the same crate, Then that service alone ships
    for service in OWN_WORKSPACE {
        let legs = repo.legs_after(|dir| rechecksum(dir, &format!("backend/{service}/Cargo.lock"), "tokio"));
        assert_eq!(apps(&legs), vec![service]);
    }

    // When a service's lockfile pins a new release of service-kit, Then that service alone ships
    for service in OWN_WORKSPACE.iter().copied() {
        let legs = repo.legs_after(|dir| rechecksum(dir, &format!("backend/{service}/Cargo.lock"), "service-kit"));
        assert_eq!(apps(&legs), vec![service]);
    }

    // When pnpm cannot read the workspace (a broken pnpm-workspace.yaml: it exits 1 with nothing on stdout); the services need none of it
    git(repo.dir.path(), &["checkout", "-q", "--detach", &repo.base]);
    std::fs::write(repo.dir.path().join("pnpm-workspace.yaml"), "packages: [\n").unwrap();
    git(repo.dir.path(), &["add", "-A"]);
    git(repo.dir.path(), &["commit", "-qm", "broken workspace", "--no-verify"]);
    let broken = run_wf(&["ci", "plan", "legs", "--since", &repo.base], &RunOpts::default().cwd(repo.dir.path()).timeout(Duration::from_secs(120)));
    // Then the update is published saying pnpm could not tell, instead of reading its silence as "nothing changed"
    assert_eq!(broken.exit_code, 0, "{}\n{}", broken.stdout, broken.stderr);
    let why = serde_json::from_str::<Value>(broken.stdout.trim()).unwrap()["easUpdate"]["why"][0].as_str().unwrap().to_string();
    assert!(why.contains("pnpm exited 1 listing the packages changed since"), "{why}");
}
