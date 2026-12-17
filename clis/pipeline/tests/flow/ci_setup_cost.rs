//! The rules that keep the fixed cost before the first test down: what a run does not read, it does not fetch.
use crate::support::repo_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(repo_root().join(path)).unwrap_or_else(|e| panic!("{path} is readable: {e}"))
}

#[test]
fn given_playwright_and_a_runner_image_when_installing_chromium_then_the_exact_cache_selects_the_install_mode() {
    // Given the Playwright cache action, its install script, and the two places that install Chromium
    let action = read(".github/actions/playwright-cache/action.yml");
    let script = read(".github/actions/playwright-cache/install.sh");
    let deps = read(".github/actions/install-test-deps/action.yml");

    // When the cache lookup, restore, save and install call are read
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
    assert!(script.contains("Dir::Cache::Archives=$debs") && script.contains("--no-download"));
    // And install-test-deps restores, installs through the script and saves, with no copy of the install of its own
    let (r, i, s) = (deps.find("mode: restore").expect("restore"), deps.find("playwright-cache/install.sh").expect("install"), deps.find("mode: save").expect("save"));
    assert!(r < i && i < s);
    assert!(deps[r..s].contains("steps.playwright-cache.outputs.install-mode"));
    assert!(deps[r..s].contains("install.sh \"$PLAYWRIGHT_INSTALL_MODE\""));
    assert!(!deps.contains("install --with-deps"));
}

#[test]
fn the_browser_job_installs_chromium_beside_the_web_export_and_joins_it_before_its_tests() {
    // Given the e2e workflow
    let text = read(".github/workflows/e2e-tests.yml");

    // When the steps that start the install, build the export and join the install are located
    let start = text.find("name: Start the Chromium install").expect("a step starts the install");
    let export = text.find("name: Export the web app").expect("the export step");
    let join = text.find("- name: Chromium for the browser harness").expect("a step joins the install");
    let run = text.find("name: Run the e2e tests").expect("the run step");
    let apt = text.find("name: Install ffmpeg").expect("the apt step");

    // Then the install starts after the apt steps (the dpkg lock) and detaches before the export, and the join comes after the export and before the tests
    assert!(apt < start && start < export && export < join && join < run);
    let start_block = &text[start..export];
    assert!(start_block.contains("setsid nohup") && start_block.contains("chromium.rc") && start_block.contains("env -u RUNNER_TRACKING_ID"));
    let join_block = &text[join..run];
    assert!(join_block.contains("waits_until \"the Chromium install wrote its exit code\"") && !join_block.contains("pnpm --filter @lib/browser-client exec playwright install"));
    assert!(join_block.contains("wf cache nx -- pnpm exec nx run @tooling/browser-harness:build") && join_block.contains("wf browser stop"));
    // And the install is the cached one: the cache restores before the detached start, the browser harness job saves after the join (shard 1 only), and no copy of the install is left
    let restore = text.find("name: Start the Chromium install").and_then(|at| text[..at].rfind("playwright-cache")).expect("a restore before the start");
    assert!(restore < start && start_block.contains("playwright-cache/install.sh \"$PLAYWRIGHT_INSTALL_MODE\""));
    assert!(start_block.contains("steps.playwright-cache.outputs.install-mode"));
    let saved = &text[join..run];
    assert!(saved.contains("mode: save\n          save: ${{ inputs.shard == 1 }}"), "{saved}");
    assert_eq!(text.matches("playwright install --with-deps chromium").count(), 0);
}

#[test]
fn given_a_core_shard_with_half_day_rotation_when_utc_passes_noon_then_the_archive_key_changes() {
    // Given the real key step and a fixed UTC clock that can cross noon
    let source = read(".github/actions/sccache-cache/action.yml");
    let yaml = yaml_rust2::YamlLoader::load_from_str(&source).unwrap();
    let steps = yaml[0]["runs"]["steps"].as_vec().unwrap();
    let key = steps.iter().find(|step| step["id"].as_str() == Some("key")).unwrap()["run"].as_str().unwrap();
    let clock = r#"date() {
      case "$2" in
        '+%F') echo 2026-11-30 ;;
        '+%F-%p') echo "2026-11-30-$SLOT" ;;
        '+%G-W%V') echo 2026-W49 ;;
        *) return 1 ;;
      esac
    }"#;

    for (stage, rotation, slot, expected) in [
        ("flow-tests", "half-day", "AM", "2026-11-30-AM"),
        ("flow-tests", "half-day", "PM", "2026-11-30-PM"),
        ("flow-tests", "auto", "PM", "2026-11-30"),
        ("integration-tests", "auto", "PM", "2026-W49"),
    ] {
        // When the key step runs for the selected rotation
        let output = tempfile::NamedTempFile::new().unwrap();
        let result = std::process::Command::new("bash").args(["-e", "-c", &format!("{clock}\n{key}")])
            .env("STAGE", stage).env("ROTATION", rotation).env("SLOT", slot).env("GITHUB_OUTPUT", output.path()).output().unwrap();

        // Then it writes the expected archive period
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        assert_eq!(std::fs::read_to_string(output.path()).unwrap(), format!("period={expected}\n"));
    }
}

struct Install {
    scratch: tempfile::TempDir,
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
        Self { scratch, home, stubs }
    }

    fn run(&self, mode: &str, env: &[(&str, &str)]) -> (bool, Vec<String>) {
        let script = repo_root().join(".github/actions/playwright-cache/install.sh");
        let path = format!("{}:/usr/bin:/bin", self.stubs.display());
        let output = std::process::Command::new("/bin/bash").arg(script).arg(mode)
            .current_dir(self.scratch.path()).env_clear().env("PATH", path).env("HOME", &self.home).envs(env.iter().copied())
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
fn given_an_exact_restore_when_installing_chromium_then_apt_uses_the_archive_and_playwright_launches_headless() {
    // Given a fresh runner with restored packages
    let hit = Install::new(true);
    // When the exact restore is installed
    let (ok, calls) = hit.run("restore", &[]);
    // Then APT reads the restored archive offline before Playwright launches the browser
    assert!(ok, "{calls:?}");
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
    for (with_deb, env, apt_calls, launch_calls) in [
        (false, &[][..], 0, 0),
        (true, &[("APT_FAILS", "1")][..], 1, 0),
        (true, &[("LAUNCH_FAILS", "1")][..], 1, 1),
    ] {
        // When the exact restore is installed
        let (ok, calls) = Install::new(with_deb).run("restore", env);
        // Then the install fails at the relevant check and never starts a seed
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
        // Then the seed runs once, launches Chromium on success and removes its APT configuration
        assert_eq!(ok, expected_ok, "{calls:?}");
        assert_eq!(count(&calls, "tee /etc/apt/apt.conf.d/81ci-debs"), 1);
        assert_eq!(count(&calls, "--with-deps"), 1);
        assert_eq!(count(&calls, "node --input-type=module"), usize::from(expected_ok));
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
    assert!(steps >= 4, "the setup-bun steps were found: {steps}");
}
