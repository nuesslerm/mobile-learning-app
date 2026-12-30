//! The screen check's judgement: a screen drawn in Figma from library instances, judged from its geometry alone and
//! against the same screen in the app. Nothing here reads a file or talks to Figma.
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// How far, in points, an instance's component may sit from the same component on the real screen.
const BOX_LIMIT: f64 = 4.0;
/// The smallest side, in points, a tap target may have.
const TAP_LIMIT: f64 = 44.0;
/// Under this, two boxes that touch or a box at an edge is rounding and no defect.
const SLACK: f64 = 0.5;
/// Figma keeps a text's box on whole points, so a text may stand up to a point past the box the web gave it.
const TEXT_SLACK: f64 = 1.0;
const TAPPABLE: [&str; 6] = ["button", "tab", "link", "checkbox", "switch", "menuitem"];

type Rect = [f64; 4];

/// The captured tree of each drawn state, by its component set and state.
pub(crate) type Specimens<'a> = BTreeMap<(String, String), &'a Value>;

struct Layer<'a> {
    parent: Option<usize>,
    kind: &'a str,
    name: &'a str,
    at: Rect,
    extra: &'a Value,
}

/// One frame as `wf figma screen` read it: its layers in reading order, each knowing its parent and its children.
struct Drawn<'a> {
    size: [f64; 2],
    layers: Vec<Layer<'a>>,
    children: Vec<Vec<usize>>,
    roots: Vec<usize>,
    labels: BTreeMap<usize, String>,
}

fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn rect(layer: &Value) -> Rect {
    ["x", "y", "width", "height"].map(|side| layer[side].as_f64().unwrap_or_default())
}

/// How far two boxes lie over each other across and down, when they do by more than the slack.
fn overlap(a: Rect, b: Rect) -> Option<[f64; 2]> {
    let across = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let down = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    (across > SLACK && down > SLACK).then_some([rounded(across), rounded(down)])
}

/// The first layer of a captured tree that is the root of the component, as the child to take at each level.
fn component_path(capture: &Value, set: &str) -> Option<Vec<usize>> {
    if capture["components"].as_array().is_some_and(|names| names.iter().any(|name| name == set)) {
        return Some(Vec::new());
    }
    capture["children"].as_array()?.iter().enumerate().find_map(|(at, child)| {
        let mut path = component_path(child, set)?;
        path.insert(0, at);
        Some(path)
    })
}

/// Every component of the real screen that stands in no other one: the names it carries and its box.
fn real_components<'a>(layer: &'a Value, into: &mut Vec<(&'a Vec<Value>, Rect)>) {
    if let Some(names) = layer["components"].as_array().filter(|names| !names.is_empty()) {
        into.push((names, rect(layer)));
        return;
    }
    for child in layer["children"].as_array().into_iter().flatten() {
        real_components(child, into);
    }
}

/// The real screen's components that carry a name, in reading order.
fn named<'a>(all: &'a [(&'a Vec<Value>, Rect)], set: &'a str) -> impl Iterator<Item = Rect> + 'a {
    all.iter().filter(move |(names, _)| names.iter().any(|name| name == set)).map(|(_, at)| *at)
}

#[derive(Default)]
struct Inner {
    overlap: Vec<Value>,
    small: Vec<Value>,
    shape: Vec<Value>,
}

impl<'a> Drawn<'a> {
    fn read(screen: &'a Value) -> Result<Self, String> {
        let rows = screen["layers"].as_array().ok_or("a screen has no layers: save what the script answered as it is")?;
        let mut layers = Vec::with_capacity(rows.len());
        for row in rows {
            let number = |at: usize| row[at].as_f64();
            let (Some(parent), Some(kind), Some(name), Some(x), Some(y), Some(width), Some(height)) = (row[0].as_i64(), row[1].as_str(), row[2].as_str(), number(3), number(4), number(5), number(6)) else {
                return Err(format!("{row} is not a layer row: save what the script answered as it is"));
            };
            layers.push(Layer { parent: usize::try_from(parent).ok(), kind, name, at: [x, y, width, height], extra: &row[7] });
        }
        let mut children = vec![Vec::new(); layers.len()];
        let mut roots = Vec::new();
        for (at, layer) in layers.iter().enumerate() {
            match layer.parent.filter(|parent| *parent < at) {
                Some(parent) => children[parent].push(at),
                None => roots.push(at),
            }
        }
        let size = [0, 1].map(|side| screen["size"][side].as_f64().unwrap_or_default());
        let mut drawn = Drawn { size, layers, children, roots, labels: BTreeMap::new() };
        let mut seen = BTreeMap::<&str, usize>::new();
        for at in drawn.instances() {
            let nth = seen.entry(drawn.set(at)).or_default();
            *nth += 1;
            drawn.labels.insert(at, format!("{} {nth}", drawn.set(at)));
        }
        Ok(drawn)
    }

    fn instances(&self) -> Vec<usize> {
        (0..self.layers.len()).filter(|at| self.layers[*at].kind == "i").collect()
    }

    fn set(&self, at: usize) -> &'a str {
        self.layers[at].extra[0].as_str().unwrap_or_default()
    }

    fn state(&self, at: usize) -> &'a str {
        self.layers[at].extra[1].as_str().unwrap_or_default()
    }

    /// `c` it hides what overflows, `v` and `h` it scrolls that way, `a` it is placed out of its parent's flow.
    fn flags(&self, at: usize) -> &'a str {
        let layer = &self.layers[at];
        let own = if layer.kind == "i" { &layer.extra[3] } else { layer.extra };
        own.as_str().unwrap_or_default()
    }

    fn ancestors(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.layers[at].parent, |parent| self.layers[*parent].parent)
    }

    /// The instance a layer is drawn by, itself when it is one.
    fn owner(&self, at: usize) -> Option<usize> {
        std::iter::once(at).chain(self.ancestors(at)).find(|layer| self.layers[*layer].kind == "i")
    }

    fn label(&self, at: usize) -> String {
        self.labels.get(&at).cloned().unwrap_or_else(|| self.layers[at].name.to_string())
    }

    /// The layers the screen's author placed: everything that is not drawn by an instance.
    fn placed(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.layers.len()).filter(|at| self.owner(*at).is_none_or(|owner| owner == *at))
    }

    /// What stands past the screen's edges, other than along the way an ancestor scrolls.
    fn overflow(&self) -> Vec<Value> {
        let [wide, high] = self.size;
        let past = |layer: usize| {
            let scrolls = |way: char| self.ancestors(layer).any(|above| self.flags(above).contains(way));
            let [x, y, width, height] = self.layers[layer].at;
            let across = if scrolls('h') { 0.0 } else { (-x).max(x + width - wide).max(0.0) };
            let down = if scrolls('v') { 0.0 } else { (-y).max(y + height - high).max(0.0) };
            (across > SLACK || down > SLACK).then(|| json!({ "layer": self.label(layer), "by": [rounded(across), rounded(down)] }))
        };
        self.placed().filter_map(past).collect()
    }

    /// Placed neighbours in one flow that lie over each other.
    fn placed_overlap(&self) -> Vec<Value> {
        let placed: Vec<usize> = self.placed().collect();
        let groups = std::iter::once(&self.roots).chain(placed.iter().filter(|at| self.layers[**at].kind == "f").map(|at| &self.children[*at]));
        let mut found = Vec::new();
        for group in groups {
            let flowing: Vec<usize> = group.iter().copied().filter(|at| !self.flags(*at).contains('a')).collect();
            for (nth, first) in flowing.iter().enumerate() {
                for second in &flowing[nth + 1..] {
                    if let Some(by) = overlap(self.layers[*first].at, self.layers[*second].at) {
                        found.push(json!({ "a": self.label(*first), "b": self.label(*second), "by": by }));
                    }
                }
            }
        }
        found
    }

    /// One instance against the capture it was drawn from, level by level: neighbours that stood apart there and lie
    /// over each other here, and tap targets under the limit.
    fn inner(&self, at: usize, capture: &Value, label: &str, found: &mut Inner) {
        let [_, _, width, height] = self.layers[at].at;
        if capture["role"].as_str().is_some_and(|role| TAPPABLE.contains(&role)) && width.min(height) < TAP_LIMIT - SLACK {
            let target = capture["id"].as_str().or(capture["name"].as_str()).unwrap_or_default();
            found.small.push(json!({ "in": label, "target": target, "size": [rounded(width), rounded(height)] }));
        }
        if capture["type"] != "frame" {
            return;
        }
        let (here, there) = (&self.children[at], capture["children"].as_array().map(Vec::as_slice).unwrap_or_default());
        if here.len() != there.len() {
            found.shape.push(json!({ "in": label, "layer": self.layers[at].name, "figma": here.len(), "capture": there.len() }));
            return;
        }
        let in_flow = |layer: &Value| layer["absolute"] != json!(true);
        for (nth, (first, first_there)) in here.iter().zip(there).enumerate() {
            for (second, second_there) in here.iter().zip(there).skip(nth + 1) {
                let apart = in_flow(first_there) && in_flow(second_there) && overlap(rect(first_there), rect(second_there)).is_none();
                if let Some(by) = overlap(self.layers[*first].at, self.layers[*second].at).filter(|_| apart) {
                    found.overlap.push(json!({ "in": label, "a": self.layers[*first].name, "b": self.layers[*second].name, "by": by }));
                }
            }
            self.inner(*first, first_there, label, found);
        }
    }

    /// Each text that stands past its parent's sides, by its instance, its words and which such text of the instance it is.
    fn past_parent(&self) -> BTreeMap<(String, String, usize), f64> {
        let mut texts = BTreeMap::new();
        let mut seen = BTreeMap::<(String, String), usize>::new();
        for (at, layer) in self.layers.iter().enumerate().filter(|(_, layer)| layer.kind == "t") {
            let within = self.owner(at).map(|owner| self.label(owner)).unwrap_or_default();
            let words = layer.extra.as_str().unwrap_or_default().to_string();
            let nth = seen.entry((within.clone(), words.clone())).or_default();
            *nth += 1;
            let Some([left, _, width, _]) = layer.parent.map(|parent| self.layers[parent].at) else { continue };
            let by = (left - layer.at[0]).max(layer.at[0] + layer.at[2] - left - width);
            if by > TEXT_SLACK {
                texts.insert((within, words, *nth), rounded(by));
            }
        }
        texts
    }

    fn order(&self) -> Vec<&'a str> {
        self.instances().into_iter().map(|at| self.set(at)).collect()
    }

    /// The layer an instance draws at a capture's path, when the instance still has that shape.
    fn at_path(&self, instance: usize, path: &[usize]) -> Option<usize> {
        path.iter().try_fold(instance, |at, child| self.children[at].get(*child).copied())
    }
}

/// One screen judged: its layout defects, how far each instance's component sits from the same component of the real
/// screen, and `pass`. `base` is the same screen in the skin the others are compared with; `real` is the root layer of
/// the real screen in this screen's skin.
pub(crate) fn judge(screen: &Value, base: Option<&Value>, specimens: &Specimens, real: &Value) -> Result<Value, String> {
    let drawn = Drawn::read(screen)?;
    let base = base.map(Drawn::read).transpose()?;
    let instances = drawn.instances();
    let mut inner = Inner::default();
    let mut real_all = Vec::new();
    real_components(real, &mut real_all);
    let (mut boxes, mut missing, mut taken) = (Vec::new(), Vec::new(), BTreeMap::<&str, usize>::new());
    for at in &instances {
        let (set, state, label) = (drawn.set(*at), drawn.state(*at), drawn.label(*at));
        let nth = taken.entry(set).or_default();
        let app = named(&real_all, set).nth(*nth);
        *nth += 1;
        let Some(capture) = specimens.get(&(set.to_string(), state.to_string())) else {
            inner.shape.push(json!({ "in": label, "state": state, "capture": Value::Null }));
            continue;
        };
        drawn.inner(*at, capture, &label, &mut inner);
        let component = component_path(capture, set).and_then(|path| drawn.at_path(*at, &path)).unwrap_or(*at);
        let figma = drawn.layers[component].at;
        match app {
            Some(app) => {
                let off = figma.iter().zip(app).map(|(here, there)| (here - there).abs()).fold(0.0, f64::max);
                boxes.push(json!({ "component": label, "figma": figma, "app": app.map(rounded), "off": rounded(off) }));
            }
            None => missing.push(json!(label)),
        }
    }
    let unmatched: BTreeMap<&str, usize> = taken.iter().filter_map(|(set, count)| {
        let real = named(&real_all, set).count();
        (real > *count).then(|| (*set, real - count))
    }).collect();
    let worst = boxes.iter().filter_map(|row| row["off"].as_f64()).fold(0.0, f64::max);

    let past = drawn.past_parent();
    let base_past = base.as_ref().map(Drawn::past_parent);
    let text = |((within, words, _), by): (&(String, String, usize), &f64)| json!({ "in": within, "text": words, "by": by });
    let clipped: Vec<Value> = past.iter().filter(|(key, _)| base_past.as_ref().is_some_and(|base| !base.contains_key(*key))).map(text).collect();
    let order: Vec<Value> = match base.as_ref().map(Drawn::order) {
        Some(base) if base != drawn.order() => {
            let at = base.iter().zip(drawn.order()).take_while(|(there, here)| **there == *here).count();
            vec![json!({ "at": at + 1, "here": drawn.order().get(at), "base": base.get(at) })]
        }
        _ => Vec::new(),
    };
    let skins = screen["skins"].as_array().map_or(0, Vec::len);
    let mut overlaps = drawn.placed_overlap();
    overlaps.append(&mut inner.overlap);
    let overflow = drawn.overflow();
    let pass = skins == 1 && overflow.is_empty() && overlaps.is_empty() && clipped.is_empty() && inner.small.is_empty() && order.is_empty() && inner.shape.is_empty() && missing.is_empty() && worst <= BOX_LIMIT;
    Ok(json!({
        "screen": screen["name"], "skins": screen["skins"], "instances": instances.len(), "layers": drawn.layers.len(),
        "overflow": overflow, "overlap": overlaps, "clippedText": clipped, "textPastParent": past.iter().map(text).collect::<Vec<_>>(),
        "smallTargets": inner.small, "order": order, "shape": inner.shape,
        "boxes": boxes, "worst": worst, "missing": missing, "unmatched": unmatched,
        "limits": { "box": BOX_LIMIT, "tap": TAP_LIMIT }, "pass": pass,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(name: &str, at: Rect, more: Value) -> Value {
        let mut layer = json!({ "type": "frame", "name": name, "x": at[0], "y": at[1], "width": at[2], "height": at[3] });
        for (key, value) in more.as_object().into_iter().flatten() {
            layer[key] = value.clone();
        }
        layer
    }

    /// A bar of two cells that grow along it, as the showcase shows it at 200 wide: each cell a tab of 100 by 48.
    fn bar_capture() -> Value {
        let cell = |x: f64| frame("Cell", [x, 0.0, 100.0, 48.0], json!({ "role": "tab" }));
        frame("ShowcaseSpecimen", [0.0, 0.0, 200.0, 48.0], json!({ "children": [frame("div", [0.0, 0.0, 200.0, 48.0], json!({ "components": ["Bar"], "children": [cell(0.0), cell(100.0)] }))] }))
    }

    /// The bar as an instance at (0, 100), 300 wide, its two cells where `cells` puts them.
    fn bar_screen(skin: &str, cells: [Rect; 2]) -> Value {
        json!({ "name": format!("Home / {skin}"), "skins": [skin], "size": [300, 400], "layers": [
            [-1, "i", "Bar", 0, 100, 300, 48, ["Bar", "default", skin, ""]],
            [0, "f", "box", 0, 100, 300, 48],
            [1, "f", "Cell", cells[0][0], cells[0][1], cells[0][2], cells[0][3]],
            [1, "f", "Cell", cells[1][0], cells[1][1], cells[1][2], cells[1][3]],
        ] })
    }

    fn real_bar(at: Rect) -> Value {
        frame("Home", [0.0, 0.0, 300.0, 400.0], json!({ "children": [frame("div", at, json!({ "components": ["Bar"] }))] }))
    }

    #[test]
    fn given_a_screen_that_sits_where_the_app_puts_it_when_judged_then_it_passes_with_each_box_named() {
        // Given a bar drawn 300 wide at (0, 100) with its cells side by side, and the app's bar 2 points lower
        let (capture, real) = (bar_capture(), real_bar([0.0, 102.0, 300.0, 48.0]));
        let specimens = Specimens::from([(("Bar".to_string(), "default".to_string()), &capture)]);
        let screen = bar_screen("orca", [[0.0, 100.0, 150.0, 48.0], [150.0, 100.0, 150.0, 48.0]]);
        // When it is judged against itself as the base
        let judged = judge(&screen, Some(&screen), &specimens, &real).unwrap();
        // Then it passes, and the bar's box is beside the app's with how far it is off
        assert_eq!(judged["pass"], true, "{judged}");
        assert_eq!(judged["boxes"], json!([{ "component": "Bar 1", "figma": [0.0, 100.0, 300.0, 48.0], "app": [0.0, 102.0, 300.0, 48.0], "off": 2.0 }]));
        assert_eq!((&judged["worst"], &judged["instances"], &judged["layers"]), (&json!(2.0), &json!(1), &json!(4)));
    }

    #[test]
    fn given_cells_stretched_over_each_other_and_a_bar_far_from_the_apps_when_judged_then_each_defect_is_named_and_it_fails() {
        // Given the bar's cells each stretched to 200, a second cell only 30 high, and the app's bar 10 points lower
        let (capture, real) = (bar_capture(), real_bar([0.0, 110.0, 300.0, 48.0]));
        let specimens = Specimens::from([(("Bar".to_string(), "default".to_string()), &capture)]);
        let screen = bar_screen("orca", [[0.0, 100.0, 200.0, 48.0], [100.0, 100.0, 200.0, 30.0]]);
        // When it is judged
        let judged = judge(&screen, None, &specimens, &real).unwrap();
        // Then the overlap, the small target and the box off by more than the limit are each there, and it fails
        assert_eq!(judged["overlap"], json!([{ "in": "Bar 1", "a": "Cell", "b": "Cell", "by": [100.0, 30.0] }]));
        assert_eq!(judged["smallTargets"], json!([{ "in": "Bar 1", "target": "Cell", "size": [200.0, 30.0] }]));
        assert_eq!((&judged["worst"], &judged["pass"]), (&json!(10.0), &json!(false)), "{judged}");
    }

    #[test]
    fn given_a_skin_that_differs_from_the_base_when_judged_then_overflow_order_and_cut_text_are_named() {
        // Given the base: a title that fits its box, then a bar, in a list that scrolls down
        let screen = |skin: &str, title_width: f64, first: &str, bar_x: f64| json!({ "name": format!("Home / {skin}"), "skins": [skin], "size": [300, 400], "layers": [
            [-1, "f", "List", 0, 0, 300, 400, "cv"],
            [0, "i", first, 0, 380, 300, 48, [first, "default", skin, ""]],
            [1, "f", "box", 10, 380, 100, 20],
            [2, "t", "Title", 10, 380, title_width, 20, "Two Sum"],
            [-1, "i", "Bar", bar_x, 100, 300, 48, ["Bar", "default", skin, "a"]],
        ] });
        let base = screen("tamagui", 100.0, "Row", 0.0);
        let (capture, real) = (bar_capture(), frame("Home", [0.0, 0.0, 300.0, 400.0], json!({})));
        let specimens = Specimens::from([(("Bar".to_string(), "default".to_string()), &capture)]);
        // When a skin with a wider title, another first component and a bar pushed 20 points off the side is judged
        let judged = judge(&screen("orca", 130.0, "Card", 20.0), Some(&base), &specimens, &real).unwrap();
        // Then the bar's overflow, the changed order and the cut title are named; the row past the list's end is not
        assert_eq!(judged["overflow"], json!([{ "layer": "Bar 1", "by": [20.0, 0.0] }]));
        assert_eq!(judged["order"], json!([{ "at": 1, "here": "Card", "base": "Row" }]));
        assert_eq!(judged["clippedText"], json!([{ "in": "Card 1", "text": "Two Sum", "by": 30.0 }]));
        assert_eq!(judged["pass"], false);
    }
}
