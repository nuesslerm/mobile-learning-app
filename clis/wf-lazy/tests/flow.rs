//! The launcher against a doubled cargo: the double records its argv and writes a fake thin binary that prints its own.
use std::path::Path;
use std::process::{Command, Output};

const CACHE_BOOTSTRAP: &str = r#"#!/bin/sh
if [ "$1" = cache ] && [ "$2" = compiler ] && [ "$3" = -- ]; then
    shift 3
    export RUSTC_WRAPPER=sccache SCCACHE_WEBDAV_ENDPOINT=http://127.0.0.1:40321
    exec "$@"
fi
echo ran:build-cache "$*"
"#;

struct Bench {
    dir: tempfile::TempDir,
}

impl Bench {
    fn new(cargo_exit: i32) -> Bench {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        std::fs::create_dir_all(p.join("target/debug")).unwrap();
        std::fs::write(p.join("cache-bootstrap"), CACHE_BOOTSTRAP).unwrap();
        std::fs::write(p.join("target/.wf-compile-bootstrap"), CACHE_BOOTSTRAP).unwrap();
        Command::new("chmod").arg("+x").arg(p.join("target/.wf-compile-bootstrap")).status().unwrap();
        let script = format!(
            "#!/bin/bash\necho \"$*\" >> \"{log}\"\nprintf '%s' \"${{RUSTC_WRAPPER-}}\" > \"{log}.wrapper\"\nprintf '%s' \"${{CARGO_INCREMENTAL-}}\" > \"{log}.incremental\"\nprintf '%s' \"$PWD\" > \"{log}.cwd\"\nprintf '%s' \"${{CARGO_TARGET_DIR-}}\" > \"{log}.target\"\necho cargo-progress >&2\nif [ {exit} -ne 0 ]; then exit {exit}; fi\nwhile [ $# -gt 0 ]; do\n    if [ \"$1\" = --bin ]; then\n        bin=$2\n        if [ \"$bin\" = build-cache ]; then\n            cp \"{fixture}/cache-bootstrap\" \"{target}/debug/$bin\"\n        else\n            printf '#!/bin/sh\\necho ran:%s \"$*\"\\n' \"$bin\" > \"{target}/debug/$bin\"\n        fi\n        chmod +x \"{target}/debug/$bin\"\n    fi\n    shift\ndone\n",
            fixture = p.display(),
            log = p.join("cargo.log").display(),
            exit = cargo_exit,
            target = p.join("target").display(),
        );
        std::fs::write(p.join("cargo"), script).unwrap();
        Command::new("chmod").arg("+x").arg(p.join("cargo")).status().unwrap();
        Bench { dir }
    }

    fn command(&self, args: &[&str]) -> Command {
        let p: &Path = self.dir.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_wf-lazy"));
        command.args(args)
            .env("HOME", p)
            .env("WF_LAZY_CARGO", p.join("cargo"))
            .env("CARGO_TARGET_DIR", p.join("target"));
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn builds(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("cargo.log")).unwrap_or_default().lines().map(str::to_string).collect()
    }
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

#[test]
fn a_fresh_checkout_builds_the_cache_bridge_before_the_requested_binary() {
    // Given a checkout with no compiler cache bootstrap executable
    let b = Bench::new(0);
    let bootstrap = b.dir.path().join("target/.wf-compile-bootstrap");
    std::fs::remove_file(&bootstrap).unwrap();
    // When the launcher runs a knowledge command
    let out = b.run(&["knowledge", "--help"]);
    // Then it builds the cache bridge once and uses the installed bridge for the requested build
    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout(&out), "ran:knowledge knowledge --help");
    assert!(bootstrap.is_file());
    let builds = b.builds();
    assert_eq!(builds.len(), 2, "{builds:?}");
    assert!(builds[0].starts_with("build --locked -p build-cache --bin build-cache "), "{builds:?}");
    assert!(builds[1].starts_with("build --locked -p knowledge --bin knowledge "), "{builds:?}");
    assert_eq!(std::fs::read_to_string(b.dir.path().join("cargo.log.wrapper")).unwrap(), "sccache");
}

#[test]
fn the_launcher_does_not_compile_if_the_shared_cache_refuses_to_start() {
    // Given an installed compiler cache bridge that refuses the session
    let b = Bench::new(0);
    std::fs::write(b.dir.path().join("target/.wf-compile-bootstrap"), "#!/bin/sh\necho 'cache refused' >&2\nexit 23\n").unwrap();
    // When a command needs a build
    let out = b.run(&["knowledge", "--help"]);
    // Then the command propagates the cache failure before invoking Cargo
    assert_eq!(out.status.code(), Some(23));
    assert!(b.builds().is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cache refused"));
}

#[test]
fn a_compiler_daemon_cannot_hold_the_build_lock_after_cargo_exits() {
    // Given a cargo that starts a compiler daemon which outlives its build
    use std::io::Write;
    let bench = Bench::new(0);
    let home = bench.dir.path();
    let mut cargo = std::fs::OpenOptions::new().append(true).open(home.join("cargo")).unwrap();
    writeln!(cargo, "sleep 45 </dev/null >/dev/null 2>&1 &\necho \"$!\" > \"{}\"", home.join("target/compiler.pid").display()).unwrap();
    drop(cargo);

    // When the launcher has built and run the requested command, and the next caller takes the lock
    let out = bench.run(&["cache", "--help"]);
    assert!(out.status.success(), "{out:?}");
    let target = home.join("target");
    let daemon = std::fs::read_to_string(target.join("compiler.pid")).unwrap();
    let lock = std::fs::read_dir(&target).unwrap().flatten().map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|extension| extension == "lock")).unwrap();
    let next = Command::new("flock").arg("--nonblock").arg(lock).arg("true").status();
    let stopped = Command::new("kill").arg("-TERM").arg(daemon.trim()).status().unwrap();

    // Then the build lock is available while the compiler daemon is still alive
    assert!(stopped.success(), "the fixture daemon was alive");
    assert!(next.unwrap().success(), "a compiler daemon inherited the build lock");
}

#[test]
fn a_launcher_that_a_build_starts_runs_the_binary_that_is_there_instead_of_waiting_for_that_build() {
    // Given a build that starts the launcher again, as git does for the filter of a changed file when the build asks for its status
    use std::io::Write;
    let bench = Bench::new(0);
    let home = bench.dir.path();
    let earlier = home.join("target/debug/wf");
    std::fs::write(&earlier, "#!/bin/sh\necho earlier:wf \"$*\"\n").unwrap();
    Command::new("chmod").arg("+x").arg(&earlier).status().unwrap();
    let mut cargo = std::fs::OpenOptions::new().append(true).open(home.join("cargo")).unwrap();
    writeln!(cargo, "\"{}\" perf seal clean > \"{}\"", env!("CARGO_BIN_EXE_wf-lazy"), home.join("inner").display()).unwrap();
    drop(cargo);

    // When a command needs that build
    let out = waits::output(&mut bench.command(&["knowledge", "--help"]), std::time::Duration::from_secs(60)).expect("the launcher ends");

    // Then both ran, and only the outer one built
    assert_eq!(stdout(&out), "ran:knowledge knowledge --help", "{out:?}");
    assert_eq!(std::fs::read_to_string(home.join("inner")).unwrap().trim(), "earlier:wf perf seal clean");
    assert_eq!(bench.builds().len(), 1, "{:?}", bench.builds());
}

#[test]
fn the_launcher_builds_from_the_repo_root_through_the_shared_compiler_cache() {
    // Given a launcher started below the repository root, with no compiler wrapper in its environment
    let bench = Bench::new(0);
    let home = bench.dir.path();
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let toplevel = Command::new("git").args(["rev-parse", "--show-toplevel"]).current_dir(crate_dir).output().unwrap();
    let root = Path::new(String::from_utf8_lossy(&toplevel.stdout).trim()).canonicalize().unwrap();

    // When it builds the selected command
    let mut command = bench.command(&["cache", "--help"]);
    command.current_dir(crate_dir.join("src")).env_remove("RUSTC_WRAPPER").env_remove("CARGO_INCREMENTAL");
    let output = command.output().unwrap();

    // Then cargo runs at the repository root with the compiler shim’s wrapper and incremental compiles off
    assert!(output.status.success(), "{output:?}");
    let read = |suffix: &str| std::fs::read_to_string(home.join(format!("cargo.log.{suffix}"))).unwrap();
    assert_eq!(Path::new(&read("cwd")).canonicalize().unwrap(), root);
    assert_eq!((read("wrapper"), read("incremental")), ("sccache".to_string(), "0".to_string()));
}

#[test]
fn a_verb_with_a_thin_binary_builds_only_its_package_and_runs_it_with_the_same_arguments() {
    // Given no thin binary built
    let b = Bench::new(0);

    // When `rca ask hello` runs
    let out = b.run(&["rca", "ask", "hello"]);

    // Then cargo built the rca package's binary once and that binary ran with the arguments
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(stdout(&out), "ran:rca rca ask hello");
    let builds = b.builds();
    assert_eq!(builds.len(), 1);
    assert!(builds[0].starts_with("build --locked -p rca --bin rca --manifest-path "), "{builds:?}");
    assert!(!builds[0].contains("build-cache"), "{builds:?}");
}

#[test]
fn an_independent_verb_keeps_its_binary_when_called_with_program_options_or_as_help() {
    // Given a checkout launcher with a cold build directory
    let b = Bench::new(0);
    // When callers use top-level options or the help command
    for args in [
        ["--json", "knowledge", "index"].as_slice(),
        &["--frontend", "mla-tamagui", "knowledge", "rank", "file"],
        &["--frontend=mla-tamagui", "knowledge", "rank", "file"],
        &["help", "knowledge"],
    ] {
        let out = b.run(args);
        // Then only that verb's binary runs with the original arguments
        assert!(out.status.success(), "{out:?}");
        assert_eq!(stdout(&out), format!("ran:knowledge {}", args.join(" ")));
    }
    assert!(b.builds().iter().all(|l| l.starts_with("build --locked -p knowledge --bin knowledge ")));
}

#[test]
fn two_verbs_of_one_crate_share_its_binary_and_a_verb_of_another_crate_builds_another() {
    // Given a bench
    let b = Bench::new(0);

    // When a ship, a vm and a lib verb run
    let ship = b.run(&["ship", "--help"]);
    let vm = b.run(&["vm", "net"]);
    let lib = b.run(&["lib", "release"]);

    // Then ship and vm ran the deploy binary and lib ran wf-lib
    assert_eq!((stdout(&ship), stdout(&vm), stdout(&lib)), ("ran:deploy ship --help".into(), "ran:deploy vm net".into(), "ran:wf-lib lib release".into()));
    let packages: Vec<String> = b.builds().iter().map(|l| l.split(' ').nth(3).unwrap().to_string()).collect();
    assert_eq!(packages, vec!["deploy", "deploy", "wf-lib"]);
}

#[test]
fn a_verb_no_thin_binary_serves_and_help_run_the_full_router() {
    // Given a bench
    let b = Bench::new(0);

    // When an unlisted verb and `--help` run
    let check = b.run(&["check"]);
    let help = b.run(&["--help"]);

    // Then both built and ran the full `wf` package
    assert_eq!((stdout(&check), stdout(&help)), ("ran:wf check".into(), "ran:wf --help".into()));
    assert!(b.builds().iter().all(|l| l.starts_with("build --locked -p wf --bin wf ")), "{:?}", b.builds());
}

#[test]
fn a_build_that_succeeds_shows_none_of_cargos_output() {
    // Given a cargo that reports progress on stderr
    let b = Bench::new(0);

    // When a verb runs
    let out = b.run(&["knowledge", "search", "x"]);

    // Then only the verb's own output reaches the caller
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    assert_eq!(stdout(&out), "ran:knowledge knowledge search x");
}

#[test]
fn a_failed_build_exits_with_cargos_code_names_the_command_and_runs_no_verb() {
    // Given a cargo that fails with 101
    let b = Bench::new(101);

    // When a verb runs
    let out = b.run(&["knowledge", "search", "x"]);

    // Then the launcher exits 101, prints the command to rerun and ran nothing
    assert_eq!(out.status.code(), Some(101));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("rerun it with:") && err.contains("cargo-progress"), "{err}");
    assert_eq!(stdout(&out), "");
}

#[test]
fn every_verb_of_the_table_is_served_by_its_crate_and_its_binary_exists_there() {
    // Given the table of the launcher and the crates of this workspace
    let clis = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let table = include_str!("../src/main.rs");
    let rows: Vec<(String, String, String)> = table
        .lines()
        .filter_map(|l| l.trim().strip_prefix("(\"").and_then(|r| r.strip_suffix("\"),")))
        .map(|r| r.split("\", \"").map(str::to_string).collect::<Vec<_>>())
        .filter(|p| p.len() == 3)
        .map(|p| (p[0].clone(), p[1].clone(), p[2].clone()))
        .collect();
    assert!(rows.len() >= 14, "{rows:?}");

    for (verb, package, bin) in rows {
        // When the crate's manifest and command table are read
        let dir = std::fs::read_dir(clis)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .flat_map(|d| std::iter::once(d.clone()).chain(std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path())))
            .find(|d| std::fs::read_to_string(d.join("Cargo.toml")).is_ok_and(|m| m.contains(&format!("name = \"{package}\"\n"))))
            .unwrap_or_else(|| panic!("no crate named {package}"));
        let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        let commands: String = ["src", "src/infrastructure", "src/domain", "src/bin"].iter().flat_map(|d| std::fs::read_dir(dir.join(d)).into_iter().flatten().flatten()).filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect();

        // Then it names the binary and serves the verb
        assert!(manifest.contains(&format!("name = \"{bin}\"")), "{package} has no binary {bin}");
        assert!(commands.contains(&format!("(\"{verb}\", ")) || commands.contains(&format!("== \"{verb}\"")), "{package} does not serve {verb}");
    }
}

fn ran(b: &Bench, args: &[&str]) -> String {
    stdout(&b.run(args))
}

#[test]
fn the_gates_that_need_only_the_checkout_run_the_pipeline_binary() {
    // Given a bench
    let b = Bench::new(0);

    // When the staged, budget and dead-refs gates run, alone and with their own options
    let ran: Vec<String> = [
        vec!["check", "--staged"],
        vec!["check", "--budget", "--strict"],
        vec!["check", "--dead-refs"],
        vec!["check", "--dead-refs", "--staged"],
        vec!["check", "--staged", "--dead-refs"],
    ]
    .iter()
    .map(|a| ran(&b, a))
    .collect();

    // Then each ran the pipeline package's binary with the same words
    assert_eq!(
        ran,
        vec![
            "ran:pipeline check --staged",
            "ran:pipeline check --budget --strict",
            "ran:pipeline check --dead-refs",
            "ran:pipeline check --dead-refs --staged",
            "ran:pipeline check --staged --dead-refs",
        ]
    );
    assert!(b.builds().iter().all(|l| l.starts_with("build --locked -p pipeline --bin pipeline ")), "{:?}", b.builds());
}

#[test]
fn a_gate_combined_with_a_flag_only_the_router_reads_runs_the_full_router() {
    // Given a bench
    let b = Bench::new(0);

    // When combined or router-only shapes run
    let shapes: Vec<Vec<&str>> = vec![
        vec!["check", "--dead-refs", "--budget"],
        vec!["check", "--dead-refs", "--dead-refs"],
        vec!["check", "--staged", "--health"],
        vec!["check", "--budget", "--visual", "x.png"],
        vec!["check", "--staged", "--drift"],
        vec!["check", "--staged", "--deployed", "abc"],
        vec!["check", "--staged", "--arch"],
        vec!["check", "--staged", "--dry-run"],
        vec!["check", "--health"],
        vec!["check", "--arch"],
        vec!["check", "--drift"],
        vec!["check", "--deployed", "abc"],
        vec!["check", "--help"],
    ];

    // Then every one ran the `wf` package, never the thin pipeline
    for shape in shapes {
        let out = ran(&b, &shape);
        assert_eq!(out, format!("ran:wf {}", shape.join(" ")), "{shape:?}");
    }
}

#[test]
fn secret_agent_config_and_flow_run_their_own_thin_binaries_with_the_same_words() {
    // Given a bench
    let b = Bench::new(0);

    // When a secret, an agent-config and an unpublished flow verb run
    let out: Vec<String> = [vec!["secret", "list"], vec!["agent-config", "sync", "--check"], vec!["flow", "--json", "x.flow.test.tsx"]].iter().map(|a| ran(&b, a)).collect();

    // Then each ran the binary of its own crate
    assert_eq!(out, vec!["ran:secrets secret list", "ran:agent-config agent-config sync --check", "ran:harness-flow flow --json x.flow.test.tsx"]);
    let packages: Vec<String> = b.builds().iter().map(|l| l.split(' ').nth(3).unwrap().to_string()).collect();
    assert_eq!(packages, vec!["secrets", "agent-config-sync", "harness-flow"]);
}

#[test]
fn secret_login_and_a_published_flow_run_the_full_router() {
    // Given a bench
    let b = Bench::new(0);

    // When the shapes only the router serves run
    let shapes: Vec<Vec<&str>> = vec![vec!["secret", "login", "listener"], vec!["flow", "x.flow.test.tsx", "--publish"]];

    // Then both ran the `wf` package
    for shape in shapes {
        assert_eq!(ran(&b, &shape), format!("ran:wf {}", shape.join(" ")), "{shape:?}");
    }
}

#[test]
fn the_target_dir_reaches_cargo_as_a_flag_and_not_as_an_environment_variable() {
    // Given a checkout whose caller exports CARGO_TARGET_DIR, as the hooks and shells here do
    let bench = Bench::new(0);
    let home = bench.dir.path();

    // When the launcher builds a verb's binary
    let out = bench.run(&["cache", "--help"]);
    assert!(out.status.success(), "{out:?}");

    // Then cargo gets the directory as `--target-dir` and no CARGO_TARGET_DIR, so a compiler cache keys every checkout alike
    let log = std::fs::read_to_string(home.join("cargo.log")).unwrap();
    assert!(log.contains(&format!("--target-dir {}", home.join("target").display())), "{log}");
    assert_eq!(std::fs::read_to_string(home.join("cargo.log.target")).unwrap(), "");
}

#[test]
fn the_launcher_runs_a_copy_of_the_built_binary_that_a_later_build_cannot_replace() {
    // Given a launcher that has built and run a verb's binary once
    let bench = Bench::new(0);
    let home = bench.dir.path();
    let first = bench.run(&["cache", "--help"]);
    assert!(first.status.success(), "{first:?}");

    // When a later build removes and re-creates the binary under debug/, as cargo does on every run
    std::fs::remove_file(home.join("target/debug/build-cache")).unwrap();
    let second = bench.run(&["cache", "--help"]);

    // Then the launcher still ran a copy kept under lazy/, and only one copy of the binary is kept
    assert!(second.status.success(), "{second:?}");
    let copies = std::fs::read_dir(home.join("target/lazy")).unwrap().flatten().count();
    assert_eq!(copies, 1);
}
