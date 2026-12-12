//! The `rca-exec` the executor journeys start: the one `RCA_EXEC_BIN` names, else built from the clis workspace once per process. This crate's
//! tests own the build; the test kit only takes the path.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub fn rca_exec() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        if let Some(path) = std::env::var_os("RCA_EXEC_BIN").filter(|v| !v.is_empty()).map(PathBuf::from) {
            assert!(path.is_file(), "RCA_EXEC_BIN={} is no file", path.display());
            return path;
        }
        // clis/target, which no run of these tests holds the cargo lock of; the lock file keeps two test binaries from building at once
        let clis = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../clis");
        let target = clis.join("target");
        std::fs::create_dir_all(&target).unwrap_or_else(|e| panic!("{}: {e}", target.display()));
        let lock = std::fs::File::create(target.join(".rca-exec-build.lock")).expect("a lock file");
        lock.lock().expect("the build lock");
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .args(["build", "--locked", "--quiet", "-p", "rca-exec", "--bin", "rca-exec", "--manifest-path"])
            .arg(clis.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .env_remove("CARGO_TARGET_DIR")
            .status()
            .expect("cargo starts");
        assert!(status.success(), "building rca-exec failed");
        target.join("debug").join("rca-exec")
    })
}
