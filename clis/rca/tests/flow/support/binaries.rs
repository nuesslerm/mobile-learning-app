//! The `rca-service` and `rca-exec` these tests start: the ones `RCA_SERVICE_BIN` and `RCA_EXEC_BIN` name, else built once per process. This
//! crate's tests own the builds; the test kit only takes the paths.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub fn rca_exec() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        named("RCA_EXEC_BIN").unwrap_or_else(|| {
            let clis = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
            build(&clis.join("Cargo.toml"), "rca-exec", &clis.join("target"))
        })
    })
}

pub fn rca_service() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        named("RCA_SERVICE_BIN").unwrap_or_else(|| {
            let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../backend/remote-chat-agent/Cargo.toml");
            build(&manifest, "rca-service", &target_dir().join("rca-service-build"))
        })
    })
}

fn named(var: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(var).filter(|v| !v.is_empty())?);
    assert!(path.is_file(), "{var}={} is no file", path.display());
    Some(path)
}

/// `<target>/<profile>/deps/<test binary>`, or `<target>/<profile>/examples/<example>`: the target directory is three levels up.
fn target_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
        return dir.into();
    }
    let exe = std::env::current_exe().expect("the test binary has a path");
    exe.ancestors().nth(3).expect("the test binary sits under a target directory").to_path_buf()
}

/// A target directory no run of these tests holds the cargo lock of; the lock file keeps two test binaries from building at once.
fn build(manifest: &Path, package: &str, target: &Path) -> PathBuf {
    std::fs::create_dir_all(target).unwrap_or_else(|e| panic!("{}: {e}", target.display()));
    let lock = std::fs::File::create(target.join(format!(".{package}-build.lock"))).expect("a lock file");
    lock.lock().expect("the build lock");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "--locked", "--quiet", "-p", package, "--bin", package, "--manifest-path"])
        .arg(manifest)
        .arg("--target-dir")
        .arg(target)
        .env_remove("CARGO_TARGET_DIR")
        .status()
        .expect("cargo starts");
    assert!(status.success(), "building {package} failed");
    target.join("debug").join(package)
}
