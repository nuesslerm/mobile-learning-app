//! `wf-lazy <verb> ...`: runs the thin binary of the verb's crate, built on first use, and the full `wf` for any other word. The build is
//! cargo's own freshness check (about 0.3 s when current), under a lock so two first calls build once.
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};

/// verb, package, binary: the verbs whose crate ships a thin binary that serves them like the router does.
pub const TABLE: &[(&str, &str, &str)] = &[
    ("rca", "rca", "rca"),
    ("knowledge", "knowledge", "knowledge"),
    ("fixtures", "wf-fixtures", "wf-fixtures"),
    ("lib", "wf-lib", "wf-lib"),
    ("bench", "wf-bench", "wf-bench"),
    ("cache", "build-cache", "build-cache"),
    ("bucket", "build-cache", "build-cache"),
    ("ship", "deploy", "deploy"),
    ("vm", "deploy", "deploy"),
    ("secret", "secrets", "secrets"),
    ("agent-config", "agent-config-sync", "agent-config"),
    ("flow", "harness-flow", "harness-flow"),
    ("conductor-serve", "conductor-serve", "conductor-serve"),
    ("orca-serve", "orca-serve", "orca-serve"),
    ("t3", "t3-serve", "t3-serve"),
    ("exec", "rca-exec", "rca-exec"),
    ("mimic", "wf-mimic", "wf-mimic"),
];

/// Shapes of a tabled verb that only the router serves: `secret login` (the login capture), `bucket state` (the CI database) and `flow --publish` (the bucket client).
fn router_only(verb: &str, rest: &[String]) -> bool {
    match verb {
        "secret" => rest.first().is_some_and(|a| a == "login"),
        "bucket" => rest.first().is_some_and(|a| a == "state"),
        "flow" => rest.iter().any(|a| a == "--publish"),
        _ => false,
    }
}

/// The `check` shapes the pipeline crate's thin binary serves like the router: a gate mode of its own and none of the router-only ones.
/// `--dead-refs` is served alone or with `--staged` only, exactly as the router reads it.
fn check_is_thin(rest: &[String]) -> bool {
    const ROUTER_ONLY: &[&str] = &["--health", "--visual", "--drift", "--deployed", "--arch", "--dry-run"];
    const GATES: &[&str] = &["--staged", "--budget", "--unused-workspace-deps", "--unused-deps", "--workspace-crossings", "--ts-packages", "--library-versions", "--db-drift", "--hook-launcher", "--build-cache", "--waits", "--tool-names", "--complexity", "--layout"];
    if rest.iter().any(|a| ROUTER_ONLY.contains(&a.as_str())) {
        return false;
    }
    if rest.iter().any(|a| a == "--dead-refs") {
        let others: Vec<&str> = rest.iter().map(String::as_str).filter(|a| *a != "--dead-refs").collect();
        return rest.iter().filter(|a| *a == "--dead-refs").count() == 1 && (others.is_empty() || others == ["--staged"]);
    }
    rest.iter().any(|a| GATES.contains(&a.as_str()))
}

fn command_words(mut args: &[String]) -> &[String] {
    while let Some((first, rest)) = args.split_first() {
        args = match first.as_str() {
            "--json" => rest,
            "--frontend" if !rest.is_empty() => &rest[1..],
            option if option.starts_with("--frontend=") => rest,
            _ => break,
        };
    }
    args
}

fn target_of(args: &[String]) -> (&'static str, &'static str) {
    let args = command_words(args);
    if let [help, verb] = args {
        if help == "help" {
            return table_target(verb);
        }
    }
    match args.first().map(String::as_str) {
        Some("check") if check_is_thin(&args[1..]) => ("pipeline", "pipeline"),
        Some(verb) if router_only(verb, &args[1..]) => ("wf", "wf"),
        Some(verb) => table_target(verb),
        None => ("wf", "wf"),
    }
}

fn table_target(verb: &str) -> (&'static str, &'static str) {
    TABLE.iter().find(|(v, _, _)| *v == verb).map_or(("wf", "wf"), |(_, package, bin)| (package, bin))
}

fn repo_root() -> PathBuf {
    let out = waits::output(Command::new("git").args(["rev-parse", "--show-toplevel"]), std::time::Duration::from_secs(300)).ok().filter(|o| o.status.success());
    out.map_or_else(|| PathBuf::from("."), |o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
}

/// A copy of the built binary that no later build touches. Cargo removes and re-creates `debug/<bin>` on every run, even a fresh one, so a process starting that path at that instant fails with ENOENT or stalls in the loader.
fn private_copy(target: &std::path::Path, bin: &str) -> std::io::Result<PathBuf> {
    let built = target.join("debug").join(bin);
    let meta = std::fs::metadata(&built)?;
    let stamp = meta.modified()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = target.join("lazy");
    std::fs::create_dir_all(&dir)?;
    let name = format!("{bin}-{}-{stamp}", meta.len());
    let copy = dir.join(&name);
    if !copy.is_file() {
        let tmp = dir.join(format!(".{name}.{}", std::process::id()));
        std::fs::copy(&built, &tmp)?;
        std::fs::rename(&tmp, &copy)?;
        for entry in std::fs::read_dir(&dir)?.flatten() {
            let other = entry.file_name().to_string_lossy().into_owned();
            if other.starts_with(&format!("{bin}-")) && other != name {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(copy)
}

/// The directory being built into, set for all a build starts. The build asks git for the state of the checkout, and git may answer through a filter that is `wf-lazy` again: that one would wait for the build it belongs to.
const BUILDING: &str = "WF_LAZY_BUILDING";

fn build(command: &mut Command, root: &Path, target: &Path, log_path: &Path) {
    command.current_dir(root).env("CARGO_INCREMENTAL", "0").env(BUILDING, target).env_remove("CARGO_TARGET_DIR");
    if let Ok(log) = std::fs::File::create(log_path) {
        command.stdout(Stdio::null()).stderr(log);
    }
    match waits::status(command, std::time::Duration::from_secs(1800)) {
        Ok(status) if status.success() => {}
        Ok(status) => {
            eprint!("{}", std::fs::read_to_string(log_path).unwrap_or_default());
            let args = command.get_args().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>().join(" ");
            eprintln!("wf-lazy: the build failed; rerun it with: {} {args}", command.get_program().to_string_lossy());
            exit(status.code().unwrap_or(1));
        }
        Err(error) => {
            eprintln!("wf-lazy: cannot run {}: {error}", command.get_program().to_string_lossy());
            exit(2);
        }
    }
}

fn install_cache_bootstrap(target: &Path, bootstrap: &Path) -> std::io::Result<()> {
    let binary = target.join("debug/build-cache");
    let metadata = binary.metadata()?;
    let modified = metadata.modified()?;
    if bootstrap.metadata().is_ok_and(|installed| installed.len() == metadata.len() && installed.modified().ok() == Some(modified)) {
        return Ok(());
    }
    let pending = target.join(format!(".wf-compile-bootstrap-{}", std::process::id()));
    std::fs::copy(binary, &pending)?;
    std::fs::File::open(&pending)?.set_times(std::fs::FileTimes::new().set_modified(modified))?;
    std::fs::rename(pending, bootstrap)
}

fn bootstrap_error(error: std::io::Error) -> ! {
    eprintln!("wf-lazy: cannot prepare the compiler cache bootstrap: {error}");
    exit(2);
}

/// Builds `bin` when it is not current. The lock it returns keeps the next build from replacing the binary.
fn build_current(root: &Path, target: &Path, package: &str, bin: &str) -> std::fs::File {
    let cargo = std::env::var("WF_LAZY_CARGO").unwrap_or_else(|_| "cargo".to_string());
    // The target dir goes as a flag: the compiler cache hashes every CARGO_* variable into its key, so a per-checkout CARGO_TARGET_DIR would give each worktree its own keys and no hits.
    let manifest = root.join("clis/Cargo.toml").display().to_string();
    let target_arg = target.display().to_string();
    let cargo_args = |package, bin| ["build", "--locked", "-p", package, "--bin", bin, "--manifest-path", &manifest, "--target-dir", &target_arg];
    let _ = std::fs::create_dir_all(target);
    // The lock file is opened close-on-exec, so a compiler daemon cargo starts cannot keep the lock after the build.
    let lock = std::fs::OpenOptions::new().create(true).append(true).open(target.join(".wf-lazy-build.lock")).and_then(|file| file.lock().map(|()| file));
    let lock = match lock {
        Ok(lock) => lock,
        Err(e) => {
            eprintln!("wf-lazy: cannot take the build lock: {e}");
            exit(2);
        }
    };
    let log_path = target.join(".wf-lazy-build.log");
    let bootstrap = target.join(".wf-compile-bootstrap");
    if !bootstrap.try_exists().unwrap_or_else(|error| bootstrap_error(error)) {
        // The native cache bridge is the one build needed before a new checkout can reach the shared compiler cache.
        build(Command::new(&cargo).args(cargo_args("build-cache", "build-cache")), root, target, &log_path);
        install_cache_bootstrap(target, &bootstrap).unwrap_or_else(|error| bootstrap_error(error));
    }
    let mut command = Command::new(&bootstrap);
    command.args(["cache", "compiler", "--", &cargo]).args(cargo_args(package, bin));
    build(&mut command, root, target, &log_path);
    if package == "build-cache" {
        install_cache_bootstrap(target, &bootstrap).unwrap_or_else(|error| bootstrap_error(error));
    }
    lock
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (package, bin) = target_of(&args);
    let root = repo_root();
    let building = std::env::var_os(BUILDING);
    let target = building.clone().or_else(|| std::env::var_os("CARGO_TARGET_DIR")).map_or_else(|| root.join("clis/target"), |dir| root.join(dir));
    let lock = building.is_none().then(|| build_current(&root, &target, package, bin));
    let run = private_copy(&target, bin).unwrap_or_else(|error| {
        eprintln!("wf-lazy: cannot stage {bin}: {error}");
        exit(2);
    });
    drop(lock);
    let mut command = Command::new(run);
    if bin == "rca" {
        if let Ok(launcher) = std::env::current_exe() {
            command.env("WF_RCA_LOCAL_LAUNCHER", launcher);
        }
    }
    let err = command.args(&args).exec();
    eprintln!("wf-lazy: cannot run {bin}: {err}");
    exit(2);
}
