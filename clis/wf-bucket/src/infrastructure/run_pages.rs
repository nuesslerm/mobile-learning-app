//! `wf ci db runs`: one `<run>.json` for each of the newest runs of a CI database file, then `index.json` over them, every file replaced atomically.
use super::ledger_store;
use ci_store::application::run_pages::run_pages;
pub use ci_store::application::run_pages::{CiRunLevels, BUILDS, TESTS};
use serde_json::{json, Value};
use std::path::Path;

fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| format!("{}: {e}", path.display()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Writes the pages of the newest `runs` runs of the database at `db` into `out` and says which; `title_of` gives a commit's subject, empty when it is unknown.
pub fn export(db: &Path, out: &Path, runs: usize, levels: CiRunLevels, generated_at: i64, title_of: &dyn Fn(&str) -> String) -> Result<Value, String> {
    let (index, pages) = ledger_store::with_store(db, async |store| run_pages(store, runs, levels, generated_at, title_of).await)?;
    std::fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    for page in &pages {
        write_json(&out.join(format!("{}.json", page.run.run_id)), page)?;
    }
    write_json(&out.join("index.json"), &index)?;
    Ok(json!({ "ok": true, "out": out.display().to_string(), "runs": index.runs }))
}
