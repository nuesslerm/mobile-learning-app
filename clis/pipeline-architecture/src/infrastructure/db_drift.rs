//! A `dbs/<name>` package owns its Rust ORM, its ts-rs bindings and the Zod schemas of `ts/` (`wf check --db-drift`). The Zod files are generated from
//! `bindings/*.ts` (`--write` rewrites them) and a stale, missing or orphaned one fails; `--bindings` also re-exports the bindings from the Rust types
//! into a scratch directory and fails when `bindings/` differs (it runs `cargo test`, so it is not part of the pre-commit scan).
use crate::domain::db_zod::{render_barrel, render_schema, MARKER};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Report {
    pub json: Json,
    pub findings: Vec<String>,
}

fn stems(dir: &Path, extension: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(extension).map(str::to_string)).collect();
    names.sort();
    names
}

/// The packages that have bindings: `dbs/<name>` with a `bindings/` directory.
fn packages(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root.join("dbs")).into_iter().flatten().flatten().filter(|e| e.path().join("bindings").is_dir()).filter_map(|e| e.file_name().to_str().map(str::to_string)).collect();
    names.sort();
    names
}

/// The generated files of one package, by path under `ts/src/schema`: a schema per binding and the barrel.
fn expected(root: &Path, package: &str, findings: &mut Vec<String>) -> BTreeMap<String, String> {
    let bindings = root.join("dbs").join(package).join("bindings");
    let mut files = BTreeMap::new();
    let names = stems(&bindings, ".ts");
    for name in &names {
        let source = std::fs::read_to_string(bindings.join(format!("{name}.ts"))).unwrap_or_default();
        match render_schema(name, &source) {
            Ok(text) => {
                files.insert(format!("{name}.ts"), text);
            }
            Err(why) => findings.push(format!("dbs/{package}/bindings/{name}.ts: {why}")),
        }
    }
    files.insert("index.ts".to_string(), render_barrel(&names));
    files
}

fn zod_drift(root: &Path, package: &str, write: bool, findings: &mut Vec<String>) -> usize {
    let schema_dir = root.join("dbs").join(package).join("ts/src/schema");
    let want = expected(root, package, findings);
    let mut orphans = Vec::new();
    for name in stems(&schema_dir, ".ts") {
        let file = format!("{name}.ts");
        let generated = std::fs::read_to_string(schema_dir.join(&file)).is_ok_and(|t| t.starts_with(MARKER));
        if generated && !want.contains_key(&file) {
            orphans.push(file);
        }
    }
    for (file, text) in &want {
        let path = schema_dir.join(file);
        if std::fs::read_to_string(&path).ok().as_deref() == Some(text) {
            continue;
        }
        if write {
            let _ = std::fs::create_dir_all(&schema_dir);
            let _ = std::fs::write(&path, text);
        } else {
            let why = if path.exists() { "is out of date with its binding" } else { "is missing" };
            findings.push(format!("dbs/{package}/ts/src/schema/{file} {why}; run `wf check --db-drift --write`"));
        }
    }
    for file in &orphans {
        if write {
            let _ = std::fs::remove_file(schema_dir.join(file));
        } else {
            findings.push(format!("dbs/{package}/ts/src/schema/{file} is generated from a binding that no longer exists; run `wf check --db-drift --write`"));
        }
    }
    want.len() - 1
}

fn read_all(dir: &Path) -> BTreeMap<String, String> {
    stems(dir, ".ts").into_iter().map(|n| (format!("{n}.ts"), std::fs::read_to_string(dir.join(format!("{n}.ts"))).unwrap_or_default())).collect()
}

/// Re-exports one package's bindings from its Rust types into `scratch` (ts-rs writes them while its export tests run).
fn export_bindings(root: &Path, package: &str, scratch: &Path, env: &[(&str, String)]) -> Result<(), String> {
    let out = waits::output(std::process::Command::new("cargo")
        .args(["test", "--quiet", "--manifest-path", "dbs/Cargo.toml", "-p", package, "export_bindings"])
        .env("TS_RS_EXPORT_DIR", scratch)
        .envs(env.iter().map(|(key, value)| (*key, value)))
        .current_dir(root)
        .stdin(std::process::Stdio::null()), std::time::Duration::from_secs(600))
        .map_err(|e| format!("cargo test: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("cargo test failed").to_string()) }
}

fn bindings_drift(root: &Path, package: &str, write: bool, env: &[(&str, String)], findings: &mut Vec<String>) {
    let scratch: PathBuf = std::env::temp_dir().join(format!("db-drift-{}-{package}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    if let Err(why) = export_bindings(root, package, &scratch, env) {
        findings.push(format!("dbs/{package}: exporting the bindings failed ({why})"));
        return;
    }
    let (fresh, kept) = (read_all(&scratch), root.join("dbs").join(package).join("bindings"));
    let current = read_all(&kept);
    for (file, text) in &fresh {
        if current.get(file) != Some(text) {
            if write {
                let _ = std::fs::write(kept.join(file), text);
            } else {
                findings.push(format!("dbs/{package}/bindings/{file} is stale against the Rust type; run `wf check --db-drift --bindings --write`"));
            }
        }
    }
    for file in current.keys().filter(|f| !fresh.contains_key(*f)) {
        if write {
            let _ = std::fs::remove_file(kept.join(file));
        } else {
            findings.push(format!("dbs/{package}/bindings/{file} has no Rust type that exports it; run `wf check --db-drift --bindings --write`"));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

pub fn check(root: &Path, write: bool, bindings: Option<&[(&str, String)]>) -> Report {
    let (mut findings, mut rows) = (Vec::new(), Vec::new());
    for package in packages(root) {
        if let Some(env) = bindings {
            bindings_drift(root, &package, write, env, &mut findings);
        }
        let schemas = zod_drift(root, &package, write, &mut findings);
        rows.push(json!({ "package": package, "schemas": schemas }));
    }
    Report { json: json!({ "mode": if write { "write" } else { "check" }, "bindingsExported": bindings.is_some(), "packages": rows, "findings": findings.len() }), findings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, file: &str, text: &str) {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), text).unwrap();
    }

    const BINDING: &str = "export type Run = { id: string, boot_ms: bigint | null, };";

    #[test]
    fn given_a_binding_without_its_schema_when_checked_then_the_schema_is_missing_and_write_creates_it() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "dbs/x/bindings/Run.ts", BINDING);
        let report = check(dir.path(), false, None);
        assert_eq!(report.findings.len(), 2, "{:?}", report.findings);
        assert!(report.findings.iter().all(|f| f.contains("is missing")));
        assert!(check(dir.path(), true, None).findings.is_empty());
        assert!(check(dir.path(), false, None).findings.is_empty());
        let schema = std::fs::read_to_string(dir.path().join("dbs/x/ts/src/schema/Run.ts")).unwrap();
        assert!(schema.contains("boot_ms: z.number().nullable(),"), "{schema}");
    }

    #[test]
    fn given_a_binding_that_changed_when_checked_then_the_schema_is_out_of_date() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "dbs/x/bindings/Run.ts", BINDING);
        check(dir.path(), true, None);
        put(dir.path(), "dbs/x/bindings/Run.ts", "export type Run = { id: string, boot_ms: bigint | null, outcome: string, };");
        let report = check(dir.path(), false, None);
        assert_eq!(report.findings.len(), 1);
        assert!(report.findings[0].contains("Run.ts is out of date with its binding"), "{:?}", report.findings);
    }

    #[test]
    fn given_a_schema_whose_binding_was_deleted_when_checked_then_it_is_an_orphan_and_a_hand_written_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "dbs/x/bindings/Run.ts", BINDING);
        check(dir.path(), true, None);
        put(dir.path(), "dbs/x/ts/src/schema/envelope.ts", "export const kept = 1;\n");
        std::fs::remove_file(dir.path().join("dbs/x/bindings/Run.ts")).unwrap();
        let report = check(dir.path(), false, None);
        assert!(report.findings.iter().any(|f| f.contains("Run.ts is generated from a binding that no longer exists")), "{:?}", report.findings);
        check(dir.path(), true, None);
        assert!(dir.path().join("dbs/x/ts/src/schema/envelope.ts").exists() && !dir.path().join("dbs/x/ts/src/schema/Run.ts").exists());
    }
}
