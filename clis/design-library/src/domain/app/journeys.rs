//! The ways through the app as pages: one a platform for each area, its frames in the order one is reached from another,
//! with an arrow for every action that leads on.
use super::pages::{cell_name, in_areas, is_entry, page, Listed, Platform, Visit, SCREEN};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};

/// How one listed screen leads to another.
#[derive(Clone, Debug)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub label: String,
    /// The test id or words of the element to press, where the source names it.
    pub element: Option<String>,
    /// The handler that leads on; nothing when a scenario or an address brings the screen up.
    pub event: Option<String>,
}

impl Link {
    fn goes_back(&self) -> bool {
        matches!(self.event.as_deref(), Some("onBack" | "onClose" | "onDismiss"))
    }
}

const PAD: f64 = 96.0;
/// Between two columns: the trunk all ways on share, then an arrow with its words under it.
const BETWEEN: f64 = 384.0;
const TRUNK: f64 = 48.0;
const WORDS: f64 = BETWEEN - TRUNK - 40.0;
/// How far down a frame its first arrow comes in, and how far apart two are.
const ARROW: f64 = 200.0;
const NEXT_ARROW: f64 = 120.0;
const NOTE: f64 = 24.0;
const NOTE_LINE: f64 = 26.0;
/// A character of a note is about half its size wide.
const NOTE_CHARS: usize = 40;
const ROW_GAP: f64 = 128.0;

/// The frames of one page in their places, by their place in the list.
#[derive(Default)]
struct Tree {
    /// `(screen, column, row)`.
    placed: Vec<(usize, usize, usize)>,
    parent: HashMap<usize, usize>,
    starts: Vec<usize>,
}

/// The area's screens by the way each is first reached: from where the area opens, then from each screen nothing leads to.
fn tree(screens: &[&Listed], ways: &[(usize, usize, &Link)]) -> Tree {
    let on: Vec<(usize, usize)> = ways.iter().filter(|(_, _, link)| !link.goes_back()).map(|(from, to, _)| (*from, *to)).collect();
    let led_to: HashSet<usize> = on.iter().map(|(_, to)| *to).collect();
    let mut roots: Vec<usize> = (0..screens.len()).collect();
    roots.sort_by_key(|at| (!is_entry(screens[*at]), led_to.contains(at)));
    let (mut out, mut seen, mut children) = (Tree::default(), HashSet::new(), HashMap::<usize, Vec<usize>>::new());
    for root in roots {
        if !seen.insert(root) {
            continue;
        }
        out.starts.push(root);
        let mut reached = VecDeque::from([root]);
        while let Some(at) = reached.pop_front() {
            for (_, to) in on.iter().filter(|(from, _)| *from == at) {
                if seen.insert(*to) {
                    out.parent.insert(*to, at);
                    children.entry(at).or_default().push(*to);
                    reached.push_back(*to);
                }
            }
        }
    }
    let mut row = 0;
    for start in out.starts.clone() {
        row = place(start, 0, row, &children, &mut out.placed);
    }
    out
}

/// A screen with all it leads to on its right, the first in its own row; answers the next free row.
fn place(at: usize, column: usize, row: usize, children: &HashMap<usize, Vec<usize>>, out: &mut Vec<(usize, usize, usize)>) -> usize {
    out.push((at, column, row));
    let mut next = row;
    for child in children.get(&at).into_iter().flatten() {
        next = place(*child, column + 1, next, children, out);
    }
    next.max(row + 1)
}

/// What no arrow shows: the ways to screens that stand elsewhere, and the ways back.
fn notes(at: usize, screens: &[&Listed], tree: &Tree, ways: &[(usize, usize, &Link)], abroad: &[(usize, &str)]) -> Vec<String> {
    let inside = ways.iter().filter(|(from, to, link)| *from == at && (link.goes_back() || tree.parent.get(to) != Some(from)));
    let inside = inside.map(|(_, to, link)| format!("{} {} · {}", if link.goes_back() { "←" } else { "→" }, screens[*to].name, link.label));
    let mut out: Vec<String> = Vec::new();
    for note in inside.chain(abroad.iter().filter(|(from, _)| *from == at).map(|(_, note)| note.to_string())) {
        if !out.contains(&note) {
            out.push(note);
        }
    }
    out
}

fn high(notes: &[String]) -> f64 {
    notes.iter().map(|note| note.chars().count().div_ceil(NOTE_CHARS) as f64 * NOTE_LINE).sum()
}

fn drawn(area: &str, screens: &[&Listed], tree: &Tree, ways: &[(usize, usize, &Link)], notes: &[Vec<String>], visit: &Visit) -> Value {
    let [width, height] = SCREEN;
    let rows = tree.placed.iter().map(|(_, _, row)| row + 1).max().unwrap_or_default();
    let mut tops = vec![PAD + NOTE_LINE * 2.0];
    for row in 0..rows {
        let tallest = tree.placed.iter().filter(|(_, _, in_row)| *in_row == row).map(|(at, ..)| high(&notes[*at])).fold(0.0, f64::max);
        tops.push(tops[row] + height + NOTE + tallest + ROW_GAP);
    }
    let at: HashMap<usize, [f64; 2]> = tree.placed.iter().map(|(one, column, row)| (*one, [PAD + *column as f64 * (width + BETWEEN), tops[*row]])).collect();
    let name = |one: usize| cell_name(screens[one], visit);
    let frames: Vec<Value> = tree.placed.iter().map(|(one, ..)| {
        let start = tree.starts.contains(one).then(|| if is_entry(screens[*one]) { format!("{area} opens here") } else { "No listed screen leads here".into() });
        json!({ "name": name(*one), "section": screens[*one].route, "x": at[one][0], "y": at[one][1], "start": start, "notes": notes[*one].join("\n"), "notesAt": height + NOTE })
    }).collect();
    let (mut arrows, mut beside) = (Vec::new(), HashMap::<usize, usize>::new());
    for (from, to, link) in ways.iter().filter(|(from, to, link)| !link.goes_back() && tree.parent.get(to) == Some(from)) {
        let earlier = beside.entry(*to).or_default();
        let ([x, y], [end, top]) = (at[from], at[to]);
        let (trunk, into) = (x + width + TRUNK, top + ARROW + *earlier as f64 * NEXT_ARROW);
        *earlier += 1;
        arrows.push(json!({ "label": link.label, "points": [[x + width, y + ARROW], [trunk, y + ARROW], [trunk, into], [end, into]], "given": link.event.is_none(),
            "words": { "x": trunk + 16.0, "y": into + 12.0, "width": WORDS } }));
    }
    let links: Vec<Value> = ways.iter().map(|(from, to, link)| json!({ "from": name(*from), "to": name(*to), "label": link.label, "element": link.element, "arrow": !link.goes_back() && tree.parent.get(to) == Some(from) })).collect();
    json!({ "name": page(&format!("{area} · Journeys"), visit.platform), "grid": page(area, visit.platform), "cell": { "width": width, "height": height }, "frames": frames, "arrows": arrows, "links": links })
}

/// The journeys of each area in one skin, a page for each platform that was visited in it.
pub fn journeys(listed: &[Listed], links: &[Link], visits: &[Visit], skin: &str) -> Result<Vec<Value>, String> {
    let known: HashMap<&str, &Listed> = listed.iter().map(|one| (one.id.as_str(), one)).collect();
    let mut out = Vec::new();
    for (area, screens) in in_areas(listed)? {
        let place: HashMap<&str, usize> = screens.iter().enumerate().map(|(at, one)| (one.id.as_str(), at)).collect();
        let own = || links.iter().filter_map(|link| Some((*place.get(link.from.as_str())?, link)));
        let ways: Vec<(usize, usize, &Link)> = own().filter_map(|(from, link)| Some((from, *place.get(link.to.as_str())?, link))).collect();
        let abroad: Vec<(usize, String)> = own().filter(|(_, link)| !place.contains_key(link.to.as_str())).filter_map(|(from, link)| Some((from, format!("→ {} · {}", known.get(link.to.as_str())?.name, link.label)))).collect();
        let abroad: Vec<(usize, &str)> = abroad.iter().map(|(from, note)| (*from, note.as_str())).collect();
        let tree = tree(&screens, &ways);
        let notes: Vec<Vec<String>> = (0..screens.len()).map(|at| notes(at, &screens, &tree, &ways, &abroad)).collect();
        for visit in Platform::ALL.iter().filter_map(|platform| visits.iter().find(|visit| visit.platform == *platform && visit.skin == skin)) {
            out.push(drawn(area, &screens, &tree, &ways, &notes, visit));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(id: &str, route: &str, state: &str) -> Listed {
        Listed { id: id.into(), name: format!("{route} · {state}"), route: route.into() }
    }

    fn link(from: &str, to: &str, label: &str, event: Option<&str>) -> Link {
        Link { from: from.into(), to: to.into(), label: label.into(), element: event.map(|_| label.to_string()), event: event.map(str::to_string) }
    }

    #[test]
    fn given_an_area_with_ways_on_and_back_when_its_journeys_are_planned_then_each_screen_stands_right_of_the_one_that_leads_to_it() {
        // Given settings that lead to two screens, one by two controls, a way back, a sheet a scenario brings up, a screen nothing leads to, and a way out of the area
        let screens = [listed("about", "/settings/about", "base"), listed("home", "/settings", "base"), listed("lost", "/settings/lost", "base"), listed("profile", "/settings/profile", "base"),
            listed("sheet", "/settings/about", "Sheet open"), listed("tamil", "/tamil", "base")];
        let links = [link("home", "about", "About", Some("href")), link("home", "about", "Logo", Some("onPress")), link("home", "profile", "Profile", Some("href")), link("about", "home", "Back", Some("onBack")),
            link("about", "sheet", "settings.offline", None), link("profile", "about", "Version", Some("onPress")), link("lost", "tamil", "Learn", Some("onPress"))];
        let visit = |platform| Visit { platform, skin: "orca".into(), missed: HashMap::new() };

        // When the journeys are planned for a skin visited on both platforms
        let pages = journeys(&screens, &links, &[visit(Platform::Web), visit(Platform::Ios)], "orca").unwrap();

        // Then the area has a page a platform, which names the page its frames are taken from
        let named: Vec<(&str, &str)> = pages.iter().map(|page| (page["name"].as_str().unwrap(), page["grid"].as_str().unwrap())).collect();
        assert_eq!(named[..2], [("Settings and account · Journeys · iOS", "Settings and account · iOS"), ("Settings and account · Journeys · Web", "Settings and account · Web")]);
        // And where the area opens comes first, each screen a column right of the one that leads to it, and the one nothing leads to in a row of its own
        let frames = pages[0]["frames"].as_array().unwrap();
        let names: Vec<&str> = frames.iter().map(|one| one["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["/settings · base · Orca · iOS", "/settings/about · base · Orca · iOS", "/settings/about · Sheet open · Orca · iOS", "/settings/profile · base · Orca · iOS", "/settings/lost · base · Orca · iOS"]);
        let place = |at: usize, axis: &str| frames[at][axis].as_f64().unwrap();
        assert!(place(0, "x") < place(1, "x") && place(1, "x") < place(2, "x") && place(3, "x") == place(1, "x") && place(4, "x") == place(0, "x"));
        assert!(place(0, "y") == place(2, "y") && place(2, "y") < place(3, "y") && place(3, "y") < place(4, "y"));
        assert_eq!((&frames[0]["start"], &frames[1]["start"], &frames[4]["start"]), (&json!("Settings and account opens here"), &json!(null), &json!("No listed screen leads here")));
        // And every action that leads on has an arrow of its own, the scenario's marked as given
        let arrows: Vec<(&str, bool)> = pages[0]["arrows"].as_array().unwrap().iter().map(|one| (one["label"].as_str().unwrap(), one["given"] == true)).collect();
        assert_eq!(arrows, [("About", false), ("Logo", false), ("Profile", false), ("settings.offline", true)]);
        // And the other ways are noted under their frame: back, to a screen that already stands elsewhere, and out of the area
        let noted: Vec<&str> = [1, 3, 4].map(|at: usize| frames[at]["notes"].as_str().unwrap()).to_vec();
        assert_eq!(noted, ["← /settings · base · Back", "→ /settings/about · base · Version", "→ /tamil · base · Learn"]);
        // And every way inside the area is a link of the prototype
        assert_eq!(pages[0]["links"].as_array().map(Vec::len), Some(6));
    }
}
