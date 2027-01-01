//! The pages of the app's screens: two for each area of the app, one a platform, with the same grid on both. A page has a
//! section a route, with the route's states as columns and the skins as rows.
use super::verdicts::line;
use crate::domain::library::structure::label;
use serde_json::{json, Value};
use std::collections::HashMap;

/// The areas of the app in the order of their pages, each with what its routes start with. The first that fits counts.
const AREAS: [(&str, &[&str]); 5] = [
    ("Coding Agent", &["/coding-agent"]),
    ("Dashboards", &["/dashboards"]),
    ("Library and editor", &["/leetcode"]),
    ("Settings and account", &["/settings"]),
    ("Tamil", &["/tamil"]),
];
/// The route the app starts on shows the library.
const HOME: (&str, &str) = ("/", "Library and editor");

/// The phone every visit runs on, an iPhone 16 Pro, in points.
pub const SCREEN: [f64; 2] = [402.0, 874.0];

const PAD: f64 = 96.0;
const GAP: f64 = 64.0;
const ROW_LABELS: f64 = 224.0;
const HEADING: f64 = 96.0;
const HEADING_TYPE: u32 = 64;
/// Room for a letter of a heading, in its type size: a heading stays one line however long its route is.
const LETTER: f64 = 0.6;
const TWIN: f64 = 72.0;
const COLUMN_LABELS: f64 = 96.0;
const BETWEEN: f64 = 240.0;
/// What stands under a cell fits the gap between two rows in two lines.
const UNDER: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    Ios,
    Web,
}

impl Platform {
    pub const ALL: [Platform; 2] = [Platform::Ios, Platform::Web];

    /// What the visit that captured it calls the platform.
    pub fn visited_as(self) -> &'static str {
        match self {
            Platform::Ios => "ios",
            Platform::Web => "browser",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Platform::Ios => "iOS",
            Platform::Web => "Web",
        }
    }

    fn twin(self) -> Platform {
        match self {
            Platform::Ios => Platform::Web,
            Platform::Web => Platform::Ios,
        }
    }
}

/// A screen of the list: a route in one of its states.
pub struct Listed {
    pub id: String,
    pub name: String,
    pub route: String,
}

impl Listed {
    /// The state alone: a listed name is the route and the state.
    fn state(&self) -> &str {
        self.name.strip_prefix(&self.route).map_or(self.name.as_str(), |rest| rest.trim_start_matches(" · "))
    }
}

/// What one visit says of each screen it was sent to, by the screen's id: nothing where it was captured, else why not.
pub struct Visit {
    pub platform: Platform,
    pub skin: String,
    pub missed: HashMap<String, Option<String>>,
}

/// Where a captured screen is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub platform: Platform,
    pub skin: String,
    pub screen: String,
    pub page: String,
    pub section: String,
    pub name: String,
}

pub struct Planned {
    /// Each area's two pages as the canvas lays them out.
    pub areas: Vec<Value>,
    /// The captured cells, page by page.
    pub cells: Vec<Cell>,
    /// Each cell that stays empty, with why.
    pub empty: Vec<(String, String)>,
}

fn area(route: &str) -> Result<&'static str, String> {
    if route == HOME.0 {
        return Ok(HOME.1);
    }
    let holds = |prefix: &&str| route.strip_prefix(*prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    AREAS.iter().find(|(_, prefixes)| prefixes.iter().any(holds)).map(|(name, _)| *name).ok_or_else(|| format!("{route} belongs to no area of the app"))
}

/// Whether the area the screen belongs to opens with it.
pub(super) fn is_entry(one: &Listed) -> bool {
    one.state() == "base" && (one.route == HOME.0 || AREAS.iter().any(|(_, prefixes)| prefixes.contains(&one.route.as_str())))
}

/// The screens of each area in the order of the list, the areas in the order of their pages; one without any is left out.
pub(super) fn in_areas(listed: &[Listed]) -> Result<Vec<(&'static str, Vec<&Listed>)>, String> {
    let of = listed.iter().map(|one| Ok((area(&one.route)?, one))).collect::<Result<Vec<_>, String>>()?;
    let own = |name: &str| of.iter().filter(|(area, _)| *area == name).map(|(_, one)| *one).collect::<Vec<_>>();
    Ok(AREAS.iter().map(|(name, _)| (*name, own(name))).filter(|(_, screens)| !screens.is_empty()).collect())
}

pub(super) fn page(area: &str, platform: Platform) -> String {
    format!("{area} · {}", platform.label())
}

pub fn cell_name(one: &Listed, visit: &Visit) -> String {
    format!("{} · {} · {}", one.name, label(&visit.skin), visit.platform.label())
}

/// One route's section on one page, and how large it is.
fn section(route: &str, states: &[&Listed], visits: &[&Visit], verdicts: &[Value], at: (&str, Platform, f64), out: &mut Planned) -> Value {
    let [width, height] = SCREEN;
    let (area, platform, start) = at;
    let (left, upper) = (PAD + ROW_LABELS, PAD + HEADING + TWIN + COLUMN_LABELS);
    let text = |name: String, text: &str, size: u32, strong: bool, at: [f64; 2], wide: f64| json!({ "name": name, "text": text, "size": size, "strong": strong, "x": at[0], "y": at[1], "width": wide });
    let grid = ROW_LABELS + (width + GAP) * states.len() as f64 - GAP;
    let whole = grid.max(route.chars().count() as f64 * f64::from(HEADING_TYPE) * LETTER);
    let mut labels = vec![text("heading".into(), route, HEADING_TYPE, true, [PAD, PAD], whole)];
    for (c, state) in states.iter().enumerate() {
        labels.push(text(format!("column:{}", state.state()), state.state(), 28, true, [left + c as f64 * (width + GAP), PAD + HEADING + TWIN], width));
    }
    let mut cells = Vec::new();
    for (r, visit) in visits.iter().enumerate() {
        let y = upper + r as f64 * (height + GAP);
        labels.push(text(format!("row:{}", label(&visit.skin)), label(&visit.skin), 36, true, [PAD, y], ROW_LABELS - 24.0));
        for (c, state) in states.iter().enumerate() {
            let name = cell_name(state, visit);
            let why = visit.missed.get(&state.id).cloned().unwrap_or_else(|| Some("The visit was not sent here".into()));
            let mut cell = json!({ "name": name, "x": left + c as f64 * (width + GAP), "y": y });
            match why {
                Some(why) => {
                    cell["why"] = json!(why);
                    out.empty.push((name.clone(), why));
                }
                None => out.cells.push(Cell { platform, skin: visit.skin.clone(), screen: state.id.clone(), page: page(area, platform), section: route.into(), name: name.clone() }),
            }
            if let Some(verdict) = verdicts.iter().find(|one| one["id"] == *state.id && one["skin"] == *visit.skin) {
                labels.push(text(format!("verdict:{name}"), &line(verdict), 18, false, [left + c as f64 * (width + GAP), y + height + UNDER], width));
                cell["verdict"] = json!({ "models": verdict["models"], "places": verdict["places"] });
            }
            cells.push(cell);
        }
    }
    let size = [PAD + whole + PAD, upper + visits.len() as f64 * (height + GAP) - GAP + PAD];
    json!({ "name": route, "x": start, "y": 0, "width": size[0], "height": size[1], "labels": labels, "cells": cells,
        "twin": { "page": page(area, platform.twin()), "text": format!("The same on {}", platform.twin().label()), "x": PAD, "y": PAD + HEADING } })
}

/// Every listed screen in every visit of its platform. The skins stand in the order given; `verdicts` are judged pairs.
pub fn plan(listed: &[Listed], visits: &[Visit], skins: &[&str], verdicts: &[Value]) -> Result<Planned, String> {
    let mut routes: Vec<(&str, &str, Vec<&Listed>)> = Vec::new();
    for one in listed {
        match routes.iter_mut().find(|(_, route, _)| *route == one.route) {
            Some((_, _, states)) => states.push(one),
            None => routes.push((area(&one.route)?, &one.route, vec![one])),
        }
    }
    let mut out = Planned { areas: Vec::new(), cells: Vec::new(), empty: Vec::new() };
    for (area, _) in AREAS {
        let mut pages = Vec::new();
        for platform in Platform::ALL {
            let rows: Vec<&Visit> = skins.iter().filter_map(|skin| visits.iter().find(|visit| visit.platform == platform && visit.skin == *skin)).collect();
            // Side by side, so that a skin is one row through the whole page.
            let (mut sections, mut start) = (Vec::new(), 0.0);
            for (_, route, states) in routes.iter().filter(|(of, _, _)| *of == area) {
                let drawn = section(route, states, &rows, verdicts, (area, platform, start), &mut out);
                start += drawn["width"].as_f64().unwrap_or_default() + BETWEEN;
                sections.push(drawn);
            }
            pages.push(json!({ "name": page(area, platform), "sections": sections }));
        }
        out.areas.push(json!({ "cell": { "width": SCREEN[0], "height": SCREEN[1] }, "pages": pages }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(id: &str, route: &str, state: &str) -> Listed {
        Listed { id: id.into(), name: format!("{route} · {state}"), route: route.into() }
    }

    fn visit(platform: Platform, skin: &str, missed: &[(&str, Option<&str>)]) -> Visit {
        Visit { platform, skin: skin.into(), missed: missed.iter().map(|(id, why)| (id.to_string(), why.map(str::to_string))).collect() }
    }

    #[test]
    fn given_two_skins_on_both_platforms_when_the_screens_are_planned_then_an_area_has_two_pages_with_the_same_grid() {
        // Given a route with two states and the home route, visited in two skins on both platforms; one state was missed on the iPhone
        let screens = [listed("ci", "/dashboards/ci", "base"), listed("home", "/", "base"), listed("ci-empty", "/dashboards/ci", "empty · MetricChart")];
        let all = [("ci", None), ("home", None), ("ci-empty", None)];
        let visits = [visit(Platform::Web, "orca", &all), visit(Platform::Ios, "orca", &all), visit(Platform::Web, "tamagui", &all), visit(Platform::Ios, "tamagui", &[("ci", None), ("home", None), ("ci-empty", Some("no picture"))])];

        // When they are planned
        let planned = plan(&screens, &visits, &["tamagui", "orca"], &[]).unwrap();

        // Then the pages come area by area, iPhone before web
        let pages: Vec<&Value> = planned.areas.iter().flat_map(|area| area["pages"].as_array().unwrap()).collect();
        let names: Vec<&str> = pages.iter().map(|page| page["name"].as_str().unwrap()).collect();
        assert_eq!(names[2..6], ["Dashboards · iOS", "Dashboards · Web", "Library and editor · iOS", "Library and editor · Web"]);
        // And the route is one section, its states the columns and the skins the rows, App first
        let [ios, web] = [&pages[2]["sections"][0], &pages[3]["sections"][0]];
        let cells: Vec<&str> = ios["cells"].as_array().unwrap().iter().map(|cell| cell["name"].as_str().unwrap()).collect();
        assert_eq!(cells, ["/dashboards/ci · base · App · iOS", "/dashboards/ci · empty · MetricChart · App · iOS", "/dashboards/ci · base · Orca · iOS", "/dashboards/ci · empty · MetricChart · Orca · iOS"]);
        // And the web page is the same grid, each pointing at the other
        let places = |section: &Value| section["cells"].as_array().unwrap().iter().map(|cell| json!([cell["x"], cell["y"]])).collect::<Vec<_>>();
        assert_eq!(places(ios), places(web));
        assert_eq!((&ios["twin"]["page"], &web["twin"]["page"]), (&json!("Dashboards · Web"), &json!("Dashboards · iOS")));
        // And routes of one area stand side by side, so that a skin is one row
        let settings = [listed("about", "/settings/about", "base"), listed("settings", "/settings", "base")];
        let beside = plan(&settings, &[visit(Platform::Ios, "orca", &[("about", None), ("settings", None)])], &["orca"], &[]).unwrap();
        let sections = &beside.areas.iter().flat_map(|area| area["pages"].as_array().unwrap()).find(|page| page["name"] == "Settings and account · iOS").unwrap()["sections"];
        assert_eq!(sections[0]["y"], sections[1]["y"]);
        assert!(sections[1]["x"].as_f64() > sections[0]["width"].as_f64());
        // And a section of one state is wide enough for its route in one line
        let long = [listed("x", "/settings/appearance/palette", "base")];
        let wide = plan(&long, &[visit(Platform::Ios, "orca", &[("x", None)])], &["orca"], &[]).unwrap();
        let widths = |planned: &Planned| planned.areas.iter().flat_map(|area| area["pages"].as_array().unwrap()).find_map(|page| page["sections"][0]["width"].as_f64()).unwrap();
        assert!(widths(&wide) > widths(&beside));
        // And the home route is the library's
        assert_eq!(pages[4]["sections"][0]["name"], "/");
        // And the missed state is named with its reason and not among what is drawn
        assert_eq!(planned.empty, [("/dashboards/ci · empty · MetricChart · App · iOS".to_string(), "no picture".to_string())]);
        assert_eq!((planned.cells.len(), ios["cells"][1]["why"].as_str()), (11, Some("no picture")));
    }

    #[test]
    fn given_a_screen_no_area_holds_when_planned_then_it_is_named() {
        // Given a route under none of the app's areas, whose start one of them shares
        let screens = [listed("x", "/settingsish", "base")];
        // When it is planned
        let error = plan(&screens, &[], &[], &[]).err();
        // Then the route is named
        assert_eq!(error.as_deref(), Some("/settingsish belongs to no area of the app"));
    }
}
