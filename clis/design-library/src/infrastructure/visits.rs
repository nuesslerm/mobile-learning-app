//! The files adapter of the visits: a screen list `wf ui chart --out` wrote, and the folders `wf ui crawl --targets` left, one a
//! platform and skin.
use crate::application::judge_app::SCHEMA;
use crate::application::ports::Visits;
use crate::application::{failed, Failure};
use crate::domain::app::journeys::Link;
use crate::domain::app::pages::{Cell, Listed, Platform, Visit};
use crate::infrastructure::files;
use base64::Engine as _;
use serde_json::Value;
use std::path::{Path, PathBuf};

const A_LIST: &str = "write the list first: wf ui chart --out <file>";
const A_VISIT: &str = "visit the screens first: wf ui crawl --targets <list> --platform <p> --build <skin> --store <dir>";
const VERDICTS: &str = "judge the pairs first: wf design judge --out <file>";

/// A visit of a screen list: `<root>/<platform>-<skin>/report.json`, with the captures it names beside it.
pub struct VisitFiles {
    list: PathBuf,
    root: PathBuf,
}

impl VisitFiles {
    pub fn new(list: PathBuf, root: PathBuf) -> Self {
        VisitFiles { list, root }
    }

    fn of(&self, platform: Platform, skin: &str) -> PathBuf {
        self.root.join(format!("{}-{skin}", platform.visited_as()))
    }

    fn file(&self, cell: &Cell, kind: &str) -> PathBuf {
        self.of(cell.platform, &cell.skin).join(format!("{}.{kind}", cell.screen))
    }
}

fn rows<'a>(of: &'a Value, schema: &str, file: &Path, next: &'static str) -> Result<&'a Vec<Value>, Failure> {
    let found = of["screens"].as_array().filter(|_| of["schema"] == schema);
    found.ok_or_else(|| failed(format!("{} is no {schema}", file.display()), next))
}

fn said(row: &Value, key: &str) -> String {
    row[key].as_str().unwrap_or_default().into()
}

impl Visits for VisitFiles {
    fn listed(&self) -> Result<Vec<Listed>, Failure> {
        let list = files::json(&self.list, A_LIST, A_LIST)?;
        Ok(rows(&list, "ui-screens/1", &self.list, A_LIST)?.iter().map(|row| Listed { id: said(row, "id"), name: said(row, "name"), route: said(row, "route") }).collect())
    }

    fn links(&self) -> Result<Vec<Link>, Failure> {
        let list = files::json(&self.list, A_LIST, A_LIST)?;
        let links = list["links"].as_array().ok_or_else(|| failed(format!("{} does not say how its screens lead to each other", self.list.display()), A_LIST))?;
        Ok(links.iter().map(|one| Link { from: said(one, "from"), to: said(one, "to"), label: said(one, "label"), element: one["selector"]["value"].as_str().map(Into::into), event: one["event"].as_str().map(Into::into) }).collect())
    }

    fn visits(&self) -> Result<Vec<Visit>, Failure> {
        let folders = std::fs::read_dir(&self.root).map_err(|e| failed(format!("cannot read {}: {e}", self.root.display()), A_VISIT))?;
        let mut out = Vec::new();
        for folder in folders.flatten() {
            let name = folder.file_name().to_string_lossy().into_owned();
            let Some((platform, skin)) = Platform::ALL.into_iter().find_map(|one| Some((one, name.strip_prefix(one.visited_as())?.strip_prefix('-')?))) else { continue };
            let file = folder.path().join("report.json");
            let report = files::json(&file, A_VISIT, A_VISIT)?;
            let missed = rows(&report, "ui-targets/1", &file, A_VISIT)?.iter().map(|row| {
                let why = (row["reached"] != true).then(|| row["reason"].as_str().unwrap_or("The visit did not reach it").to_string());
                (said(row, "id"), why)
            });
            out.push(Visit { platform, skin: skin.into(), missed: missed.collect() });
        }
        Ok(out)
    }

    fn elements(&self, cell: &Cell) -> Result<Value, Failure> {
        files::json(&self.file(cell, "json"), A_VISIT, A_VISIT)
    }

    fn layers(&self, cell: &Cell) -> Result<Value, Failure> {
        files::json(&self.file(cell, "layers.json"), A_VISIT, A_VISIT)
    }

    fn shot(&self, cell: &Cell) -> Result<String, Failure> {
        let file = self.file(cell, "png");
        let png = std::fs::read(&file).map_err(|e| failed(format!("cannot read {}: {e}", file.display()), A_VISIT))?;
        Ok(base64::engine::general_purpose::STANDARD.encode(png))
    }

    fn verdicts(&self, file: &Path) -> Result<Vec<Value>, Failure> {
        let record = files::json(file, VERDICTS, VERDICTS)?;
        let pairs = record["pairs"].as_array().filter(|_| record["schema"] == SCHEMA);
        pairs.cloned().ok_or_else(|| failed(format!("{} is no {SCHEMA}", file.display()), VERDICTS))
    }
}
