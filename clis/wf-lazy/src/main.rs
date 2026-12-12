//! `wf-lazy <verb> ...`: runs the thin binary of the verb's crate, built on first use, and the full `wf` for any other word. The build is
//! cargo's own freshness check (about 0.3 s when current), under a lock so two first calls build once.
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{exit, Command, Stdio};

/// verb, package, binary: the verbs whose crate ships a thin binary that serves them like the router does.
pub const TABLE: &[(&str, &str, &str)] = &[
    ("rca", "rca", "rca"),
    ("knowledge", "knowledge", "knowledge"),
    ("lib", "wf-lib", "wf-lib"),
    ("bench", "wf-bench", "wf-bench"),
    ("cache", "wf-bucket", "wf-bucket"),
    ("bucket", "wf-bucket", "wf-bucket"),
    ("ship", "deploy", "deploy"),
    ("vm", "deploy", "deploy"),
    ("secret", "secrets", "secrets"),
    ("agent-config", "agent-config-sync", "agent-config"),
    ("flow", "harness-flow", "harness-flow"),
    ("rca-serve", "rca-serve", "rca-serve"),
    ("conductor-serve", "conductor-serve", "conductor-serve"),
    ("orca-serve", "orca-serve", "orca-serve"),
    ("t3", "t3-serve", "t3-serve"),
    ("exec", "rca-exec", "rca-exec"),
    ("mimic", "wf-mimic", "wf-mimic"),
];

/// Shapes of a tabled verb that only the router serves: `secret login` (the login capture) and `flow --publish` (the bucket client).
fn router_only(verb: &str, rest: &[String]) -> bool {
    match verb {
        "secret" => rest.first().is_some_and(|a| a == "login"),
        "flow" => rest.iter().any(|a| a == "--publish"),
        _ => false,
    }
}

/// The `check` shapes the pipeline crate's thin binary serves like the router: a gate mode of its own and none of the router-only ones.
/// `--dead-refs` is served alone or with `--staged` only, exactly as the router reads it.
fn check_is_thin(rest: &[String]) -> bool {
    const ROUTER_ONLY: &[&str] = &["--health", "--visual", "--drift", "--deployed", "--arch", "--dry-run"];
    const GATES: &[&str] = &["--staged", "--pushed", "--budget", "--unused-workspace-deps", "--unused-deps", "--workspace-crossings", "--ts-packages", "--library-versions", "--db-drift", "--hook-launcher", "--waits", "--cargo-inputs", "--layout"];
    if rest.iter().any(|a| ROUTER_ONLY.contains(&a.as_str())) {
        return false;
    }
    if rest.iter().any(|a| a == "--dead-refs") {
        let others: Vec<&str> = rest.iter().map(String::as_str).filter(|a| *a != "--dead-refs").collect();
        return rest.iter().filter(|a| *a == "--dead-refs").count() == 1 && (others.is_empty() || others == ["--staged"]);
    }
    rest.iter().any(|a| GATES.contains(&a.as_str()))
}

fn target_of(args: &[String]) -> (&'static str, &'static str) {
    match args.first().map(String::as_str) {
        Some("check") if check_is_thin(&args[1..]) => ("pipeline", "pipeline"),
        Some(verb) if router_only(verb, &args[1..]) => ("wf", "wf"),
        Some(verb) => TABLE.iter().find(|(v, _, _)| *v == verb).map_or(("wf", "wf"), |(_, package, bin)| (package, bin)),
        None => ("wf", "wf"),
    }
}

fn repo_root() -> PathBuf {
    let out = waits::output(Command::new("git").args(["rev-parse", "--show-toplevel"]), std::time::Duration::from_secs(300)).ok().filter(|o| o.status.success());
    out.map_or_else(|| PathBuf::from("."), |o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
}

fn disk_sccache() -> bool {
    if std::env::var_os("RUSTC_WRAPPER").is_some() {
        return false;
    }
    let Some(home) = std::env::var_os("HOME") else { return false; };
    let config = PathBuf::from(home).join(".config/wf/cache.json");
    let use_disk = r#"
        const config = JSON.parse(require('node:fs').readFileSync(process.argv[1], 'utf8'));
        const driver = config?.sccache;
        const object = config && typeof config === 'object' && !Array.isArray(config);
        process.exit(object && (driver === undefined || driver === 'disk') ? 0 : 1);
    "#;
    waits::status(Command::new("sccache").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()), std::time::Duration::from_secs(1800)).is_ok_and(|status| status.success())
        && (!config.is_file() || waits::status(Command::new("node").args(["-e", use_disk]).arg(config).stdout(Stdio::null()).stderr(Stdio::null()), std::time::Duration::from_secs(1800)).is_ok_and(|status| status.success()))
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (package, bin) = target_of(&args);
    let root = repo_root();
    let manifest = root.join("clis/Cargo.toml");
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("clis/target"), PathBuf::from);
    let cargo = std::env::var("WF_LAZY_CARGO").unwrap_or_else(|_| "cargo".to_string());
    // The target dir goes as a flag: sccache hashes every CARGO_* variable into its key, so a per-checkout CARGO_TARGET_DIR would give each worktree its own keys and no hits.
    let build = ["build", "--locked", "-p", package, "--bin", bin, "--manifest-path", &manifest.display().to_string(), "--target-dir", &target.display().to_string()];
    let _ = std::fs::create_dir_all(&target);
    // The lock file is opened close-on-exec, so a compiler daemon cargo starts cannot keep the lock after the build.
    let lock = std::fs::OpenOptions::new().create(true).append(true).open(target.join(".wf-lazy-build.lock")).and_then(|file| file.lock().map(|()| file));
    let lock = match lock {
        Ok(lock) => lock,
        Err(e) => {
            eprintln!("wf-lazy: cannot take the build lock: {e}");
            exit(2);
        }
    };
    let mut command = Command::new(&cargo);
    command.args(build).env("CARGO_INCREMENTAL", "0").env_remove("CARGO_TARGET_DIR");
    if disk_sccache() {
        command.env("RUSTC_WRAPPER", "sccache");
    }
    // Cargo's progress and replayed warnings would precede every verb's own output; they are shown only when the build fails.
    let log_path = target.join(".wf-lazy-build.log");
    if let Ok(log) = std::fs::File::create(&log_path) {
        command.stdout(Stdio::null()).stderr(log);
    }
    match waits::status(&mut command, std::time::Duration::from_secs(1800)) {
        Ok(s) if s.success() => {}
        Ok(s) => {
            eprint!("{}", std::fs::read_to_string(&log_path).unwrap_or_default());
            eprintln!("wf-lazy: the build failed; rerun it with: {cargo} {}", build.join(" "));
            exit(s.code().unwrap_or(1));
        }
        Err(e) => {
            eprintln!("wf-lazy: cannot run {cargo}: {e}");
            exit(2);
        }
    }
    let run = private_copy(&target, bin).unwrap_or_else(|_| target.join("debug").join(bin));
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
