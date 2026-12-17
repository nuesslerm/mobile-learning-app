//! The rules that keep the fixed cost before the first test down: what a run does not read, it does not fetch.
use crate::support::repo_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(repo_root().join(path)).unwrap_or_else(|e| panic!("{path} is readable: {e}"))
}

#[test]
fn chromium_and_its_system_packages_come_from_a_cache_keyed_by_version_and_image_with_the_mirror_as_the_fallback() {
    // Given the Playwright cache action, its install script, and the two places that install Chromium
    let action = read(".github/actions/playwright-cache/action.yml");
    let script = read(".github/actions/playwright-cache/install.sh");
    let deps = read(".github/actions/install-test-deps/action.yml");

    // When the action's key, restore and save and the script's two paths are read
    let key = action.find("id: key").expect("a step keys the cache");
    let restore = action.find("name: Restore Chromium and the system packages").expect("the restore step");
    let save = action.find("name: Save the Playwright cache").expect("the save step");

    // Then the key names the Playwright version and the runner image, and a runner with no image version gets no key
    assert!(key < restore && restore < save);
    assert!(action.contains("playwright-$version-$ImageVersion-"));
    assert!(action.contains("[ -n \"${ImageVersion:-}\" ] || exit 0"));
    // And APT resolves the local archive before the bounded mirror path is needed.
    let offline = "apt-get -y --no-install-recommends --no-remove --no-download install";
    assert!(script.find(offline).unwrap() < script.find("install --with-deps chromium").unwrap());
    assert!(!script.contains("dpkg -i"));
    assert!(script.contains("timeout -k 10 150") && script.contains("Keep-Downloaded-Packages"));
    // And a save happens only after a miss that left the packages and the browser, and the saved tree carries no marker
    assert!(action.contains("[ \"$HIT\" != true ] || exit 0"));
    assert!(action.contains("rm -f \"$HOME\"/.cache/ms-playwright/.installed-*"));
    assert!(action.contains("steps.prep.outputs.save == 'true'"));
    // And install-test-deps restores, installs through the script and saves, with no copy of the install of its own
    let (r, i, s) = (deps.find("mode: restore").expect("restore"), deps.find("playwright-cache/install.sh").expect("install"), deps.find("mode: save").expect("save"));
    assert!(r < i && i < s);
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
    assert!(join_block.contains("@tooling/browser-harness run build") && join_block.contains("wf browser stop"));
    // And the install is the cached one: the cache restores before the detached start, the browser harness job saves after the join (shard 1 only), and no copy of the install is left
    let restore = text.find("name: Start the Chromium install").and_then(|at| text[..at].rfind("playwright-cache")).expect("a restore before the start");
    assert!(restore < start && start_block.contains("playwright-cache/install.sh"));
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
    home: std::path::PathBuf,
    stubs: std::path::PathBuf,
}

impl Install {
    fn new(with_deb: bool, with_marker: bool) -> Self {
        let root = tempfile::tempdir().expect("a scratch dir").keep();
        let (home, stubs) = (root.join("home"), root.join("stubs"));
        std::fs::create_dir_all(&stubs).unwrap();
        std::fs::create_dir_all(home.join("playwright-debs")).unwrap();
        std::fs::create_dir_all(home.join(".cache/ms-playwright")).unwrap();
        if with_deb {
            std::fs::write(home.join("playwright-debs/libx.deb"), "").unwrap();
        }
        if with_marker {
            std::fs::write(home.join(".cache/ms-playwright/.installed-_ersion_1.2.3"), "").unwrap();
        }
        // authored doubles of the tools the script calls: each logs its call, and pnpm and apt-get fail on request; none touches the machine's apt or sources
        let log = "echo \"$(basename \"$0\") $*\" >> \"$HOME/calls\"\n".to_string();
        let stubs_text = [
            ("pnpm", format!("{log}case \"$*\" in *--version*) echo 'Version 1.2.3';; *--with-deps*) n=$(cat \"$HOME/n\" 2>/dev/null || echo 0); echo $((n+1)) > \"$HOME/n\"; [ \"$n\" -ge \"${{FAIL_WITH_DEPS:-0}}\" ];; esac\n")),
            ("apt-get", format!("{log}[ \"${{APT_FAILS:-0}}\" != 1 ]\n")),
            ("dpkg", log.clone()),
            ("timeout", "shift 3; exec \"$@\"\n".to_string()),
            ("sudo", "exec \"$@\"\n".to_string()),
            ("tee", format!("{log}cat > /dev/null\n")),
            ("sed", log.clone()),
            ("pkill", log),
        ];
        for (name, body) in stubs_text {
            let path = stubs.join(name);
            std::fs::write(&path, format!("#!/bin/bash\n{body}")).unwrap();
            std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }
        Self { home, stubs }
    }

    fn run(&self, env: &[(&str, &str)]) -> (bool, Vec<String>, bool) {
        let script = repo_root().join(".github/actions/playwright-cache/install.sh");
        let path = format!("{}:/usr/bin:/bin", self.stubs.display());
        let output = std::process::Command::new("/bin/bash").arg(script).env_clear().env("PATH", path).env("HOME", &self.home).envs(env.iter().copied())
            .output().expect("bash runs");
        let tool_calls = std::fs::read_to_string(self.home.join("calls")).unwrap_or_default();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let calls = tool_calls.lines().chain(stdout.lines()).map(str::to_string).collect();
        (output.status.success(), calls, self.home.join(".cache/ms-playwright/.installed-_ersion_1.2.3").exists())
    }
}

fn count(calls: &[String], needle: &str) -> usize {
    calls.iter().filter(|c| c.contains(needle)).count()
}

#[test]
fn an_installed_chromium_is_left_alone_and_a_restored_cache_installs_through_apt_without_the_full_install() {
    // Given a machine whose marker says the install is done
    let done = Install::new(true, true);
    // When the script runs
    let (ok, calls, _) = done.run(&[]);
    // Then it does nothing but ask the Playwright version
    assert!(ok && count(&calls, "apt-get") == 0 && count(&calls, "--with-deps") == 0, "{calls:?}");

    // Given a restored cache with .deb files and no marker
    let hit = Install::new(true, false);
    // When the script runs
    let (ok, calls, marker) = hit.run(&[]);
    // Then APT installs the files, only the browser is fetched (no --with-deps, no apt configuration), and the marker is written
    assert!(ok && marker, "{calls:?}");
    assert_eq!(count(&calls, "apt-get -y"), 1);
    assert_eq!(count(&calls, "--no-download"), 1);
    assert_eq!(count(&calls, "--with-deps"), 0);
    assert_eq!(count(&calls, "tee"), 0);
}

#[test]
fn a_cached_install_that_fails_falls_back_to_the_mirror_and_a_stalled_mirror_is_retried_on_another_one_up_to_three_times() {
    // Given an incomplete .deb archive that APT refuses
    let broken = Install::new(true, false);
    // When the script runs
    let (ok, calls, marker) = broken.run(&[("APT_FAILS", "1")]);
    // Then the mirror path installs once, keeps the downloads (the apt configuration is written) and writes the marker
    assert!(ok && marker, "{calls:?}");
    assert_eq!(count(&calls, "--no-download"), 1);
    assert_eq!(count(&calls, "--with-deps"), 1);
    assert_eq!(count(&calls, "tee"), 1);

    // Given a cold machine whose first two mirror tries fail
    let cold = Install::new(false, false);
    // When the script runs
    let (ok, calls, marker) = cold.run(&[("FAIL_WITH_DEPS", "2")]);
    // Then the third try installs, and the sources moved to a new mirror after each failure
    assert!(ok && marker, "{calls:?}");
    assert_eq!(count(&calls, "--with-deps"), 3);
    assert_eq!(count(&calls, "pkill"), 4, "each failure kills the stuck apt and dpkg");
    assert_eq!(count(&calls, "playwright: switching the apt sources"), 2);

    // Given a cold machine whose mirror never answers
    let dead = Install::new(false, false);
    // When the script runs
    let (ok, calls, marker) = dead.run(&[("FAIL_WITH_DEPS", "9")]);
    // Then it gives up after three tries and leaves no marker
    assert!(!ok && !marker, "{calls:?}");
    assert_eq!(count(&calls, "--with-deps"), 3);
    assert_eq!(count(&calls, "pkill"), 6);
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
