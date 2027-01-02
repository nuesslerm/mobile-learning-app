//! The app's screens drawn as a design file: a program that lays the pages out, uploads that fill their cells, and
//! programs that draw the ways between them from those cells.
use super::ports::{Canvas, Package, Plan, Visits};
use super::{failed, Failure};
use crate::domain::app::frames::{named_boxes, runs, screen_of};
use crate::domain::app::journeys::journeys;
use crate::domain::app::pages::{plan, Cell, Planned, Platform, SCREEN};
use crate::domain::library::tree::{self, Picture};
use serde_json::{json, Value};
use std::path::Path;
use std::rc::Rc;
use use_case::blocking::{Handler, Message};

/// The canvas family the system font is drawn in.
const FONT: &str = "SF Pro";
/// An upload may be 10 MB; the rest is headroom for what is not a picture.
const UPLOAD: usize = 9_000_000;
/// The most one program brings in pictures, unless one alone is larger: an upload is filled with whole programs.
const A_PROGRAM: usize = UPLOAD / 4;
/// How much one call of the canvas can draw before it is cut off, in characters of its programs.
const A_CALL: usize = 500_000;

const AN_AREA: &str = "name the area its routes belong to in domain/app/pages.rs";
const ANOTHER_PHONE: &str = "visit both platforms on the phone the pages are laid out for";
const A_DIRECTORY: &str = "give --out a directory that can be written";

/// What drawing the app works on: the canvas, and what the visits captured.
pub struct AppScreens {
    pub canvas: Rc<dyn Canvas>,
    pub visits: Rc<dyn Visits>,
}

pub struct DrawApp<'a> {
    /// In the order of their rows; the journeys are drawn in the first.
    pub skins: &'a [&'a str],
    /// Only the cells whose name holds this; the pages are laid out whole.
    pub only: Option<&'a str>,
    /// The record of what vision models said of the pairs, written under their cells.
    pub verdicts: Option<&'a Path>,
    pub out: &'a Path,
}

impl Message for DrawApp<'_> {
    type Output = Value;
    type Error = Failure;
}

/// What one cell takes to draw.
struct Drawn {
    page: String,
    frame: Value,
    icons: Vec<Value>,
    pictures: Vec<Picture>,
    chars: usize,
}

struct Program {
    name: String,
    text: String,
    pictures: Vec<Picture>,
}

fn carried(pictures: &[Picture]) -> usize {
    pictures.iter().map(|one| one.png.len()).sum()
}

impl AppScreens {
    fn drawn(&self, cell: &Cell, place: usize, skipped: &mut Vec<String>) -> Result<Drawn, Failure> {
        let mut frame = json!({ "section": cell.section, "cell": cell.name });
        let name = format!("p{place}");
        let (size, icons, pictures) = match cell.platform {
            Platform::Ios => {
                let elements = self.visits.elements(cell)?;
                frame["boxes"] = Value::Array(named_boxes(&elements));
                frame["shot"] = json!(name);
                (screen_of(&elements), Vec::new(), vec![Picture { name, png: self.visits.shot(cell)? }])
            }
            Platform::Web => {
                let capture = self.visits.layers(cell)?;
                let screen = tree::screen(&name, &capture);
                skipped.extend(screen.skipped.iter().map(|one| one.replacen(&name, &cell.name, 1)));
                frame["tree"] = screen.tree;
                ([&capture["screen"]["width"], &capture["screen"]["height"]].map(|one| one.as_f64().unwrap_or_default()), screen.icons, screen.pictures)
            }
        };
        if size != SCREEN {
            return Err(failed(format!("{} was captured at {size:?} points, and a cell is {SCREEN:?}", cell.name), ANOTHER_PHONE));
        }
        let chars = frame.to_string().len() + json!(icons).to_string().len();
        Ok(Drawn { page: cell.page.clone(), frame, icons, pictures, chars })
    }

    /// The cells of one page as programs, each as long as the canvas takes.
    fn programs(&self, cells: Vec<Drawn>, out: &mut Vec<Program>) -> Result<(), Failure> {
        let bare = self.canvas.program(&Plan::AppFrames(&json!({})))?.len();
        let room = self.canvas.longest().saturating_sub(bare);
        for run in runs(cells, room, |one| one.chars.max(carried(&one.pictures) * room / A_PROGRAM)) {
            let (page, mut frames, mut icons, mut pictures) = (run[0].page.clone(), Vec::new(), Vec::new(), Vec::new());
            for one in run {
                let mut frame = one.frame;
                frame["icons"] = json!(icons.len());
                frames.push(frame);
                icons.extend(one.icons);
                pictures.extend(one.pictures);
            }
            let text = self.canvas.program(&Plan::AppFrames(&json!({ "page": page, "font": FONT, "icons": icons, "frames": frames })))?;
            out.push(Program { name: format!("frames-{:03}", out.len() + 1), text, pictures });
        }
        Ok(())
    }

    /// An upload with everything it draws run by one script, both in a directory of their own.
    fn hand_over(&self, programs: Vec<Program>, out: &Path) -> Result<(Value, Package), Failure> {
        let (mut named, mut pictures) = (Vec::new(), Vec::new());
        for one in programs {
            named.push((one.name, one.text));
            pictures.extend(one.pictures);
        }
        let package = self.canvas.pack(&named, &pictures)?;
        let (upload, run) = (out.join(package.file), out.join("run.js"));
        self.canvas.hand_over(&package.upload, &upload, A_DIRECTORY)?;
        self.canvas.hand_over(&package.all, &run, A_DIRECTORY)?;
        Ok((json!({ "package": upload, "bytes": package.upload.len(), "pictures": pictures.len(), "run": run }), package))
    }
}

impl Handler<DrawApp<'_>> for AppScreens {
    fn handle(&mut self, ask: DrawApp<'_>) -> Result<Value, Failure> {
        let DrawApp { skins, only, verdicts, out } = ask;
        let (listed, visits) = (self.visits.listed()?, self.visits.visits()?);
        let Planned { areas, cells, empty } = plan(&listed, &visits, skins, &verdicts.map_or_else(|| Ok(Vec::new()), |file| self.visits.verdicts(file))?).map_err(|e| failed(e, AN_AREA))?;
        let bare = |name: &str, at: usize, plan: Plan| Ok(Program { name: format!("{name}-{}", at + 1), text: self.canvas.program(&plan)?, pictures: Vec::new() });
        let layouts = areas.iter().enumerate().map(|(at, area)| bare("pages", at, Plan::AppPages(area))).collect::<Result<Vec<_>, Failure>>()?;
        let (pages, steps) = self.hand_over(layouts, &out.join("pages"))?;
        let ways = journeys(&listed, &self.visits.links()?, &visits, skins.first().copied().unwrap_or_default()).map_err(|e| failed(e, AN_AREA))?;
        let ways = ways.iter().enumerate().map(|(at, page)| bare("journeys", at, Plan::AppJourneys(page))).collect::<Result<Vec<_>, Failure>>()?;
        let (journeys, _) = self.hand_over(ways, &out.join("journeys"))?;
        let [open, close] = [("open.js", steps.open), ("close.js", steps.close)].map(|(name, text)| (out.join(name), text));
        self.canvas.hand_over(&open.1, &open.0, A_DIRECTORY)?;
        self.canvas.hand_over(&close.1, &close.0, A_DIRECTORY)?;

        let (mut programs, mut page, mut skipped, mut count) = (Vec::new(), Vec::<Drawn>::new(), Vec::new(), 0);
        for cell in cells.iter().filter(|cell| only.is_none_or(|part| cell.name.contains(part))) {
            if page.first().is_some_and(|first| first.page != cell.page) {
                self.programs(std::mem::take(&mut page), &mut programs)?;
            }
            count += 1;
            page.push(self.drawn(cell, count, &mut skipped)?);
        }
        self.programs(page, &mut programs)?;
        let mut packages = Vec::new();
        for (at, full) in runs(programs, UPLOAD, |one| (carried(&one.pictures) + one.text.len() * 2).max(one.text.len() * (UPLOAD / A_CALL))).into_iter().enumerate() {
            packages.push(self.hand_over(full, &out.join(format!("{:02}", at + 1)))?.0);
        }
        skipped.sort();
        skipped.dedup();
        let empty: Vec<Value> = empty.into_iter().map(|(cell, why)| json!({ "cell": cell, "why": why })).collect();
        Ok(json!({ "open": open.0, "pages": pages, "packages": packages, "journeys": journeys, "close": close.0, "drawn": count, "empty": empty, "skipped": skipped }))
    }
}

#[cfg(test)]
mod tests {
    use super::{AppScreens, DrawApp};
    use crate::testing::ports::{GivenVisits, MemoryCanvas};
    use serde_json::json;
    use std::path::Path;
    use std::rc::Rc;
    use use_case::blocking::UseCase;

    #[test]
    fn given_screenshots_of_five_megabytes_when_the_app_is_drawn_then_each_has_an_upload_of_its_own_and_only_the_cells_asked_for_are_drawn() {
        // Given three screens in two skins whose screenshots take more than half of an upload each
        let canvas = MemoryCanvas::recorded(json!({}));
        let visits = GivenVisits { screens: vec![("a", "/settings", "base"), ("b", "/settings/about", "base"), ("c", "/tamil", "base")], skins: vec!["orca", "rn"], shot: 5_000_000 };
        let mut app = UseCase::bind(AppScreens { canvas: canvas.clone(), visits: Rc::new(visits) });

        // When one skin's cells on the iPhone are drawn
        let drawn = app.run(DrawApp { skins: &["orca", "rn"], only: Some("RN · iOS"), verdicts: None, out: Path::new("out") }).map_err(|f| f.error).unwrap();

        // Then each of the three screenshots has an upload of its own
        assert_eq!((&drawn["drawn"], drawn["packages"].as_array().map(Vec::len)), (&json!(3), Some(3)), "{drawn}");
        assert_eq!(drawn["packages"][0]["run"], "out/01/run.js");
        let handed = canvas.handed.borrow();
        let upload = |at: &str| handed.iter().find(|(to, _)| to == Path::new(at)).map(|(_, text)| text.clone()).unwrap();
        assert!(upload("out/02/package.json").contains("/settings/about · base · RN · iOS"));
        // And the pages are laid out whole
        assert!(upload("out/pages/package.json").contains("Tamil · Web"));
    }
}
