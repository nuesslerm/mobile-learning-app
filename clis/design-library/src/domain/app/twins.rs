//! One screen on the iPhone beside the same screen in the browser, element by element, matched on test ids: what is missing
//! on one side, or has another size or place there.
use super::frames::{screen_of, MARKERS};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Two boxes this close, in points, are alike: each platform rounds a line of text its own way.
const CLOSE: f64 = 4.0;
/// And so are two sizes that differ by less than this share, as the lines of a long box add up.
const SHARE: f64 = 0.02;
const KEYBOARD: &str = "XCUIElementTypeKeyboard";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Box {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Box {
    fn read(of: &Value) -> Box {
        let side = |key: &str| of[key].as_f64().unwrap_or_default();
        Box { x: side("x"), y: side("y"), width: side("width"), height: side("height") }
    }

    fn middle_in(&self, [width, height]: [f64; 2]) -> bool {
        let (x, y) = (self.x + self.width / 2.0, self.y + self.height / 2.0);
        (0.0..width).contains(&x) && (0.0..height).contains(&y)
    }

    fn holds(&self, other: &Box) -> bool {
        let spare = 0.5;
        self.x <= other.x + spare && self.y <= other.y + spare && self.x + self.width >= other.x + other.width - spare && self.y + self.height >= other.y + other.height - spare
    }

    fn rounded(&self) -> Value {
        json!([self.x, self.y, self.width, self.height].map(f64::round))
    }
}

struct Element {
    id: String,
    at: Box,
    shown: bool,
}

/// What the iPhone listed under a test id, without the marks of the fixture build and what belongs to the keyboard.
fn on_the_iphone(elements: &Value) -> (Vec<Element>, [f64; 2]) {
    let rows = || elements.as_array().into_iter().flatten();
    let [width, height] = screen_of(elements);
    let bottom = rows().filter(|row| row["type"] == KEYBOARD && row["visible"] == true).map(|row| Box::read(&row["frame"]).y).fold(height, f64::min);
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_string();
    // An element without a test id is listed under its words.
    let own = rows().filter(|row| !text(row, "AXUniqueId").is_empty() && row["AXUniqueId"] != row["AXLabel"] && !text(row, "AXUniqueId").starts_with(MARKERS));
    (own.map(|row| Element { id: text(row, "AXUniqueId"), at: Box::read(&row["frame"]), shown: row["visible"] == true }).collect(), [width, bottom])
}

/// The test ids the page listed, each with its boxes; those end where the screen does.
fn listed(page: &Value) -> Vec<Element> {
    let rows = page["dom"].as_array().into_iter().flatten();
    rows.filter_map(|row| {
        let side = |key: &str| row["bounds"][key].as_f64();
        let (left, top) = (side("left")?, side("top")?);
        Some(Element { id: row["id"].as_str()?.into(), at: Box { x: left, y: top, width: side("right")? - left, height: side("bottom")? - top }, shown: true })
    }).filter(|one| !one.id.starts_with(MARKERS)).collect()
}

/// The elements a person could point at on the page, each once, with its place.
pub fn nameable(page: &Value) -> Vec<(String, [f64; 4])> {
    let mut out: Vec<(String, [f64; 4])> = Vec::new();
    for Element { id, at, .. } in listed(page) {
        if at.width > 0.0 && at.height > 0.0 && !out.iter().any(|(known, _)| *known == id) {
            out.push((id, [at.x, at.y, at.width, at.height]));
        }
    }
    out
}

/// What the page holds under a test id: whole boxes from its layers, and from its list what has no layer of its own.
fn in_the_browser(listed: Vec<Element>, paint: &[Painted], ids: &HashSet<String>) -> Vec<Element> {
    let layered: HashSet<&str> = paint.iter().map(|one| one.name.as_str()).collect();
    let layers = paint.iter().filter(|one| ids.contains(&one.name)).map(|one| Element { id: one.name.clone(), at: one.at, shown: true });
    layers.chain(listed.into_iter().filter(|one| !layered.contains(one.id.as_str()))).collect()
}

/// A layer the page painted, in the order of painting.
struct Painted {
    name: String,
    at: Box,
    solid: bool,
    /// The test ids around it, and where its own layers end.
    around: Vec<String>,
    last: usize,
}

fn painted(layer: &Value, around: &[String], ids: &HashSet<String>, out: &mut Vec<Painted>) {
    let (name, at) = (layer["name"].as_str().unwrap_or_default().to_string(), out.len());
    out.push(Painted { name: name.clone(), at: Box::read(layer), solid: layer["fill"]["alpha"] == json!(1), around: around.to_vec(), last: at });
    let mut inner = around.to_vec();
    if ids.contains(&name) {
        inner.push(name);
    }
    for child in layer["children"].as_array().into_iter().flatten() {
        painted(child, &inner, ids, out);
    }
    out[at].last = out.len();
}

fn by_id(all: &[Element]) -> HashMap<&str, Vec<&Element>> {
    let mut out: HashMap<&str, Vec<&Element>> = HashMap::new();
    for one in all {
        out.entry(&one.id).or_default().push(one);
    }
    out
}

/// How far a pair is off, unless it moved with what holds it or with what stands above it.
fn moved(pair: &(Box, Box), pairs: &[(Box, Box)]) -> Option<[f64; 2]> {
    let (web, ios) = pair;
    let off = |(web, ios): &(Box, Box)| [ios.x - web.x, ios.y - web.y];
    let own = off(pair);
    let holder = pairs.iter().filter(|(other, _)| other != web && other.holds(web)).min_by(|(a, _), (b, _)| (a.width * a.height).total_cmp(&(b.width * b.height)));
    let above = pairs.iter().filter(|(other, _)| other.y + other.height <= web.y + 0.5).max_by(|(a, _), (b, _)| (a.y + a.height).total_cmp(&(b.y + b.height)));
    let alike = |by: [f64; 2], axis: usize| (own[axis] - by[axis]).abs() <= CLOSE;
    // What stands below follows the lower edge of what is above it, so a taller element is the one finding.
    let under = |(web, ios): &(Box, Box)| [ios.x - web.x, ios.y + ios.height - web.y - web.height];
    let with = |axis: usize| alike([0.0; 2], axis) || holder.map(&off).into_iter().chain(above.map(under)).any(|by| alike(by, axis));
    // A box that grew around its middle has not moved.
    let centred = (ios.x + ios.width / 2.0 - web.x - web.width / 2.0).abs() <= CLOSE;
    (!((with(0) || centred) && with(1))).then_some(own)
}

fn resized(web: &Box, ios: &Box) -> Option<[f64; 2]> {
    let differs = |a: f64, b: f64| (a - b).abs() > CLOSE.max(a.max(b) * SHARE);
    (differs(web.width, ios.width) || differs(web.height, ios.height)).then_some([ios.width - web.width, ios.height - web.height])
}

/// Where the browser would show an element only the iPhone has: as far off as what stands above it.
fn expected(ios: &Box, pairs: &[(Box, Box)]) -> Box {
    let above = pairs.iter().filter(|(_, other)| other.y + other.height <= ios.y + 0.5).max_by(|(_, a), (_, b)| (a.y + a.height).total_cmp(&(b.y + b.height)));
    above.map_or(*ios, |(web, other)| Box { y: ios.y - (other.y + other.height - web.y - web.height), ..*ios })
}

pub struct Compared {
    pub matched: usize,
    /// `{element, finding, …}`, in the page's order.
    pub findings: Vec<Value>,
}

/// `elements` is what the iPhone listed, `page` what the browser did, `layers` what the browser painted.
pub fn compare(elements: &Value, page: &Value, layers: &Value) -> Compared {
    let ((phone, view), page) = (on_the_iphone(elements), listed(page));
    let ids: HashSet<String> = phone.iter().chain(&page).map(|one| one.id.clone()).collect();
    let mut paint = Vec::new();
    painted(&layers["root"], &[], &ids, &mut paint);
    let web = in_the_browser(page, &paint, &ids);
    let (ios_by, web_by) = (by_id(&phone), by_id(&web));
    // Painted, and nothing solid painted over the whole of it since.
    let on_top = |one: &Painted| !paint[one.last..].iter().any(|later| later.solid && later.at.holds(&one.at));
    let seen: HashMap<&str, &Painted> = paint.iter().filter(|one| web_by.contains_key(one.name.as_str()) && on_top(one)).map(|one| (one.name.as_str(), one)).collect();

    let mut nth: HashMap<&str, usize> = HashMap::new();
    let (mut pairs, mut findings) = (Vec::new(), Vec::new());
    for one in &web {
        let at = nth.entry(&one.id).or_default();
        let twin = ios_by.get(one.id.as_str()).and_then(|all| all.get(*at));
        *at += 1;
        match twin {
            Some(twin) if twin.shown && (one.at.middle_in(view) || twin.at.middle_in(view)) => pairs.push((&one.id, (one.at, twin.at))),
            Some(twin) if twin.at.middle_in(view) && one.at.middle_in(view) && seen.contains_key(one.id.as_str()) => findings.push(json!({ "element": one.id, "finding": "hidden on the iPhone", "web": one.at.rounded() })),
            Some(_) => {}
            None => {
                // The iPhone lists a control as one element, with nothing of what it holds.
                let inside = seen.get(one.id.as_str()).is_none_or(|layer| layer.around.iter().any(|id| *id != one.id && ios_by.contains_key(id.as_str())));
                if one.at.middle_in(view) && !inside {
                    findings.push(json!({ "element": one.id, "finding": "missing on the iPhone", "web": one.at.rounded() }));
                }
            }
        }
    }
    let boxes: Vec<(Box, Box)> = pairs.iter().map(|(_, pair)| *pair).collect();
    for (id, pair) in &pairs {
        let mut differs = |finding: &str, off: Option<[f64; 2]>| {
            if let Some(off) = off {
                findings.push(json!({ "element": id, "finding": finding, "off": off.map(f64::round), "ios": pair.1.rounded(), "web": pair.0.rounded() }));
            }
        };
        differs("size", resized(&pair.0, &pair.1));
        differs("place", moved(pair, &boxes));
    }
    let mut counted: HashMap<&str, usize> = HashMap::new();
    for one in phone.iter() {
        let at = counted.entry(&one.id).or_default();
        *at += 1;
        // The page's layers end where its screen does.
        if one.shown && one.at.middle_in(view) && expected(&one.at, &boxes).middle_in(view) && web_by.get(one.id.as_str()).map_or(0, Vec::len) < *at {
            findings.push(json!({ "element": one.id, "finding": "missing on the web", "ios": one.at.rounded() }));
        }
    }
    Compared { matched: pairs.len(), findings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ios(kind: &str, id: &str, label: &str, at: [f64; 4], visible: bool) -> Value {
        json!({ "type": kind, "AXUniqueId": id, "AXLabel": label, "visible": visible, "frame": { "x": at[0], "y": at[1], "width": at[2], "height": at[3] } })
    }

    /// The same boxes as the page lists them and as layers, each layer with what it holds.
    fn web(rows: &[(&str, [f64; 4])], root: Value) -> (Value, Value) {
        let dom: Vec<Value> = rows.iter().map(|(id, [x, y, width, height])| json!({ "id": id, "bounds": { "left": x, "top": y, "right": x + width, "bottom": y + height } })).collect();
        (json!({ "dom": dom }), json!({ "root": root }))
    }

    fn layer(name: &str, at: [f64; 4], solid: bool, children: Vec<Value>) -> Value {
        json!({ "name": name, "x": at[0], "y": at[1], "width": at[2], "height": at[3], "fill": { "hex": "#000000", "alpha": u8::from(solid) }, "children": children })
    }

    const SCREEN: [f64; 4] = [0.0, 0.0, 402.0, 874.0];

    fn told(compared: &Compared) -> Vec<(&str, &str)> {
        compared.findings.iter().map(|one| (one["element"].as_str().unwrap(), one["finding"].as_str().unwrap())).collect()
    }

    #[test]
    fn given_a_page_whose_lines_are_lower_on_the_iphone_when_compared_then_only_the_taller_button_is_a_finding_and_not_what_it_pushes_down() {
        // Given a title alike, a button ten points taller on the iPhone, two rows below it that moved down with it, and a bar at the foot that did not
        let [title, save, first, second, bar] = [[16.0, 60.0, 200.0, 24.0], [16.0, 100.0, 120.0, 30.0], [16.0, 140.0, 370.0, 40.0], [16.0, 180.0, 370.0, 40.0], [0.0, 800.0, 402.0, 74.0]];
        let lower = |[x, y, width, height]: [f64; 4]| [x, y + 10.0, width, height];
        let phone = json!([ios("XCUIElementTypeApplication", "Expo Go", "Expo Go", SCREEN, true), ios("XCUIElementTypeStaticText", "Title", "Library", [16.0, 61.0, 201.0, 25.0], true),
            ios("XCUIElementTypeButton", "Save", "Save it", [16.0, 100.0, 120.0, 40.0], true), ios("XCUIElementTypeOther", "First", "", lower(first), true), ios("XCUIElementTypeOther", "Second", "", lower(second), true), ios("XCUIElementTypeOther", "Bar", "", bar, true)]);
        let rows = [("Title", title), ("Save", save), ("First", first), ("Second", second), ("Bar", bar)];
        let (page, layers) = web(&rows, layer("screen", SCREEN, true, rows.iter().map(|(id, at)| layer(id, *at, false, vec![])).collect()));
        // When the two are compared
        let compared = compare(&phone, &page, &layers);
        // Then the button is the one finding, with how much taller it is
        assert_eq!((compared.matched, told(&compared)), (5, vec![("Save", "size")]));
        assert_eq!(compared.findings[0]["off"], json!([0.0, 10.0]));
    }

    #[test]
    fn given_elements_on_one_side_only_when_compared_then_each_is_named_unless_it_is_covered_or_part_of_a_control() {
        // Given a page with a closed drawer under it, a button with an icon of its own, a badge the iPhone lacks, and a row the iPhone has moved aside
        let phone = json!([ios("XCUIElementTypeApplication", "Expo Go", "Expo Go", SCREEN, true), ios("XCUIElementTypeButton", "Open", "Open it", [16.0, 60.0, 44.0, 44.0], true),
            ios("XCUIElementTypeOther", "Row", "", [66.0, 200.0, 300.0, 40.0], true), ios("XCUIElementTypeOther", "Pull", "", [0.0, 300.0, 402.0, 40.0], true), ios("XCUIElementTypeStaticText", "Words", "Words", [0.0, 400.0, 90.0, 20.0], true),
            ios("XCUIElementTypeOther", "fuzzer-fixture-route", "/", [0.0, 0.0, 1.0, 1.0], true), ios(KEYBOARD, "", "", [0.0, 600.0, 402.0, 274.0], true), ios("XCUIElementTypeButton", "dictation", "Dictate", [340.0, 820.0, 44.0, 44.0], true)]);
        let (drawer, open, icon, badge, row) = ([0.0, 0.0, 302.0, 874.0], [16.0, 60.0, 44.0, 44.0], [20.0, 64.0, 20.0, 20.0], [300.0, 60.0, 30.0, 20.0], [16.0, 200.0, 300.0, 40.0]);
        let button = layer("Open", open, true, vec![layer("Icon", icon, false, vec![])]);
        let screen = layer("main", SCREEN, true, vec![button, layer("Badge", badge, true, vec![]), layer("Row", row, false, vec![])]);
        let (page, layers) = web(&[("Drawer", drawer), ("Open", open), ("Icon", icon), ("Badge", badge), ("Row", row)], layer("screen", SCREEN, true, vec![layer("Drawer", drawer, true, vec![]), screen]));
        // When the two are compared
        let compared = compare(&phone, &page, &layers);
        // Then the badge, the row's place and the iPhone's own element are findings; the drawer, the icon, the words, the mark and the keyboard are not
        assert_eq!(told(&compared), [("Badge", "missing on the iPhone"), ("Row", "place"), ("Pull", "missing on the web")]);
    }

    #[test]
    fn given_a_page_with_a_taller_picture_when_compared_then_a_row_it_pushed_off_the_screen_is_not_missing() {
        // Given a picture three hundred points taller in the browser, and a row under it that only the iPhone still shows
        let phone = json!([ios("XCUIElementTypeApplication", "Expo Go", "Expo Go", SCREEN, true), ios("XCUIElementTypeImage", "Picture", "", [0.0, 100.0, 402.0, 500.0], true), ios("XCUIElementTypeOther", "Row", "", [0.0, 620.0, 402.0, 40.0], true)]);
        let picture = [0.0, 100.0, 402.0, 800.0];
        let (page, layers) = web(&[("Picture", picture)], layer("screen", SCREEN, true, vec![layer("Picture", picture, false, vec![])]));
        // When the two are compared
        let compared = compare(&phone, &page, &layers);
        // Then only the picture's size is a finding
        assert_eq!(told(&compared), [("Picture", "size")]);
    }
}
