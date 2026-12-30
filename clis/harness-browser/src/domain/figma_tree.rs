//! A layer tree (`wf browser layers`) packed for the Figma script: short keys, boxes snapped to device pixels the way the
//! browser paints them, and each icon's markup kept once. Pure: the verb reads the files and writes the scripts.
use serde_json::{json, Map, Value};

/// One showcase state's tree, as its capture file gives it.
pub(crate) struct State {
    pub item: String,
    pub state: String,
    pub capture: Value,
}

/// One script's data and what it leaves out.
#[derive(Debug)]
pub(crate) struct Batch {
    pub data: Value,
    pub sets: Vec<String>,
    pub skipped: Vec<String>,
}

/// The paint a Figma node cannot take from this tree yet; each is named in the verb's answer.
const UNSUPPORTED: [&str; 3] = ["shadow", "backdropFilter", "backgroundImage"];

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}

fn short(v: f64) -> Value {
    let rounded = (v * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 { json!(rounded as i64) } else { json!(rounded) }
}

fn colour(c: &Value) -> Value {
    let alpha = c["alpha"].as_f64().unwrap_or(1.0);
    if alpha == 1.0 { c["hex"].clone() } else { json!([c["hex"], (alpha * 1000.0).round() / 1000.0]) }
}

/// An icon's markup without what every child repeats from the root.
fn icon(svg: &str) -> String {
    let Some(open_end) = svg.find('>') else { return svg.to_string() };
    let (root, body) = svg.split_at(open_end);
    let mut body = body.to_string();
    for name in ["fill", "stroke", "stroke-width", "stroke-linecap", "stroke-linejoin", "fill-opacity", "stroke-opacity"] {
        let Some(at) = root.find(&format!(" {name}=\"")) else { continue };
        let Some(len) = root[at + name.len() + 3..].find('"') else { continue };
        body = body.replace(&root[at..at + name.len() + 4 + len], "");
    }
    [" opacity=\"1\"", " fill-opacity=\"1\"", " stroke-opacity=\"1\""].iter().fold(format!("{root}{body}"), |svg, default| svg.replace(default, ""))
}

fn border(b: &Value) -> Option<Value> {
    let sides: Vec<&Value> = ["top", "right", "bottom", "left"].iter().map(|s| &b[*s]).collect();
    if sides.iter().all(|s| s.is_null()) {
        return None;
    }
    let side = |s: &Value| if s.is_null() { json!(0) } else { json!([s["width"], colour(&s["color"])]) };
    if sides.iter().all(|s| *s == sides[0]) {
        return Some(side(sides[0]));
    }
    Some(Value::Array(sides.into_iter().map(side).collect()))
}

/// How a box holds on to its parent along one axis when the parent is resized: `s` both edges (`stretches`: it fills the
/// parent's content box or grows along it), `c` the middle (equal room either side), `r` the far edge (less room there),
/// else `l` the near one.
fn pin(near: f64, far: f64, stretches: bool) -> char {
    if stretches {
        's'
    } else if (near - far).abs() < 1.0 {
        'c'
    } else if far < near {
        'r'
    } else {
        'l'
    }
}

/// The pin of a box placed out of flow, from the edges its style names (`held`): its room alone cannot tell a bar held by
/// both sides from a centred one. Nothing when it is in flow or names neither edge of the axis.
fn held(layer: &Value, kind: &str, near: char, far: char) -> Option<char> {
    let edges = layer["held"].as_str().filter(|_| kind == "frame")?;
    match (edges.contains(near), edges.contains(far)) {
        (true, true) => Some('s'),
        (true, false) => Some('l'),
        (false, true) => Some('r'),
        (false, false) => None,
    }
}

/// What a child's pins are read against: the parent's edges, its padding `[top, right, bottom, left]`, whether it is a
/// flex row, and whether more than one of its boxes grows along it (`shared`).
struct Around {
    edges: [f64; 4],
    padding: [f64; 4],
    row: bool,
    shared: bool,
}

struct Packer<'a> {
    dpr: f64,
    icons: &'a mut Vec<String>,
    skipped: &'a mut Vec<String>,
    path: String,
}

impl Packer<'_> {
    fn snap(&self, v: f64) -> f64 {
        (v * self.dpr + 0.5).floor() / self.dpr
    }

    fn edges(&self, layer: &Value) -> [f64; 4] {
        let (x, y) = (number(&layer["x"]), number(&layer["y"]));
        [self.snap(x), self.snap(y), self.snap(x + number(&layer["width"])), self.snap(y + number(&layer["height"]))]
    }

    /// The root has no parent and takes no pins. Text and icons keep their size, so they never stretch.
    fn pack(&mut self, layer: &Value, parent: Option<&Around>) -> Value {
        let [left, top, right, bottom] = self.edges(layer);
        let kind = layer["type"].as_str().unwrap_or("frame");
        let mut out = Map::new();
        out.insert("b".into(), json!([short(left), short(top), short(right - left), short(bottom - top)]));
        if let Some(Around { edges: [pl, pt, pr, pb], padding: [pad_top, pad_right, pad_bottom, pad_left], row, shared }) = parent {
            let grows = kind == "frame" && layer["grow"].as_f64().unwrap_or_default() > 0.0;
            let fills = |near: f64, far: f64, pad_near: f64, pad_far: f64| kind == "frame" && (near - pad_near).abs() < 1.0 && (far - pad_far).abs() < 1.0;
            let (near_x, far_x, near_y, far_y) = (left - pl, pr - right, top - pt, pb - bottom);
            // Boxes that share their parent's growth scale with it: stretched, each would lie over its neighbours.
            let scales = |along: bool| (grows && along && *shared).then_some('x');
            // A text is drawn at its own width inside the element's box, so its alignment says which edge it keeps.
            let across = match (kind, layer["align"].as_str()) {
                ("text", Some("center")) => 'c',
                ("text", Some("right" | "end")) => 'r',
                ("text", _) => 'l',
                _ => held(layer, kind, 'l', 'r').or(scales(*row)).unwrap_or_else(|| pin(near_x, far_x, fills(near_x, far_x, *pad_left, *pad_right) || (grows && *row))),
            };
            let down = held(layer, kind, 't', 'b').or(scales(!*row)).unwrap_or_else(|| pin(near_y, far_y, fills(near_y, far_y, *pad_top, *pad_bottom) || (grows && !*row)));
            if (across, down) != ('l', 'l') {
                out.insert("p".into(), json!(format!("{across}{down}")));
            }
        }
        let name = layer["name"].as_str().unwrap_or_default();
        if !matches!(name, "" | "div" | "svg") {
            out.insert("n".into(), json!(name));
        }
        for key in UNSUPPORTED {
            if !layer[key].is_null() {
                self.skipped.push(format!("{}: {key}", self.path));
            }
        }
        if kind == "svg" {
            let markup = icon(layer["svg"].as_str().unwrap_or_default());
            let at = self.icons.iter().position(|i| *i == markup).unwrap_or_else(|| {
                self.icons.push(markup);
                self.icons.len() - 1
            });
            out.insert("v".into(), json!(at));
            return Value::Object(out);
        }
        if !layer["fill"].is_null() {
            out.insert("f".into(), colour(&layer["fill"]));
        }
        if kind == "text" {
            out.insert("tx".into(), layer["characters"].clone());
            out.insert("fs".into(), json!([layer["font"]["size"], layer["font"]["weight"]]));
            if layer["lines"].as_u64().unwrap_or(1) > 1 {
                out.insert("ln".into(), layer["lines"].clone());
            }
            if layer["field"] == json!(true) {
                out.insert("bx".into(), json!(1));
            }
            if let Some(align @ ("center" | "right" | "end")) = layer["align"].as_str() {
                out.insert("a".into(), json!(if align == "center" { "c" } else { "r" }));
            }
            return Value::Object(out);
        }
        if !matches!(kind, "frame") {
            self.skipped.push(format!("{}: {kind} drawn as an empty box", self.path));
        }
        if let Some(sides) = border(&layer["border"]) {
            out.insert("s".into(), sides);
        }
        if let Some(radii) = layer["radius"].as_array().filter(|r| r.iter().any(|v| number(v) != 0.0)) {
            let all: Vec<Value> = radii.iter().map(|v| short(number(v))).collect();
            out.insert("r".into(), if all.iter().all(|v| *v == all[0]) { all[0].clone() } else { Value::Array(all) });
        }
        if let Some(opacity) = layer["opacity"].as_f64().filter(|o| *o != 1.0) {
            out.insert("o".into(), json!(opacity));
        }
        if layer["clip"].as_bool() == Some(true) {
            out.insert("c".into(), json!(1));
        }
        let padding: Vec<f64> = layer["layout"]["padding"].as_array().map(|p| p.iter().map(number).collect()).unwrap_or_default();
        let around = Around {
            edges: [left, top, right, bottom],
            padding: [0, 1, 2, 3].map(|side| padding.get(side).copied().unwrap_or_default()),
            row: layer["layout"]["direction"].as_str().is_some_and(|d| d.starts_with("row")),
            shared: layer["children"].as_array().is_some_and(|all| all.iter().filter(|c| c["type"] == "frame" && c["grow"].as_f64().unwrap_or_default() > 0.0).count() > 1),
        };
        if let Some(children) = layer["children"].as_array().filter(|c| !c.is_empty()) {
            out.insert("k".into(), Value::Array(children.iter().map(|c| self.pack(c, Some(&around))).collect()));
        }
        Value::Object(out)
    }
}

/// `compact-icon-button` as the component set's name, `CompactIconButton`.
pub(crate) fn set_name(item: &str) -> String {
    item.split(['-', '_'])
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
        })
        .collect()
}

/// A state's variant in its component set, by the two properties an instance picks it with.
fn variant_name(skin: &str, state: &str) -> String {
    format!("Skin={skin}, State={state}")
}

/// Where each state's variant is found on the library page, and the backdrop its render stood on.
pub(crate) fn tiles(states: &[State], skin: &str) -> Vec<Value> {
    let tile = |s: &State| {
        let backdrop = s.capture["backdrop"].as_object().map(|_| colour(&s.capture["backdrop"]));
        json!({ "key": format!("{}.{}", s.item, s.state), "set": set_name(&s.item), "variant": variant_name(skin, &s.state), "backdrop": backdrop })
    };
    states.iter().map(tile).collect()
}

fn batch_of(states: &[&State], skin: &str) -> Batch {
    let (mut icons, mut skipped, mut sets) = (Vec::new(), Vec::new(), Vec::<(String, Option<Value>, Vec<Value>)>::new());
    for s in states {
        let dpr = s.capture["screen"]["dpr"].as_f64().unwrap_or(1.0);
        let path = format!("{}.{}", s.item, s.state);
        let tree = Packer { dpr, icons: &mut icons, skipped: &mut skipped, path }.pack(&s.capture["root"], None);
        let variant = json!({ "name": variant_name(skin, &s.state), "tree": tree });
        let name = set_name(&s.item);
        match sets.iter_mut().find(|(n, _, _)| *n == name) {
            Some((_, _, variants)) => variants.push(variant),
            None => sets.push((name, s.capture["backdrop"].as_object().map(|_| colour(&s.capture["backdrop"])), vec![variant])),
        }
    }
    let names = sets.iter().map(|(n, _, _)| n.clone()).collect();
    let sets: Vec<Value> = sets.into_iter().map(|(name, backdrop, variants)| json!({ "name": name, "backdrop": backdrop, "variants": variants })).collect();
    Batch { data: json!({ "icons": icons, "sets": sets }), sets: names, skipped }
}

/// Everything one state draws, as one string: its Figma variant is stale once this differs from what it was drawn from.
pub(crate) fn drawn(state: &State, skin: &str) -> String {
    batch_of(&[state], skin).data.to_string()
}

/// The states as batches no longer than `budget` characters each, an item's states kept together. An item that alone is
/// over the budget is an error naming it.
pub(crate) fn batches(states: &[State], skin: &str, budget: usize) -> Result<Vec<Batch>, String> {
    let mut items: Vec<Vec<&State>> = Vec::new();
    for s in states {
        match items.iter_mut().find(|group| group[0].item == s.item) {
            Some(group) => group.push(s),
            None => items.push(vec![s]),
        }
    }
    let size = |group: &[&State]| batch_of(group, skin).data.to_string().len();
    let (mut out, mut open): (Vec<Batch>, Vec<&State>) = (Vec::new(), Vec::new());
    for item in items {
        if size(&item) > budget {
            return Err(format!("{} alone needs {} characters, over the {budget} a script may carry", item[0].item, size(&item)));
        }
        let with: Vec<&State> = open.iter().copied().chain(item.iter().copied()).collect();
        if !open.is_empty() && size(&with) > budget {
            out.push(batch_of(&open, skin));
            open = item;
        } else {
            open = with;
        }
    }
    if !open.is_empty() {
        out.push(batch_of(&open, skin));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(item: &str, name: &str, root: Value) -> State {
        State { item: item.into(), state: name.into(), capture: json!({ "screen": { "dpr": 3 }, "backdrop": { "hex": "#0a0a0b", "alpha": 1 }, "root": root }) }
    }

    fn icon_layer(x: f64) -> Value {
        json!({ "type": "svg", "name": "svg", "x": x, "y": 17.5, "width": 21, "height": 21,
            "svg": "<svg width=\"21\" fill=\"none\" stroke=\"rgb(1, 2, 3)\"><path fill=\"none\" stroke=\"rgb(1, 2, 3)\" d=\"M5 5\"/></svg>" })
    }

    #[test]
    fn given_a_box_on_a_half_pixel_when_packed_then_it_sits_where_the_browser_paints_it() {
        // Given an icon at 17.5 CSS px on a 3x screen: the browser paints it at device pixel 53
        let root = json!({ "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 56, "height": 56, "children": [icon_layer(17.5)] });
        // When the tree is packed
        let batch = &batches(&[state("compact-icon-button", "emphasis", root)], "tamagui", 45_000).unwrap()[0];
        // Then the box is 53/3 px in, and the icon's repeated paints are gone from its children
        let variant = &batch.data["sets"][0]["variants"][0];
        assert_eq!(variant["name"], "Skin=tamagui, State=emphasis");
        assert_eq!(batch.data["sets"][0]["backdrop"], "#0a0a0b");
        assert_eq!(variant["tree"]["k"][0]["b"], json!([17.67, 17.67, 21, 21]));
        assert_eq!(variant["tree"]["k"][0]["p"], "cc", "equal room either side: it holds the middle");
        assert_eq!(batch.data["icons"][0], "<svg width=\"21\" fill=\"none\" stroke=\"rgb(1, 2, 3)\"><path d=\"M5 5\"/></svg>");
        assert_eq!(batch.sets, ["CompactIconButton"]);
    }

    #[test]
    fn given_paints_borders_and_text_when_packed_then_each_keeps_its_value_in_short_form() {
        // Given a row with a bottom border only, a pill with one border all round and a translucent fill, and a label
        let side = json!({ "width": 1, "color": { "hex": "#242426", "alpha": 1 } });
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 370, "height": 82, "layout": { "direction": "row", "padding": [0, 0, 0, 0] },
            "border": { "top": null, "right": null, "bottom": side, "left": null }, "shadow": "0 1px 2px #000",
            "children": [
                { "type": "frame", "name": "Pill", "x": 0, "y": 0, "width": 320, "height": 41, "clip": true, "opacity": 0.4, "grow": 1,
                  "fill": { "hex": "#101012", "alpha": 0.82 }, "radius": [20.5, 20.5, 20.5, 20.5],
                  "border": { "top": side, "right": side, "bottom": side, "left": side } },
                { "type": "text", "name": "Easy", "x": 0, "y": 45, "width": 28, "height": 15, "characters": "Easy", "lines": 1,
                  "align": "center", "fill": { "hex": "#929297", "alpha": 1 }, "font": { "size": 13, "weight": 400 } }
            ] });
        // When the tree is packed
        let batch = &batches(&[state("dense-action-row", "comfortable", root)], "orca", 45_000).unwrap()[0];
        // Then every value is there, and the shadow it cannot carry is named
        let tree = &batch.data["sets"][0]["variants"][0]["tree"];
        assert_eq!(tree["s"], json!([0, 0, [1, "#242426"], 0]));
        assert_eq!(tree["k"][0], json!({ "b": [0, 0, 320, 41], "p": "sl", "n": "Pill", "f": ["#101012", 0.82], "s": [1, "#242426"], "r": 20.5, "o": 0.4, "c": 1 }), "it grows along the row: it stretches");
        assert_eq!(tree["k"][1], json!({ "b": [0, 45, 28, 15], "p": "cr", "n": "Easy", "f": "#929297", "tx": "Easy", "fs": [13, 400], "a": "c" }), "centred text nearer the bottom: it holds the middle and the bottom");
        assert_eq!(batch.skipped, ["dense-action-row.comfortable: shadow"]);
    }

    #[test]
    fn given_a_fields_text_when_packed_then_it_is_marked_to_keep_its_box() {
        // Given a field whose placeholder was captured with the field's own box, beside a label
        let text = |name: &str, field: bool| {
            let mut layer = json!({ "type": "text", "name": name, "x": 0, "y": 0, "width": 200, "height": 20, "characters": name, "lines": 1,
                "fill": { "hex": "#929297", "alpha": 1 }, "font": { "size": 16, "weight": 400 } });
            if field {
                layer["field"] = json!(true);
            }
            layer
        };
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": 40, "children": [text("Search", true), text("Cancel", false)] });
        // When the tree is packed
        let batch = &batches(&[state("search-pill", "empty", root)], "orca", 45_000).unwrap()[0];
        // Then only the field's text carries the mark
        let texts = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!((&texts[0]["bx"], &texts[1]["bx"]), (&json!(1), &Value::Null));
    }

    #[test]
    fn given_a_box_placed_out_of_flow_when_packed_then_it_holds_the_edges_its_style_names() {
        // Given a bar with equal room either side, placed by its left, right and bottom edges, and a badge placed by none
        let placed = |name: &str, held: Option<&str>| {
            let mut layer = json!({ "type": "frame", "name": name, "x": 21, "y": 12, "width": 328, "height": 64, "absolute": true });
            if let Some(edges) = held {
                layer["held"] = json!(edges);
            }
            layer
        };
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 370, "height": 88, "children": [placed("Bar", Some("rbl")), placed("Badge", None)] });
        // When the tree is packed
        let batch = &batches(&[state("tab-dock", "five-tabs", root)], "orca", 45_000).unwrap()[0];
        // Then the bar stretches between its sides and keeps the bottom, and the badge is read from its room as before
        let boxes = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!((&boxes[0]["p"], &boxes[1]["p"]), (&json!("sr"), &json!("cc")));
    }

    #[test]
    fn given_cells_that_share_a_row_when_packed_then_each_scales_with_the_row_and_a_lone_one_stretches() {
        // Given a bar whose three cells each grow along its row, and a bar with one growing cell
        let cell = |x: f64, width: f64| json!({ "type": "frame", "name": "Cell", "x": x, "y": 0, "width": width, "height": 52, "grow": 1 });
        let bar = |cells: Vec<Value>| json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 300, "height": 52, "layout": { "direction": "row", "padding": [0, 0, 0, 0] }, "children": cells });
        // When both are packed
        let states = [state("tab-dock", "three-tabs", bar(vec![cell(0.0, 100.0), cell(100.0, 100.0), cell(200.0, 100.0)])), state("tab-dock", "one-tab", bar(vec![cell(0.0, 300.0)]))];
        let batch = &batches(&states, "orca", 45_000).unwrap()[0];
        // Then the shared cells scale, since stretching would lay each over its neighbours, and the lone cell stretches
        let pins = |variant: usize| -> Vec<Value> { batch.data["sets"][0]["variants"][variant]["tree"]["k"].as_array().unwrap().iter().map(|cell| cell["p"].clone()).collect() };
        assert_eq!((pins(0), pins(1)), (vec![json!("xs"), json!("xs"), json!("xs")], vec![json!("ss")]));
    }

    #[test]
    fn given_more_states_than_one_script_carries_when_batched_then_items_stay_whole_and_an_oversized_one_is_named() {
        // Given two items of two states each, the same icon in all four
        let root = |x: f64| json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 42, "height": 42, "children": [icon_layer(x)] });
        let states = [state("icon", "default", root(12.0)), state("icon", "filled", root(12.0)), state("search-pill", "empty", root(13.0)), state("search-pill", "filled", root(13.0))];
        let one = batches(&states, "tamagui", 45_000).unwrap();
        // When the budget holds one item but not two
        let budget = one[0].data.to_string().len() - 1;
        let split = batches(&states, "tamagui", budget).unwrap();
        // Then one script becomes two, each with one whole item and the icon once
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].data["icons"].as_array().unwrap().len(), 1);
        assert_eq!(split.iter().map(|b| b.sets.clone()).collect::<Vec<_>>(), [["Icon"], ["SearchPill"]]);
        assert_eq!(split[1].data["sets"][0]["variants"].as_array().unwrap().len(), 2);
        // And a budget below one item says which item is too big
        assert!(batches(&states, "tamagui", 50).unwrap_err().starts_with("icon alone needs "));
    }
}
