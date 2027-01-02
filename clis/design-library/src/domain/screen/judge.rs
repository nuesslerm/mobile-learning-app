//! The screen check's judgement: a screen drawn in Figma from library instances, judged from its geometry alone and
//! against the same screen in the app. Nothing here reads a file or talks to Figma.
use crate::domain::tokens::{Tokens, RADIUS, SPACE};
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
/// The variable collections generated from the code: a value that follows one of these is the app's.
const GENERATED: [&str; 5] = ["Space", "Radius", "Font size", "Scheme", "Skin"];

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

/// One frame as `wf design screen` read it: its layers in reading order, each knowing its parent and its children.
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

fn held(layer: &Value) -> &[Value] {
    layer["children"].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn is_component(layer: &Value) -> bool {
    layer["components"].as_array().is_some_and(|names| !names.is_empty())
}

/// Every component of the real screen that stands in no other one.
fn real_components<'a>(layer: &'a Value, into: &mut Vec<&'a Value>) {
    if is_component(layer) {
        into.push(layer);
        return;
    }
    for child in layer["children"].as_array().into_iter().flatten() {
        real_components(child, into);
    }
}

/// The real screen's components that carry a name, in reading order.
fn named<'a>(all: &'a [&'a Value], set: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    all.iter().copied().filter(move |layer| layer["components"].as_array().is_some_and(|names| names.iter().any(|name| name == set)))
}

/// The most one of two boxes' four numbers is apart.
fn apart(a: Rect, b: Rect) -> f64 {
    a.iter().zip(b).map(|(here, there)| (here - there).abs()).fold(0.0, f64::max)
}

/// A tap target: its instance, its name and its drawn size.
type Target = (String, String, [f64; 2]);

#[derive(Default)]
struct Inner {
    overlap: Vec<Value>,
    targets: Vec<Target>,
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
        if capture["role"].as_str().is_some_and(|role| TAPPABLE.contains(&role)) {
            // The accessible label is what skins share: one names a control by test id, another by the label alone.
            let target = ["label", "id", "name"].iter().find_map(|key| capture[*key].as_str()).unwrap_or_default();
            found.targets.push((label.to_string(), target.to_string(), [rounded(width), rounded(height)]));
        }
        if capture["type"] != "frame" {
            return;
        }
        let (here, there) = (&self.children[at], held(capture));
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

    /// The layers under `at` past the limit from the same layer of the app's component, each read from its component's
    /// corner; the outermost of a branch only. A text is skipped, and a component of its own is compared, not entered.
    fn inside(&self, at: usize, capture: &Value, app: &Value, corners: [Rect; 2], label: &str, found: &mut Vec<Value>) {
        let (here, shown, there) = (&self.children[at], held(capture), held(app));
        if here.len() != there.len() || here.len() != shown.len() {
            return;
        }
        let from = |at: Rect, corner: Rect| [at[0] - corner[0], at[1] - corner[1], at[2], at[3]];
        for ((child, shown), theirs) in here.iter().zip(shown).zip(there) {
            let layer = &self.layers[*child];
            if layer.kind == "t" {
                continue;
            }
            let off = apart(from(layer.at, corners[0]), from(rect(theirs), corners[1]));
            if off > BOX_LIMIT {
                found.push(json!({ "in": label, "layer": layer.name, "figma": layer.at, "app": rect(theirs).map(rounded), "off": rounded(off) }));
            } else if !is_component(shown) && !is_component(theirs) {
                self.inside(*child, shown, theirs, corners, label, found);
            }
        }
    }

    fn order(&self) -> Vec<&'a str> {
        self.instances().into_iter().map(|at| self.set(at)).collect()
    }

    /// The layer an instance draws at a capture's path, when the instance still has that shape.
    fn at_path(&self, instance: usize, path: &[usize]) -> Option<usize> {
        path.iter().try_fold(instance, |at, child| self.children[at].get(*child).copied())
    }
}

/// Each tap target of a screen's instances by its instance, its name and which target of that name it is there.
fn targets_of(found: &[Target]) -> BTreeMap<(&str, &str, usize), [f64; 2]> {
    let mut seen = BTreeMap::<(&str, &str), usize>::new();
    found.iter().map(|(within, target, size)| {
        let nth = seen.entry((within, target)).or_default();
        *nth += 1;
        ((within.as_str(), target.as_str(), *nth), *size)
    }).collect()
}

fn smaller_side(size: [f64; 2]) -> f64 {
    size[0].min(size[1])
}

/// One screen judged: its layout defects, how far each instance's component and the layers inside it sit from the same
/// ones of the real screen, and `pass`. `base` is the same screen in the skin the others are compared with; `real` is
/// the root layer of the real screen in this screen's skin. A tap target under the limit is a defect when the base draws
/// it larger: the base comes with its own captures, which say what its tap targets are.
pub(crate) fn judge(screen: &Value, base: Option<(&Value, &Specimens)>, specimens: &Specimens, real: &Value) -> Result<Value, String> {
    let drawn = Drawn::read(screen)?;
    let base_targets = match base {
        Some((frame, captures)) => {
            let frame = Drawn::read(frame)?;
            let mut found = Inner::default();
            for at in frame.instances() {
                if let Some(capture) = captures.get(&(frame.set(at).to_string(), frame.state(at).to_string())) {
                    frame.inner(at, capture, &frame.label(at), &mut found);
                }
            }
            Some(found.targets)
        }
        None => None,
    };
    let base = base.map(|(frame, _)| Drawn::read(frame)).transpose()?;
    let instances = drawn.instances();
    let mut inner = Inner::default();
    let mut real_all = Vec::new();
    real_components(real, &mut real_all);
    let (mut boxes, mut inside, mut missing, mut taken) = (Vec::new(), Vec::new(), Vec::new(), BTreeMap::<&str, usize>::new());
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
        let path = component_path(capture, set).unwrap_or_default();
        let component = drawn.at_path(*at, &path).unwrap_or(*at);
        let shown = path.iter().fold(*capture, |layer, child| &layer["children"][*child]);
        let figma = drawn.layers[component].at;
        match app {
            Some(app) => {
                boxes.push(json!({ "component": label, "figma": figma, "app": rect(app).map(rounded), "off": rounded(apart(figma, rect(app))) }));
                drawn.inside(component, shown, app, [figma, rect(app)], &label, &mut inside);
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
    let all_targets = targets_of(&inner.targets);
    let under: Vec<_> = all_targets.iter().filter(|(_, size)| smaller_side(**size) < TAP_LIMIT - SLACK).collect();
    let row = |((within, target, _), size): &(&(&str, &str, usize), &[f64; 2])| json!({ "in": within, "target": target, "size": size });
    let base_sizes = base_targets.as_deref().map(targets_of);
    let small: Vec<Value> = under.iter().filter_map(|found| {
        let theirs = base_sizes.as_ref()?.get(found.0).copied();
        let shrunk = theirs.is_none_or(|theirs| smaller_side(theirs) - smaller_side(*found.1) > SLACK);
        shrunk.then(|| {
            let mut row = row(found);
            row["base"] = json!(theirs);
            row
        })
    }).collect();
    let pass = skins == 1 && overflow.is_empty() && overlaps.is_empty() && clipped.is_empty() && small.is_empty() && order.is_empty() && inner.shape.is_empty() && missing.is_empty() && inside.is_empty() && worst <= BOX_LIMIT;
    Ok(json!({
        "screen": screen["name"], "skins": screen["skins"], "instances": instances.len(), "layers": drawn.layers.len(),
        "overflow": overflow, "overlap": overlaps, "clippedText": clipped, "textPastParent": past.iter().map(text).collect::<Vec<_>>(),
        "smallTargets": small, "targetsUnderLimit": under.iter().map(row).collect::<Vec<_>>(), "order": order, "shape": inner.shape,
        "boxes": boxes, "worst": worst, "inside": inside, "missing": missing, "unmatched": unmatched,
        "limits": { "box": BOX_LIMIT, "tap": TAP_LIMIT }, "pass": pass,
    }))
}

/// What the screen's author set by hand instead of taking it from the library: `unbound`, a colour, gap, padding or
/// corner of a placed frame that follows no generated variable, or a frame without auto-layout; and `foreign`, a placed
/// layer that is neither frame nor instance. The screen frame's own padding is the device's safe area and is left out.
pub(crate) fn by_hand(screen: &Value, tokens: &Tokens) -> [Vec<Value>; 2] {
    let mut unbound = Vec::new();
    let mut read = |layer: &Value, uses: &Value, is_screen: bool| {
        for used in uses.as_array().into_iter().flatten() {
            let (what, value, follows) = (used[0].as_str().unwrap_or_default(), &used[1], used[2].as_str().unwrap_or_default());
            let generated = follows.split_once('/').is_some_and(|(collection, _)| GENERATED.contains(&collection));
            if generated || (is_screen && what == "padding") {
                continue;
            }
            let kind = match what {
                "gap" | "padding" => Some(&SPACE),
                "radius" => Some(&RADIUS),
                _ => None,
            };
            let token = kind.zip(value.as_f64()).and_then(|(kind, value)| tokens.named(kind, value));
            unbound.push(json!({ "layer": layer, "what": what, "value": value, "follows": (!follows.is_empty()).then_some(follows), "token": token }));
        }
    };
    read(&screen["name"], &screen["uses"], true);
    for row in screen["layers"].as_array().into_iter().flatten().filter(|row| row[1] == "f") {
        read(&row[2], &row[8], false);
    }
    let foreign = screen["foreign"].as_array().into_iter().flatten().map(|one| json!({ "layer": one[0], "type": one[1] })).collect();
    [unbound, foreign]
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
        let judged = judge(&screen, Some((&screen, &specimens)), &specimens, &real).unwrap();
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
        // Then the overlap, the target under the limit and the box off by more than the limit are each there, and it fails
        assert_eq!(judged["overlap"], json!([{ "in": "Bar 1", "a": "Cell", "b": "Cell", "by": [100.0, 30.0] }]));
        assert_eq!(judged["targetsUnderLimit"], json!([{ "in": "Bar 1", "target": "Cell", "size": [200.0, 30.0] }]));
        assert_eq!((&judged["worst"], &judged["pass"]), (&json!(10.0), &json!(false)), "{judged}");
    }

    #[test]
    fn given_a_target_as_small_as_the_bases_and_one_the_skin_shrank_when_judged_then_only_the_shrunk_one_fails() {
        // Given the base's bar: its first cell 42 high, under the limit as the app draws it, its second 48
        let (capture, real) = (bar_capture(), real_bar([0.0, 100.0, 300.0, 48.0]));
        let specimens = Specimens::from([(("Bar".to_string(), "default".to_string()), &capture)]);
        let base = bar_screen("tamagui", [[0.0, 100.0, 150.0, 42.0], [150.0, 100.0, 150.0, 48.0]]);
        // When a skin that keeps the first cell at 42 and draws the second 40 high is judged against it
        let screen = bar_screen("orca", [[0.0, 100.0, 150.0, 42.0], [150.0, 100.0, 150.0, 40.0]]);
        let judged = judge(&screen, Some((&base, &specimens)), &specimens, &real).unwrap();
        // Then both are listed under the limit, and only the one the base draws larger is a defect
        let cell = |height: f64| json!({ "in": "Bar 1", "target": "Cell", "size": [150.0, height] });
        assert_eq!(judged["targetsUnderLimit"], json!([cell(42.0), cell(40.0)]));
        assert_eq!(judged["smallTargets"], json!([{ "in": "Bar 1", "target": "Cell", "size": [150.0, 40.0], "base": [150.0, 48.0] }]));
        assert_eq!(judged["pass"], false, "{judged}");
        // And the base's own frame, with nothing to compare, lists its small cell and does not fail on it
        let own = judge(&base, None, &specimens, &real).unwrap();
        assert_eq!((&own["smallTargets"], &own["targetsUnderLimit"], &own["pass"]), (&json!([]), &json!([cell(42.0)]), &json!(true)), "{own}");
    }

    #[test]
    fn given_a_base_that_names_a_target_by_test_id_and_a_skin_by_its_label_when_judged_then_the_label_pairs_them() {
        // Given the base's bar, each cell named by its test id and labelled, and a skin's bar whose cells carry the label alone
        let bar = |first: Value, second: Value| {
            let cell = |x: f64, named: Value| frame(named["name"].clone().as_str().unwrap(), [x, 0.0, 100.0, 48.0], named);
            frame("ShowcaseSpecimen", [0.0, 0.0, 200.0, 48.0], json!({ "children": [frame("div", [0.0, 0.0, 200.0, 48.0], json!({ "components": ["Bar"], "children": [cell(0.0, first), cell(100.0, second)] }))] }))
        };
        let theirs = bar(json!({ "name": "bar-back", "id": "bar-back", "label": "Back", "role": "button" }), json!({ "name": "bar-more", "id": "bar-more", "label": "More", "role": "button" }));
        let ours = bar(json!({ "name": "Back", "role": "button" }), json!({ "name": "More", "role": "button" }));
        let key = ("Bar".to_string(), "default".to_string());
        let (base_specimens, specimens) = (Specimens::from([(key.clone(), &theirs)]), Specimens::from([(key, &ours)]));
        let real = real_bar([0.0, 100.0, 300.0, 48.0]);
        let base = bar_screen("tamagui", [[0.0, 100.0, 150.0, 36.0], [150.0, 100.0, 150.0, 48.0]]);
        // When the skin, which keeps the first cell at 36 high and draws the second 36 high, is judged against the base
        let screen = bar_screen("orca", [[0.0, 100.0, 150.0, 36.0], [150.0, 100.0, 150.0, 36.0]]);
        let judged = judge(&screen, Some((&base, &base_specimens)), &specimens, &real).unwrap();
        // Then only the cell the base draws larger is a defect, beside the base's size of the cell with the same label
        assert_eq!(judged["smallTargets"], json!([{ "in": "Bar 1", "target": "More", "size": [150.0, 36.0], "base": [150.0, 48.0] }]), "{judged}");
        // And the base's own frame lists its small cell by the label
        let own = judge(&base, None, &base_specimens, &real).unwrap();
        assert_eq!(own["targetsUnderLimit"], json!([{ "in": "Bar 1", "target": "Back", "size": [150.0, 36.0] }]), "{own}");
    }

    #[test]
    fn given_an_instance_whose_inside_stays_narrow_where_the_apps_stretches_when_judged_then_the_layer_is_named_and_it_fails() {
        // Given a card shown 200 wide with a field that fills it, drawn 300 wide with the field still 180 wide in its middle
        let card = |at: Rect, field: Rect| frame("div", at, json!({ "components": ["Card"], "children": [frame("Field", field, json!({ "children": [frame("Icon", [field[0], field[1], 20.0, 20.0], json!({}))] }))] }));
        let capture = frame("ShowcaseSpecimen", [0.0, 0.0, 200.0, 60.0], json!({ "children": [card([0.0, 0.0, 200.0, 60.0], [10.0, 10.0, 180.0, 40.0])] }));
        let specimens = Specimens::from([(("Card".to_string(), "default".to_string()), &capture)]);
        let screen = json!({ "name": "Chat / orca", "skins": ["orca"], "size": [300, 400], "layers": [
            [-1, "i", "Card", 0, 100, 300, 60, ["Card", "default", "orca", ""]],
            [0, "f", "box", 0, 100, 300, 60],
            [1, "f", "Field", 60, 110, 180, 40],
            [2, "f", "Icon", 60, 110, 20, 20],
        ] });
        let app = |field: Rect| frame("Chat", [0.0, 0.0, 300.0, 400.0], json!({ "children": [card([0.0, 102.0, 300.0, 60.0], field)] }));
        // When it is judged against the app, whose card is 2 points lower and whose field fills the card
        let judged = judge(&screen, None, &specimens, &app([10.0, 112.0, 280.0, 40.0])).unwrap();
        // Then the card's own box is within the limit, the field is named once with how far it is off inside the card, and it fails
        assert_eq!(judged["worst"], json!(2.0));
        assert_eq!(judged["inside"], json!([{ "in": "Card 1", "layer": "Field", "figma": [60.0, 110.0, 180.0, 40.0], "app": [10.0, 112.0, 280.0, 40.0], "off": 100.0 }]));
        assert_eq!(judged["pass"], false, "{judged}");
        // And against an app whose field sits as it was drawn, nothing inside is named and it passes
        let judged = judge(&screen, None, &specimens, &app([60.0, 112.0, 180.0, 40.0])).unwrap();
        assert_eq!((&judged["inside"], &judged["pass"]), (&json!([]), &json!(true)), "{judged}");
    }

    #[test]
    fn given_a_slot_the_app_fills_with_another_component_when_judged_then_only_the_slots_place_is_compared() {
        // Given a header shown with a save button in its slot: a component of its own, 42 square around an icon of 18
        let header = |at: Rect, slot: Rect, content: Value| frame("div", at, json!({ "components": ["Header"], "children": [frame("div", slot, json!({ "children": [content] }))] }));
        let save = frame("Save", [250.0, 0.0, 42.0, 42.0], json!({ "components": ["IconButton"], "children": [frame("svg", [262.0, 12.0, 18.0, 18.0], json!({}))] }));
        let capture = frame("ShowcaseSpecimen", [0.0, 0.0, 300.0, 42.0], json!({ "children": [header([0.0, 0.0, 300.0, 42.0], [250.0, 0.0, 42.0, 42.0], save)] }));
        let specimens = Specimens::from([(("Header".to_string(), "default".to_string()), &capture)]);
        let screen = json!({ "name": "List / orca", "skins": ["orca"], "size": [300, 400], "layers": [
            [-1, "i", "Header", 0, 100, 300, 42, ["Header", "default", "orca", ""]],
            [0, "f", "box", 0, 100, 300, 42],
            [1, "f", "box", 250, 100, 42, 42],
            [2, "f", "Save", 250, 100, 42, 42],
            [3, "f", "icon", 262, 112, 18, 18],
        ] });
        // And the app's header, whose slot holds a wrapper around a menu: another component, as large as the slot
        let menu = || frame("div", [250.0, 100.0, 42.0, 42.0], json!({ "children": [frame("Menu", [250.0, 100.0, 42.0, 42.0], json!({ "components": ["Menu"] }))] }));
        let app = |slot: Rect| frame("List", [0.0, 0.0, 300.0, 400.0], json!({ "children": [header([0.0, 100.0, 300.0, 42.0], slot, menu())] }));
        // When it is judged
        let judged = judge(&screen, None, &specimens, &app([250.0, 100.0, 42.0, 42.0])).unwrap();
        // Then what the save button holds is not set against the menu, and it passes
        assert_eq!((&judged["inside"], &judged["pass"]), (&json!([]), &json!(true)), "{judged}");
        // And against an app whose slot stands 20 points further left, the slot is named
        let judged = judge(&screen, None, &specimens, &app([230.0, 100.0, 42.0, 42.0])).unwrap();
        assert_eq!(judged["inside"], json!([{ "in": "Header 1", "layer": "box", "figma": [250.0, 100.0, 42.0, 42.0], "app": [230.0, 100.0, 42.0, 42.0], "off": 20.0 }]));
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
        let judged = judge(&screen("orca", 130.0, "Card", 20.0), Some((&base, &specimens)), &specimens, &real).unwrap();
        // Then the bar's overflow, the changed order and the cut title are named; the row past the list's end is not
        assert_eq!(judged["overflow"], json!([{ "layer": "Bar 1", "by": [20.0, 0.0] }]));
        assert_eq!(judged["order"], json!([{ "at": 1, "here": "Card", "base": "Row" }]));
        assert_eq!(judged["clippedText"], json!([{ "in": "Card 1", "text": "Two Sum", "by": 30.0 }]));
        assert_eq!(judged["pass"], false);
    }
}
