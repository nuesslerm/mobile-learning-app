//! `wf ci db runs`: one `<run>.json` for each of the newest runs of a CI database file, then `index.json` over them, every file replaced atomically.
use super::ledger_store;
use ci_store::application::run_pages::{BuildRunPages, BuildRunPagesHandler};
pub use ci_store::application::ports::CommitTitles;
pub use ci_store::application::run_pages::{CiRunLevels, BUILDS, TESTS};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use use_case::UseCase;

fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| format!("{}: {e}", path.display()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Writes the pages of the newest `runs` runs of the database at `db` into `out` and says which.
pub fn export(db: &Path, out: &Path, runs: usize, levels: CiRunLevels, generated_at: i64, titles: Arc<dyn CommitTitles>) -> Result<Value, String> {
    let (index, pages) = ledger_store::with_store(db, async |store| UseCase::bind(BuildRunPagesHandler::new(store.clone(), titles)).run(BuildRunPages { want: runs, levels, generated_at }).await)?;
    std::fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    for page in &pages {
        write_json(&out.join(format!("{}.json", page.run.run_id)), page)?;
    }
    write_json(&out.join("index.json"), &index)?;
    Ok(json!({ "ok": true, "out": out.display().to_string(), "runs": index.runs }))
}
