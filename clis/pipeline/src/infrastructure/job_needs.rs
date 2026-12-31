//! What each job of a workflow waits for before it can work: the jobs it needs, and the jobs whose artifact it awaits after it prepared its machine.
//! The API names neither, so they are read from the workflow file.
use std::collections::BTreeMap;
use std::path::Path;
use yaml_rust2::{Yaml, YamlLoader};

const LOCAL: &str = "./.github/workflows/";
const AWAIT: &str = "./.github/actions/await-artifact";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waits {
    /// The jobs it needs, as the workflow names them.
    pub needs: Vec<String>,
    /// Per step that awaits an artifact, in order: the step's name in the run and the job that uploads it.
    pub awaits: Vec<(String, String)>,
}

/// The waits of each job, by the name its runs have (without a matrix job's place).
pub struct JobNeeds(BTreeMap<String, Waits>);

fn load(path: &Path) -> Option<Yaml> {
    YamlLoader::load_from_str(&std::fs::read_to_string(path).ok()?).ok()?.into_iter().next()
}

fn awaits(job: &Yaml) -> Vec<(String, String)> {
    let steps = job["steps"].as_vec().into_iter().flatten();
    steps.filter(|s| s["uses"].as_str() == Some(AWAIT)).filter_map(|s| Some((s["name"].as_str().map_or_else(|| format!("Run {AWAIT}"), String::from), s["with"]["from"].as_str()?.to_string()))).collect()
}

fn needed(job: &Yaml) -> Vec<&str> {
    job["needs"].as_vec().map_or_else(|| job["needs"].as_str().into_iter().collect(), |all| all.iter().filter_map(Yaml::as_str).collect())
}

impl JobNeeds {
    /// Reads the workflow at `path` below `root`, and the local workflows its jobs call; `None` when there is no such workflow.
    pub fn read(root: &Path, path: &str) -> Option<JobNeeds> {
        let file = load(&root.join(path.split('@').next()?))?;
        let jobs = file["jobs"].as_hash()?;
        let name_of = |id: &str| file["jobs"][id]["name"].as_str().filter(|name| !name.contains("${{")).unwrap_or(id).to_string();
        let waits = jobs.iter().filter_map(|(id, job)| {
            let id = id.as_str()?;
            let called = job["uses"].as_str().and_then(|uses| uses.strip_prefix(LOCAL)).and_then(|file| load(&root.join(LOCAL).join(file)));
            let inner = called.iter().flat_map(|called| called["jobs"].as_hash().into_iter().flatten()).flat_map(|(_, job)| awaits(job));
            Some((name_of(id), Waits { needs: needed(job).into_iter().map(name_of).collect(), awaits: awaits(job).into_iter().chain(inner).collect() }))
        });
        Some(JobNeeds(waits.collect()))
    }

    pub fn of(&self, job: &str) -> Option<&Waits> {
        self.0.get(job).or_else(|| self.0.get(ci_database::job_name::stage(job)))
    }
}
