//! The rules that keep the fixed cost before the first test down: what a run does not read, it does not fetch.
use crate::support::repo_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(repo_root().join(path)).unwrap_or_else(|e| panic!("{path} is readable: {e}"))
}

#[test]
fn given_playwright_and_a_runner_image_when_its_cache_is_read_then_only_an_exact_key_restores_and_only_a_cold_runner_saves() {
    // Given the Playwright cache action
    let action = read(".github/actions/playwright-cache/action.yml");

    // When the cache lookup, restore and save are read
    let key = action.find("id: key").expect("a step keys the cache");
    let lookup = action.find("id: lookup").expect("the exact-key lookup");
    let restore = action.find("name: Restore Chromium and the system packages").expect("the restore step");
    let save = action.find("name: Save the Playwright cache").expect("the save step");

    // Then the key names the Playwright version and the runner image, and a runner with no image version gets no key
    assert!(key < lookup && lookup < restore && restore < save);
    assert!(action.contains("playwright-$version-$ImageVersion-$(uname -m)-v2"));
    assert!(action.contains("[ -n \"${ImageVersion:-}\" ] || exit 0"));
    // And the action must restore a known hit, while only a cold seed can save
    assert!(action[lookup..restore].contains("lookup-only: true"));
    assert!(action[restore..save].contains("steps.lookup.outputs.cache-hit == 'true'"));
    assert!(action[restore..save].contains("fail-on-cache-miss: true"));
    assert!(action.contains("value: ${{ steps.lookup.outputs.cache-hit == 'true' && 'restore' || 'seed' }}"));
    assert!(!action.contains("continue-on-error"));
    assert!(action.contains("[ \"$HIT\" != true ] || exit 0"));
    assert!(action.contains("steps.prep.outputs.save == 'true'"));
}

#[test]
fn given_the_jobs_with_a_browser_when_their_steps_are_read_then_chromium_installs_beside_the_preparation_and_is_joined_before_the_tests() {
    // Given each workflow job that runs browser tests, and the step that runs them
    for (path, job, tests) in [("ci-compiled-graph.yml", "tests", "Run the targets of this job"), ("e2e-tests.yml", "e2e-tests", "Run the e2e tests")] {
        let workflow = yaml_rust2::YamlLoader::load_from_str(&read(&format!(".github/workflows/{path}"))).unwrap().remove(0);
        let steps = workflow["jobs"][job]["steps"].as_vec().unwrap();
        let at = |what: &str, found: &dyn Fn(&yaml_rust2::Yaml) -> bool| steps.iter().position(found).unwrap_or_else(|| panic!("{path} has {what}"));
        let uses = |action: &'static str| move |step: &yaml_rust2::Yaml| step["uses"].as_str() == Some(action);

        // When the start of the install, the preparation, the tools and the tests are located
        let start = at("a Chromium start", &|step| uses("./.github/actions/chromium")(step) && step["with"]["mode"].as_str() == Some("start"));
        let prepare = at("the job setup", &uses("./.github/actions/setup-job"));
        let tools = at("the test tools", &uses("./.github/actions/install-test-deps"));
        let run = at("the tests", &|step| step["name"].as_str() == Some(tests));

        // Then the install starts before the slow preparation, and the tools join it before the tests
        assert!(start < prepare && prepare < tools && tools < run, "{path}: {start} {prepare} {tools} {run}");
    }
    let tools = yaml_rust2::YamlLoader::load_from_str(&read(".github/actions/install-test-deps/action.yml")).unwrap().remove(0);
    let join = tools["runs"]["steps"].as_vec().unwrap().iter().find(|step| step["uses"].as_str() == Some("./.github/actions/chromium")).expect("the tools join the install");
    assert_eq!(join["with"]["mode"].as_str(), Some("join"));
    assert!(join["if"].as_str().unwrap().contains("'playwright'"));
}

#[test]
fn given_a_background_install_of_chromium_when_it_is_joined_then_its_failure_stops_the_job_and_a_cold_runner_seeds() {
    // Given the join step of the Chromium action
    let action = yaml_rust2::YamlLoader::load_from_str(&read(".github/actions/chromium/action.yml")).unwrap().remove(0);
    let join = action["runs"]["steps"].as_vec().unwrap().iter().find(|step| step["name"].as_str() == Some("Chromium starts")).unwrap()["run"].as_str().unwrap().to_string();
    // And a background install that passed, one that failed, and none
    for (install, expected_ok, seeds, checks) in [(Some("0"), true, 0, 1), (Some("1"), false, 0, 0), (None, true, 1, 1)] {
        let runner = Install::new(false);
        let temp = runner.home.join("temp");
        std::fs::create_dir_all(&temp).unwrap();
        if let Some(code) = install {
            for (name, text) in [("chromium-run.sh", ""), ("chromium.log", "the install log\n"), ("chromium.rc", code)] {
                std::fs::write(temp.join(name), text).unwrap();
            }
        }

        // When it is joined
        let (ok, calls) = runner.bash(&["-eo", "pipefail", "-c", &join], &[("RUNNER_TEMP", temp.to_str().unwrap()), ("GITHUB_WORKSPACE", repo_root().to_str().unwrap())]);

        // Then only a passed or a seeded install reaches the browser check
        assert_eq!(ok, expected_ok, "{install:?} {calls:?}");
        assert_eq!(count(&calls, "--with-deps"), seeds, "{install:?} {calls:?}");
        assert_eq!(count(&calls, "node --input-type=module"), checks, "{install:?} {calls:?}");
    }
}

#[test]
fn given_a_hosted_job_when_cache_is_configured_then_both_layers_use_blobs() {
    // Given the composite action and a runner home
    let source = read(".github/actions/configure-nx-cache/action.yml");
    let yaml = yaml_rust2::YamlLoader::load_from_str(&source).unwrap();
    let steps = yaml[0]["runs"]["steps"].as_vec().unwrap();
    let write = steps.iter().find(|step| step["name"].as_str() == Some("Write the cache driver config for wf")).unwrap()["run"].as_str().unwrap();
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".config/wf/cache.json");
    let run = |required: &str, login: &str| {
        waits::output(std::process::Command::new("bash").args(["-eo", "pipefail", "-c", write])
            .env("HOME", home.path()).env("AZURE_REQUIRED", required).env("AZURE_LOGIN", login), std::time::Duration::from_secs(30)).unwrap()
    };

    // When the profile needs Azure and login fails, Then work cannot start
    assert!(!run("true", "failure").status.success());
    assert!(!config.exists());

    // When the enabled profile needs no login, Then both runners use the shared cache
    let result = run("false", "skipped");
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(config).unwrap()).unwrap();
    assert_eq!(written, serde_json::json!({"nx": {"driver": "blob"}, "sccache": "blob"}));
}

struct Install {
    _scratch: tempfile::TempDir,
    home: std::path::PathBuf,
    stubs: std::path::PathBuf,
}

impl Install {
    fn new(with_deb: bool) -> Self {
        let scratch = tempfile::tempdir().expect("a scratch dir");
        let (home, stubs) = (scratch.path().join("home"), scratch.path().join("stubs"));
        std::fs::create_dir_all(&stubs).unwrap();
        std::fs::create_dir_all(home.join("playwright-debs")).unwrap();
        if with_deb {
            std::fs::write(home.join("playwright-debs/libx.deb"), "").unwrap();
        }
        let log = "echo \"$(basename \"$0\") $*\" >> \"$HOME/calls\"\n".to_string();
        let stubs_text = [
            ("pnpm", format!("{log}case \"$*\" in *--with-deps*) [ \"${{SEED_FAILS:-0}}\" != 1 ];; *'node --input-type=module'*) [ \"${{LAUNCH_FAILS:-0}}\" != 1 ];; *) exit 2;; esac\n")),
            ("apt-get", format!("{log}[ \"${{APT_FAILS:-0}}\" != 1 ]\n")),
            ("timeout", "shift 3; exec \"$@\"\n".to_string()),
            ("sudo", "exec \"$@\"\n".to_string()),
            ("tee", format!("{log}cat > /dev/null\n")),
            ("rm", log),
        ];
        for (name, body) in stubs_text {
            let path = stubs.join(name);
            std::fs::write(&path, format!("#!/bin/bash\n{body}")).unwrap();
            std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }
        Self { _scratch: scratch, home, stubs }
    }

    fn run(&self, mode: &str, env: &[(&str, &str)]) -> (bool, Vec<String>) {
        self.bash(&[".github/actions/chromium/install.sh", mode], env)
    }

    fn bash(&self, args: &[&str], env: &[(&str, &str)]) -> (bool, Vec<String>) {
        let path = format!("{}:/usr/bin:/bin", self.stubs.display());
        let output = std::process::Command::new("/bin/bash").args(args)
            .current_dir(repo_root()).env_clear().env("PATH", path).env("HOME", &self.home).envs(env.iter().copied())
            .output().expect("bash runs");
        let tool_calls = std::fs::read_to_string(self.home.join("calls")).unwrap_or_default();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let calls = tool_calls.lines().chain(stdout.lines()).map(str::to_string).collect();
        (output.status.success(), calls)
    }
}

fn count(calls: &[String], needle: &str) -> usize {
    calls.iter().filter(|c| c.contains(needle)).count()
}

#[test]
fn given_an_exact_restore_when_installing_chromium_then_apt_uses_the_archive_and_the_check_launches_it_headless() {
    // Given a fresh runner with restored packages
    let hit = Install::new(true);
    // When the exact restore is installed
    let (ok, _) = hit.run("restore", &[]);
    // And the browser is checked
    let (starts, calls) = hit.run("check", &[]);
    // Then APT read the restored archive offline and Playwright launched the browser
    assert!(ok && starts, "{calls:?}");
    assert!(calls[0].contains(&format!("Dir::Cache::Archives={}/playwright-debs", hit.home.display())));
    assert!(calls[0].contains("--no-download"));
    assert!(calls[0].contains("playwright-debs/libx.deb"));
    assert!(calls[1].contains("node --input-type=module"));
    assert_eq!(count(&calls, "chromium.launch({ headless: true })"), 1);
    assert_eq!(count(&calls, "--with-deps"), 0);
    assert_eq!(count(&calls, "tee"), 0);
}

#[test]
fn given_an_unusable_exact_restore_when_installing_chromium_then_the_job_stops() {
    // Given an empty archive, rejected archives, or a headless browser that cannot launch
    for (with_deb, mode, env, apt_calls, launch_calls) in [
        (false, "restore", &[][..], 0, 0),
        (true, "restore", &[("APT_FAILS", "1")][..], 1, 0),
        (true, "check", &[("LAUNCH_FAILS", "1")][..], 0, 1),
    ] {
        // When the exact restore is installed or checked
        let (ok, calls) = Install::new(with_deb).run(mode, env);
        // Then it fails and never starts a seed
        assert!(!ok, "{calls:?}");
        assert_eq!(count(&calls, "--no-download"), apt_calls);
        assert_eq!(count(&calls, "node --input-type=module"), launch_calls);
        assert_eq!(count(&calls, "--with-deps"), 0);
        assert_eq!(count(&calls, "ci.playwright.install"), 0);
    }
}

#[test]
fn given_a_cold_runner_when_seeding_chromium_then_one_install_keeps_packages_and_cleans_up_apt_configuration() {
    // Given a cold runner whose seed either succeeds or fails
    for (env, expected_ok) in [(&[][..], true), (&[("SEED_FAILS", "1")][..], false)] {
        // When Chromium is seeded
        let (ok, calls) = Install::new(false).run("seed", env);
        // Then the seed runs once and removes its APT configuration
        assert_eq!(ok, expected_ok, "{calls:?}");
        assert_eq!(count(&calls, "tee /etc/apt/apt.conf.d/81ci-debs"), 1);
        assert_eq!(count(&calls, "--with-deps"), 1);
        assert_eq!(count(&calls, "rm -f /etc/apt/apt.conf.d/81ci-debs"), 1);
        assert_eq!(count(&calls, "--no-download"), 0);
    }
}

#[test]
fn every_bun_install_names_an_exact_version_so_no_run_lists_tags_through_the_github_api() {
    // Given every workflow and composite action in the repository
    let root = repo_root().join(".github");
    let mut files = vec![];
    let mut dirs = vec![root];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("a readable directory").flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "yml") {
                files.push(path);
            }
        }
    }

    // When each setup-bun step is read with the lines that follow it
    let mut steps = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a readable file");
        let lines: Vec<&str> = text.lines().collect();
        for (at, _) in lines.iter().enumerate().filter(|(_, l)| l.contains("uses: oven-sh/setup-bun@")) {
            steps += 1;
            let step = lines[at + 1..].iter().take_while(|l| !l.trim_start().starts_with("- ")).copied().collect::<Vec<_>>().join("\n");

            // Then it pins an exact x.y.z version (a range or latest resolves through the tag listing)
            let version = step.lines().find_map(|l| l.trim().strip_prefix("bun-version:")).map(str::trim).unwrap_or("");
            let exact = version.split('.').count() == 3 && version.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
            assert!(exact, "{} line {} pins bun-version {version:?}", file.display(), at + 1);
        }
    }
    assert!(steps >= 1, "the setup-bun steps were found: {steps}");
}
