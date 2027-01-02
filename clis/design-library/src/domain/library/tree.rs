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
const UNSUPPORTED: [&str; 2] = ["backdropFilter", "backgroundImage"];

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

/// The four sides of a border, as one where they are alike; `ink` gives a side's paint from its name and colour.
fn border(b: &Value, mut ink: impl FnMut(&str, &Value) -> Value) -> Option<Value> {
    let names = ["top", "right", "bottom", "left"];
    if names.iter().all(|s| b[*s].is_null()) {
        return None;
    }
    let sides: Vec<Value> = names.iter().map(|s| if b[*s].is_null() { json!(0) } else { json!([b[*s]["width"], ink(s, &b[*s]["color"])]) }).collect();
    if sides.iter().all(|s| *s == sides[0]) {
        return sides.into_iter().next();
    }
    Some(Value::Array(sides))
}

/// The light captures of the states beside their dark ones, and the pairs of colours a swatch (a layer named
/// `Color-<name>`, the showcase's colors item) gives a name to.
pub(crate) struct Pairs {
    named: Vec<(String, Value, Value)>,
    light: std::collections::HashMap<String, Value>,
    /// The states (`<item>.<state>`) that are in Figma as captured: a script binds their paints and draws nothing of them.
    pub bound: std::collections::HashSet<String>,
}

/// A packed tree as only what paints it: each layer's fill, border, shadows and icon, in the tree's order.
fn paints(tree: &Value) -> Value {
    let mut out: Map<String, Value> = ["f", "s", "e", "v"].iter().filter(|key| !tree[**key].is_null()).map(|key| (key.to_string(), tree[*key].clone())).collect();
    if let Some(children) = tree["k"].as_array() {
        out.insert("k".into(), Value::Array(children.iter().map(paints).collect()));
    }
    Value::Object(out)
}

/// What a packed layer says of auto-layout: its own, and its place in its parent's.
const LAID: [&str; 3] = ["l", "z", "ab"];

/// A packed tree as only how it is laid out, in the tree's order.
fn layouts(tree: &Value) -> Value {
    let mut out: Map<String, Value> = LAID.iter().filter(|key| !tree[**key].is_null()).map(|key| (key.to_string(), tree[*key].clone())).collect();
    if let Some(children) = tree["k"].as_array() {
        out.insert("k".into(), Value::Array(children.iter().map(layouts).collect()));
    }
    Value::Object(out)
}

/// A packed tree as it was drawn before layouts were carried: boxes placed, nothing said of auto-layout.
fn placed(tree: &mut Value) {
    let Some(layer) = tree.as_object_mut() else { return };
    for key in LAID {
        // The other keys keep their order: the text of the tree is what a fingerprint is of.
        layer.shift_remove(key);
    }
    for child in layer.get_mut("k").and_then(Value::as_array_mut).into_iter().flatten() {
        placed(child);
    }
}

fn shape(layer: &Value) -> Value {
    json!([layer["type"], layer["children"].as_array().map(|all| all.iter().map(shape).collect::<Vec<_>>())])
}

/// `colors/bgBase` for a swatch, a layer named `Color-colors.bgBase`.
fn swatch(layer: &Value) -> Option<String> {
    Some(layer["name"].as_str()?.strip_prefix("Color-")?.replace('.', "/"))
}

fn swatches(dark: &Value, light: &Value, into: &mut Vec<(String, Value, Value)>) {
    if let (Some(name), false, false) = (swatch(dark), dark["fill"].is_null(), light["fill"].is_null()) {
        into.push((name, colour(&dark["fill"]), colour(&light["fill"])));
    }
    for (at, child) in dark["children"].as_array().into_iter().flatten().enumerate() {
        swatches(child, &light["children"][at], into);
    }
}

/// Every dark state with its light capture, or the first state that has none or is drawn with other layers there.
pub(crate) fn pairs(dark: &[State], light: Vec<State>) -> Result<Pairs, String> {
    let mut found = Pairs { named: Vec::new(), light: light.into_iter().map(|s| (format!("{}.{}", s.item, s.state), s.capture)).collect(), bound: Default::default() };
    for s in dark {
        let key = format!("{}.{}", s.item, s.state);
        let other = found.light.get(&key).ok_or_else(|| format!("{key} has no light capture"))?;
        if shape(&s.capture["root"]) != shape(&other["root"]) {
            return Err(format!("{key} is drawn with other layers in the light capture than in the dark one"));
        }
        swatches(&s.capture["root"], &other["root"], &mut found.named);
    }
    Ok(found)
}

/// The pairs one script's paints stand for, each `[name, dark, light]`; a paint is its pair's place here.
struct Palette<'a> {
    named: &'a [(String, Value, Value)],
    used: Vec<Value>,
}

impl Palette<'_> {
    /// A swatch is the place of its `own` name; any other paint that of the first name that shows its pair.
    fn place(&mut self, own: Option<String>, dark: Value, light: Value) -> usize {
        let bare = |c: &Value| match c {
            Value::Array(parts) => format!("{}-{}", parts[0].as_str().unwrap_or_default().trim_start_matches('#'), (number(&parts[1]) * 100.0).round()),
            hex => hex.as_str().unwrap_or_default().trim_start_matches('#').to_string(),
        };
        let first = || self.named.iter().find(|(_, d, l)| *d == dark && *l == light).map(|(name, _, _)| name.clone());
        let name = own.or_else(first).unwrap_or_else(|| format!("unnamed/{}_{}", bare(&dark), bare(&light)));
        if let Some(at) = self.used.iter().position(|one| one[0] == json!(name)) {
            return at;
        }
        self.used.push(json!([name, dark, light]));
        self.used.len() - 1
    }
}

/// The paint of an `rgb()` or `rgba()`, as a layer's paint is given, from what follows `rgb` in an icon's markup or a style.
fn rgb_paint(rest: &str) -> Option<Value> {
    let inner = rest.trim_start_matches('a').strip_prefix('(')?.split(')').next()?;
    let parts: Vec<f64> = inner.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    let [r, g, b] = [*parts.first()?, *parts.get(1)?, *parts.get(2)?].map(|v| v as u8);
    Some(json!({ "hex": format!("#{r:02x}{g:02x}{b:02x}"), "alpha": parts.get(3).copied().unwrap_or(1.0) }))
}

/// The colour a step on from a hex colour: a script tells the two apart, an eye does not.
fn step_on(hex: &str) -> String {
    format!("#{:06x}", (packed_rgb(hex) + 1) & 0xff_ff_ff)
}

fn packed_rgb(hex: &str) -> u32 {
    u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0)
}

/// What follows `rgb` in an icon's markup, with the three numbers of another colour.
fn recoloured(rest: &str, hex: &str) -> String {
    let colour = packed_rgb(hex);
    let (open, numbers) = rest.split_once('(').unwrap_or((rest, ""));
    let after = numbers.match_indices([',', ')']).nth(2).map_or("", |(at, _)| &numbers[at..]);
    format!("{open}({}, {}, {}{after}", colour >> 16, (colour >> 8) & 255, colour & 255)
}

/// The shadows of a computed `box-shadow`, in its order: each one's `[x, y, blur, spread]`, its colour, and whether it
/// falls inside the box.
fn shadows(css: &str) -> Vec<([f64; 4], Value, bool)> {
    let one = |part: &str| {
        let colour = part.split("rgb").skip(1).find_map(rgb_paint)?;
        let lengths: Vec<f64> = part.split_whitespace().filter_map(|word| word.strip_suffix("px")?.parse().ok()).collect();
        Some((<[f64; 4]>::try_from(lengths).ok()?, colour, part.contains("inset")))
    };
    let mut depth = 0;
    let between = |c: char| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        c == ',' && depth == 0
    };
    css.split(between).filter_map(one).collect()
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

/// What a child's pins are read against: the parent's edges, its padding and border `[top, right, bottom, left]`,
/// whether it is a flex row, whether more than one of its boxes grows along it (`shared`), and, where the parent is
/// auto-laid-out (`flow`), whether its boxes stretch across it unless they say otherwise.
struct Around {
    edges: [f64; 4],
    padding: [f64; 4],
    row: bool,
    shared: bool,
    flow: Option<bool>,
}

impl Around {
    /// Whether a box in the flow fills the room `[across, down]`: along the parent it does when it grows, across it
    /// when it stretches and spans the parent inside its padding and border. Text and icons keep their size.
    fn filled(&self, layer: &Value, [left, top, right, bottom]: [f64; 4]) -> [bool; 2] {
        let Some(stretch) = self.flow else { return [false; 2] };
        if layer["type"].as_str().unwrap_or("frame") != "frame" || layer["absolute"] == json!(true) {
            return [false; 2];
        }
        let ([pl, pt, pr, pb], [pad_top, pad_right, pad_bottom, pad_left]) = (self.edges, self.padding);
        let spans = [(left - pl - pad_left).abs() < 1.0 && (pr - right - pad_right).abs() < 1.0, (top - pt - pad_top).abs() < 1.0 && (pb - bottom - pad_bottom).abs() < 1.0];
        let stretches = match layer["alignSelf"].as_str() {
            Some("stretch") => true,
            None | Some("auto" | "normal") => stretch,
            Some(_) => false,
        };
        let (along, across) = if self.row { (0, 1) } else { (1, 0) };
        let mut filled = [false; 2];
        filled[along] = layer["grow"].as_f64().unwrap_or_default() > 0.0;
        filled[across] = stretches && spans[across];
        filled
    }
}

/// A flex box as the auto-layout a canvas can give it.
struct Flow {
    row: bool,
    gap: f64,
    padding: [f64; 4],
    justify: char,
    align: char,
    stretch: bool,
}

/// None for what auto-layout cannot say: a wrapped or reversed flex box, or room spread around the boxes.
fn flow(layer: &Value) -> Option<Flow> {
    let layout = layer["layout"].as_object()?;
    let word = |key: &str| layout.get(key).and_then(Value::as_str).unwrap_or("normal");
    let row = match layout.get("direction")?.as_str()? {
        "row" => true,
        "column" => false,
        _ => return None,
    };
    if layout.get("wrap") == Some(&json!(true)) {
        return None;
    }
    let justify = match word("justify") {
        "normal" | "flex-start" | "start" | "left" => 'l',
        "center" => 'c',
        "flex-end" | "end" | "right" => 'r',
        "space-between" => 'b',
        _ => return None,
    };
    let align = match word("align") {
        "center" => 'c',
        "flex-end" | "end" => 'r',
        "baseline" if row => 'b',
        _ => 'l',
    };
    // A side drawn as an inner shadow (a second colour) has no stroke for the layout to count: its width is padding.
    let sides = ["top", "right", "bottom", "left"].map(|side| &layer["border"][side]);
    let first = sides.iter().find(|side| !side.is_null()).map(|side| &side["color"]);
    let css: Vec<f64> = layout.get("padding").and_then(Value::as_array).map(|all| all.iter().map(number).collect()).unwrap_or_default();
    let padding = [0, 1, 2, 3].map(|at| css.get(at).copied().unwrap_or_default() + if !sides[at].is_null() && Some(&sides[at]["color"]) != first { number(&sides[at]["width"]) } else { 0.0 });
    Some(Flow { row, gap: layout.get("gap").map(number).unwrap_or_default(), padding, justify, align, stretch: matches!(word("align"), "normal" | "stretch") })
}

impl Packer<'_, '_> {
    /// A block box whose boxes stand one under another, equally far apart and from its left, read as a column: it then
    /// grows with what an instance types into them. The canvas keeps it only where no box moves for it.
    fn stack(&self, layer: &Value, in_flow: &[&Value]) -> Option<Flow> {
        if !layer["layout"].is_null() || in_flow.len() < 2 {
            return None;
        }
        let boxes: Vec<[f64; 4]> = in_flow.iter().map(|child| self.edges(child)).collect();
        let gaps: Vec<f64> = boxes.windows(2).map(|pair| pair[1][1] - pair[0][3]).collect();
        let [left, top, right, bottom] = self.edges(layer);
        let border = |side: &str| number(&layer["border"][side]["width"]);
        let widest = boxes.iter().map(|one| one[2]).fold(0.0, f64::max);
        let padding = [boxes[0][1] - top - border("top"), right - widest - border("right"), bottom - boxes[boxes.len() - 1][3] - border("bottom"), boxes[0][0] - left - border("left")];
        let even = gaps.iter().all(|gap| *gap >= 0.0 && (gap - gaps[0]).abs() < 0.5);
        let aligned = boxes.iter().all(|one| (one[0] - boxes[0][0]).abs() < 0.5);
        (even && aligned && padding.iter().all(|side| *side >= 0.0)).then(|| Flow { row: false, gap: gaps[0], padding, justify: 'l', align: 'l', stretch: true })
    }
}

struct Packer<'a, 'p> {
    dpr: f64,
    /// With a palette a paint is the place of its dark and light pair; without one it is the dark colour itself.
    palette: Option<&'a mut Palette<'p>>,
    /// A state that is only bound needs no markup of its icons.
    bind: bool,
    icons: &'a mut Vec<Value>,
    /// Where the boxes go that only a picture can show; without it such a box stays empty and is named as skipped.
    pictures: Option<&'a mut Vec<Picture>>,
    skipped: &'a mut Vec<String>,
    path: String,
}

/// A PNG in base 64 that a layer shows, which finds it by its name.
#[derive(Debug, PartialEq)]
pub struct Picture {
    pub name: String,
    pub png: String,
}

impl Packer<'_, '_> {
    fn ink(&mut self, dark: &Value, light: &Value) -> Value {
        self.named_ink(None, dark, light)
    }

    fn named_ink(&mut self, own: Option<String>, dark: &Value, light: &Value) -> Value {
        match self.palette.as_mut() {
            Some(palette) => json!(palette.place(own, colour(dark), colour(light))),
            None => colour(dark),
        }
    }

    /// An icon's markup, and with a palette the pair each of its colours is. The canvas finds a pair by its dark colour
    /// in the markup, so a dark colour that stands for a second pair is written a step on.
    fn icon(&mut self, dark: &str, light: &str) -> Value {
        if self.palette.is_none() {
            return json!(if self.bind { String::new() } else { icon(dark) });
        }
        let mut inks: Map<String, Value> = Map::new();
        let mut lit = light.split("rgb").skip(1).filter_map(rgb_paint);
        let mut parts = dark.split("rgb");
        let mut markup = parts.next().unwrap_or_default().to_string();
        for rest in parts {
            markup.push_str("rgb");
            let Some((d, l)) = rgb_paint(rest).zip(lit.next()) else {
                markup.push_str(rest);
                continue;
            };
            let place = self.ink(&d, &l);
            let own = d["hex"].as_str().unwrap_or_default();
            let mut hex = own.to_string();
            while inks.get(&hex).is_some_and(|held| *held != place) {
                hex = step_on(&hex);
            }
            markup.push_str(&if hex == own { rest.to_string() } else { recoloured(rest, &hex) });
            inks.insert(hex, place);
        }
        json!([if self.bind { String::new() } else { icon(&markup) }, inks])
    }

    fn snap(&self, v: f64) -> f64 {
        (v * self.dpr + 0.5).floor() / self.dpr
    }

    fn edges(&self, layer: &Value) -> [f64; 4] {
        let (x, y) = (number(&layer["x"]), number(&layer["y"]));
        [self.snap(x), self.snap(y), self.snap(x + number(&layer["width"])), self.snap(y + number(&layer["height"]))]
    }

    /// How the box follows its parent. Returns whether it takes its size from it `[across, down]`.
    fn pin_to(&self, around: &Around, layer: &Value, out: &mut Map<String, Value>) -> [bool; 2] {
        let Around { edges: [pl, pt, pr, pb], padding: [pad_top, pad_right, pad_bottom, pad_left], row, shared, flow } = around;
        let [left, top, right, bottom] = self.edges(layer);
        let kind = layer["type"].as_str().unwrap_or("frame");
        let grows = kind == "frame" && layer["grow"].as_f64().unwrap_or_default() > 0.0;
        let fills = |near: f64, far: f64, pad_near: f64, pad_far: f64| kind == "frame" && (near - pad_near).abs() < 1.0 && (far - pad_far).abs() < 1.0;
        let (near_x, far_x, near_y, far_y) = (left - pl, pr - right, top - pt, pb - bottom);
        // Boxes that share their parent's growth scale with it: stretched, each would lie over its neighbours.
        let scales = |along: bool| (grows && along && *shared).then_some('x');
        // A text is drawn at its own width inside the element's box, so its alignment says which edge it keeps;
        // a field's text has the field's box, which widens with it.
        let across = match (kind, layer["align"].as_str()) {
            ("text", _) if layer["field"] == json!(true) => 's',
            ("text", Some("center")) => 'c',
            ("text", Some("right" | "end")) => 'r',
            ("text", _) => 'l',
            _ => held(layer, kind, 'l', 'r').or(scales(*row)).unwrap_or_else(|| pin(near_x, far_x, fills(near_x, far_x, *pad_left, *pad_right) || (grows && *row))),
        };
        let down = held(layer, kind, 't', 'b').or(scales(!*row)).unwrap_or_else(|| pin(near_y, far_y, fills(near_y, far_y, *pad_top, *pad_bottom) || (grows && !*row)));
        if (across, down) != ('l', 'l') {
            out.insert("p".into(), json!(format!("{across}{down}")));
        }
        let filled = around.filled(layer, [left, top, right, bottom]);
        if flow.is_some() && layer["absolute"] == json!(true) {
            out.insert("ab".into(), json!(1));
        } else if filled != [false; 2] {
            out.insert("z".into(), json!(filled.map(|fills| if fills { 'f' } else { '-' }).iter().collect::<String>()));
        }
        [filled[0] || matches!(across, 's' | 'x'), filled[1] || matches!(down, 's' | 'x')]
    }

    fn stroke(&mut self, layer: &Value, light: &Value, out: &mut Map<String, Value>) {
        if let Some(sides) = border(&layer["border"], |side, dark| self.ink(dark, &light["border"][side]["color"])) {
            // One stroke has one colour: the canvas draws another side's as an inner shadow, which shows on a fill only.
            let colours: Vec<&Value> = match sides.as_array() {
                Some(four) if four.len() == 4 => four.iter().filter(|side| side.is_array()).map(|side| &side[1]).collect(),
                _ => Vec::new(),
            };
            if layer["fill"].is_null() && colours.iter().any(|colour| *colour != colours[0]) {
                self.skipped.push(format!("{}: a border in two colours on a box with no fill", self.path));
            }
            out.insert("s".into(), sides);
        }
    }

    /// A shadow shows where one of the two appearances gives it a colour; a drop shadow needs a fill to fall from.
    fn shade(&mut self, layer: &Value, light: &Value, out: &mut Map<String, Value>) {
        let lit = shadows(light["shadow"].as_str().unwrap_or_default());
        let mut all = Vec::new();
        for (at, (lengths, dark, inset)) in shadows(layer["shadow"].as_str().unwrap_or_default()).into_iter().enumerate() {
            let other = lit.get(at).map_or(&dark, |(_, colour, _)| colour);
            if dark["alpha"].as_f64() == Some(0.0) && other["alpha"].as_f64() == Some(0.0) {
                continue;
            }
            if !inset && layer["fill"].is_null() {
                self.skipped.push(format!("{}: a shadow under a box with no fill", self.path));
                continue;
            }
            let [x, y, blur, spread] = lengths.map(short);
            all.push(json!([x, y, blur, spread, self.ink(&dark, other), u8::from(inset)]));
        }
        if !all.is_empty() {
            out.insert("e".into(), Value::Array(all));
        }
    }

    /// The canvas spreads a drop shadow only under a frame that clips, so a box whose content fits inside it does.
    fn clips_for_spread(&mut self, layer: &Value, out: &Map<String, Value>) -> bool {
        let spreads = out.get("e").and_then(Value::as_array).is_some_and(|all| all.iter().any(|one| one[3] != json!(0) && one[5] == json!(0)));
        if !spreads {
            return false;
        }
        let fits = self.holds(self.edges(layer), layer);
        if !fits {
            self.skipped.push(format!("{}: a shadow's spread on a box its content sticks out of", self.path));
        }
        fits
    }

    fn holds(&self, room: [f64; 4], layer: &Value) -> bool {
        layer["children"].as_array().into_iter().flatten().all(|child| {
            let [left, top, right, bottom] = self.edges(child);
            left >= room[0] && top >= room[1] && right <= room[2] && bottom <= room[3] && self.holds(room, child)
        })
    }

    fn auto_layout(&self, flow: &Flow, around: &Around, in_flow: &[&Value], resized: [bool; 2]) -> Value {
        // The box hugs its content along an axis when nothing else sizes it there and its content is exactly as large.
        let boxes: Vec<([f64; 4], [bool; 2])> = in_flow.iter().map(|c| (self.edges(c), around.filled(c, self.edges(c)))).collect();
        let (along, across) = if flow.row { (0, 1) } else { (1, 0) };
        let length = |edges: &[f64; 4], axis: usize| edges[axis + 2] - edges[axis];
        let room = |axis: usize| if axis == 0 { around.padding[3] + around.padding[1] } else { around.padding[0] + around.padding[2] };
        let free = |axis: usize| !resized[axis] && boxes.iter().all(|(_, filled)| !filled[axis]);
        let size = [length(&around.edges, 0), length(&around.edges, 1)];
        let in_a_line = boxes.iter().map(|(edges, _)| length(edges, along)).sum::<f64>() + flow.gap * (boxes.len() - 1) as f64 + room(along);
        let tallest = boxes.iter().map(|(edges, _)| length(edges, across)).fold(0.0, f64::max) + room(across);
        let mut hugs = String::new();
        if free(along) && flow.justify != 'b' && (in_a_line - size[along]).abs() <= 1.0 {
            hugs.push('p');
        }
        if free(across) && (tallest - size[across]).abs() <= 1.0 {
            hugs.push('c');
        }
        let padding: Vec<Value> = flow.padding.iter().map(|side| short(*side)).collect();
        let padding = if padding.iter().all(|side| *side == padding[0]) { padding[0].clone() } else { Value::Array(padding) };
        let mut named = vec![json!(if flow.row { "h" } else { "v" }), short(flow.gap), padding, json!(flow.justify), json!(flow.align)];
        if !hugs.is_empty() {
            named.push(json!(hugs));
        }
        Value::Array(named)
    }

    /// The margin every box keeps from both sides of `[from, to]`, which auto-layout holds as padding; 0 where they differ.
    fn side_margin(&self, boxes: &[&Value], [from, to]: [f64; 2]) -> f64 {
        let mut sides = boxes.iter().map(|child| {
            let [left, _, right, _] = self.edges(child);
            [left - from, to - right].map(|side| (side * 100.0).round() / 100.0)
        });
        let Some([before, after]) = sides.next() else { return 0.0 };
        if before > 0.0 && before == after && sides.all(|side| side == [before, after]) { before } else { 0.0 }
    }

    /// The root has no parent and takes no pins. Text and icons keep their size, so they never stretch.
    fn pack(&mut self, layer: &Value, light: &Value, parent: Option<&Around>) -> Value {
        let [left, top, right, bottom] = self.edges(layer);
        let kind = layer["type"].as_str().unwrap_or("frame");
        let mut out = Map::new();
        out.insert("b".into(), json!([short(left), short(top), short(right - left), short(bottom - top)]));
        // Whether the box takes its size from its parent `[across, down]`; the root is as large as it was captured.
        let resized = parent.map_or([true; 2], |around| self.pin_to(around, layer, &mut out));
        let name = layer["name"].as_str().unwrap_or_default();
        if !matches!(name, "" | "div" | "svg") {
            out.insert("n".into(), json!(name));
        }
        let pictured = self.pictures.as_mut().zip(layer["pixels"].as_str()).map(|(pictures, png)| {
            let name = format!("{}.{}", self.path, pictures.len());
            out.insert("i".into(), json!(name));
            pictures.push(Picture { name, png: png.into() });
        }).is_some();
        if let Some(why) = layer["unread"].as_str() {
            self.skipped.push(format!("{}: the picture of {name}: {why}", self.path));
        }
        for key in UNSUPPORTED {
            if !layer[key].is_null() && !(pictured && key == "backgroundImage") {
                self.skipped.push(format!("{}: {key}", self.path));
            }
        }
        if kind != "frame" && !layer["shadow"].is_null() {
            self.skipped.push(format!("{}: shadow on {kind}", self.path));
        }
        if kind == "svg" {
            let markup = self.icon(layer["svg"].as_str().unwrap_or_default(), light["svg"].as_str().unwrap_or_default());
            let at = self.icons.iter().position(|i| *i == markup).unwrap_or_else(|| {
                self.icons.push(markup);
                self.icons.len() - 1
            });
            out.insert("v".into(), json!(at));
            return Value::Object(out);
        }
        if !layer["fill"].is_null() {
            out.insert("f".into(), self.named_ink(swatch(layer), &layer["fill"], &light["fill"]));
        }
        if kind == "text" {
            letters(layer, &mut out);
            // The box is on whole pixels, which can hide the whole point the text's width reaches on the page.
            let reach = (number(&layer["width"]) - 0.01).ceil();
            if reach != (right - left - 0.01).ceil() {
                out.insert("rw".into(), json!(reach as i64));
            }
            return Value::Object(out);
        }
        if kind != "frame" && !pictured {
            self.skipped.push(format!("{}: {kind} drawn as an empty box", self.path));
        }
        self.stroke(layer, light, &mut out);
        self.shade(layer, light, &mut out);
        if let Some(radii) = layer["radius"].as_array().filter(|r| r.iter().any(|v| number(v) != 0.0)) {
            let all: Vec<Value> = radii.iter().map(|v| short(number(v))).collect();
            out.insert("r".into(), if all.iter().all(|v| *v == all[0]) { all[0].clone() } else { Value::Array(all) });
        }
        if let Some(opacity) = layer["opacity"].as_f64().filter(|o| *o != 1.0) {
            out.insert("o".into(), json!(opacity));
        }
        if layer["clip"].as_bool() == Some(true) || self.clips_for_spread(layer, &out) {
            out.insert("c".into(), json!(1));
        }
        let in_flow: Vec<&Value> = layer["children"].as_array().into_iter().flatten().filter(|c| c["absolute"] != json!(true)).collect();
        let stacked = self.stack(layer, &in_flow);
        let padding: Vec<f64> = match &stacked {
            Some(column) => column.padding.to_vec(),
            None => layer["layout"]["padding"].as_array().map(|p| p.iter().map(number).collect()).unwrap_or_default(),
        };
        // A box's content starts inside its border, so a side's border is room its content never has.
        let inset = |side: usize| padding.get(side).copied().unwrap_or_default() + number(&layer["border"][["top", "right", "bottom", "left"][side]]["width"]);
        let block = stacked.is_some();
        let mut laid = stacked.or_else(|| flow(layer)).filter(|_| !in_flow.is_empty());
        // A block's margin is already the padding it was read with.
        let column = !block && laid.as_ref().is_some_and(|flow| !flow.row && flow.stretch);
        // A side's border is room the content never has, so the margin is measured from inside it.
        let margin = if column { self.side_margin(&in_flow, [left + inset(3), right - inset(1)]) } else { 0.0 };
        if let Some(flow) = laid.as_mut() {
            flow.padding[1] += margin;
            flow.padding[3] += margin;
        }
        let around = Around {
            edges: [left, top, right, bottom],
            padding: [0, 1, 2, 3].map(|side| inset(side) + if side % 2 == 1 { margin } else { 0.0 }),
            row: layer["layout"]["direction"].as_str().is_some_and(|d| d.starts_with("row")),
            shared: layer["children"].as_array().is_some_and(|all| all.iter().filter(|c| c["type"] == "frame" && c["grow"].as_f64().unwrap_or_default() > 0.0).count() > 1),
            flow: laid.as_ref().map(|flow| flow.stretch),
        };
        if let Some(flow) = laid {
            out.insert("l".into(), self.auto_layout(&flow, &around, &in_flow, resized));
        }
        if let Some(children) = layer["children"].as_array().filter(|c| !c.is_empty()) {
            out.insert("k".into(), Value::Array(children.iter().enumerate().map(|(at, c)| self.pack(c, &light["children"][at], Some(&around))).collect()));
        }
        Value::Object(out)
    }
}

/// The names a page gives the system font: text set in one of them is drawn in the canvas's own.
const SYSTEM_FAMILIES: [&str; 3] = ["-apple-system", "system-ui", "BlinkMacSystemFont"];

/// What a text layer says and how it is set.
fn letters(layer: &Value, out: &mut Map<String, Value>) {
    out.insert("tx".into(), layer["characters"].clone());
    out.insert("fs".into(), json!([layer["font"]["size"], layer["font"]["weight"]]));
    if let Some(named) = layer["font"]["family"].as_str().filter(|family| !SYSTEM_FAMILIES.contains(family)) {
        out.insert("ff".into(), json!(named));
    }
    if layer["lines"].as_u64().unwrap_or(1) > 1 {
        out.insert("ln".into(), layer["lines"].clone());
    }
    if let Some(pitch) = layer["font"]["lineHeight"].as_f64() {
        out.insert("lh".into(), json!(pitch));
    }
    if layer["brokenAsShown"] == json!(true) {
        out.insert("br".into(), json!(1));
    }
    if layer["field"] == json!(true) {
        out.insert("bx".into(), json!(1));
    }
    if layer["font"]["tabular"] == json!(true) {
        out.insert("tn".into(), json!(1));
    }
    if layer["truncated"] == json!(true) {
        out.insert("cu".into(), json!(1));
    }
    if layer["font"]["letterSpacing"].as_f64().is_some_and(|spacing| spacing != 0.0) {
        out.insert("ls".into(), layer["font"]["letterSpacing"].clone());
    }
    if let Some(align @ ("center" | "right" | "end")) = layer["align"].as_str() {
        out.insert("a".into(), json!(if align == "center" { "c" } else { "r" }));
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

/// The states (`<item>.<state>`) Figma holds as captured, to be auto-laid-out where they stand and not redrawn.
pub(crate) type Arranged = std::collections::HashSet<String>;

fn batch_of(states: &[&State], skin: &str, both: Option<&Pairs>, arranged: &Arranged) -> Batch {
    let (mut icons, mut skipped, mut sets) = (Vec::new(), Vec::new(), Vec::<(String, Option<Value>, Vec<Value>)>::new());
    let mut palette = both.map(|pairs| Palette { named: &pairs.named, used: Vec::new() });
    for s in states {
        let dpr = s.capture["screen"]["dpr"].as_f64().unwrap_or(1.0);
        let path = format!("{}.{}", s.item, s.state);
        let light = both.and_then(|pairs| pairs.light.get(&path)).unwrap_or(&Value::Null);
        let bind = both.is_some_and(|pairs| pairs.bound.contains(&path));
        let arrange = arranged.contains(&path);
        let mut packer = Packer { dpr, palette: palette.as_mut(), bind: bind || arrange, icons: &mut icons, pictures: None, skipped: &mut skipped, path };
        let tree = packer.pack(&s.capture["root"], &light["root"], None);
        let mut variant = json!({ "name": variant_name(skin, &s.state), "tree": if arrange { layouts(&tree) } else if bind { paints(&tree) } else { tree } });
        if arrange {
            variant["arrange"] = json!(1);
        } else if bind {
            variant["bind"] = json!(1);
        }
        let name = set_name(&s.item);
        match sets.iter_mut().find(|(n, _, _)| *n == name) {
            Some((_, _, variants)) => variants.push(variant),
            None => sets.push((name, s.capture["backdrop"].as_object().map(|_| packer.ink(&s.capture["backdrop"], &light["backdrop"])), vec![variant])),
        }
    }
    // A script that draws nothing needs no icon.
    if states.iter().all(|s| arranged.contains(&format!("{}.{}", s.item, s.state))) {
        icons.clear();
    }
    let names = sets.iter().map(|(n, _, _)| n.clone()).collect();
    // A set that is only arranged keeps the backdrop it stands on.
    let drawn = |variants: &[Value]| variants.iter().any(|variant| variant.get("arrange").is_none());
    let sets: Vec<Value> = sets.into_iter().map(|(name, backdrop, variants)| json!({ "name": name, "backdrop": backdrop.filter(|_| drawn(&variants)), "variants": variants })).collect();
    let mut data = json!({ "icons": icons, "sets": sets });
    if let Some(palette) = palette {
        data["colours"] = Value::Array(palette.used);
    }
    Batch { data, sets: names, skipped }
}

/// A whole screen as the canvas draws it: its layers placed as captured, its icons, and the pictures it shows.
#[derive(Debug)]
pub(crate) struct Screen {
    pub tree: Value,
    pub icons: Vec<Value>,
    pub pictures: Vec<Picture>,
    pub skipped: Vec<String>,
}

/// The screen captured as `name`, in the colours of the appearance it was captured in.
pub(crate) fn screen(name: &str, capture: &Value) -> Screen {
    let (mut icons, mut pictures, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    let dpr = capture["screen"]["dpr"].as_f64().unwrap_or(1.0);
    let mut packer = Packer { dpr, palette: None, bind: false, icons: &mut icons, pictures: Some(&mut pictures), skipped: &mut skipped, path: name.into() };
    let mut tree = packer.pack(&capture["root"], &Value::Null, None);
    placed(&mut tree);
    if tree["f"].is_null() && !capture["backdrop"].is_null() {
        tree["f"] = colour(&capture["backdrop"]);
    }
    Screen { tree, icons, pictures, skipped }
}

/// Everything one state draws, as one string: its Figma variant is stale once this differs from what it was drawn from.
pub(crate) fn drawn(state: &State, skin: &str) -> String {
    batch_of(&[state], skin, None, &Arranged::new()).data.to_string()
}

/// The same as it was before layouts were carried: what a variant drawn then was drawn from.
pub(crate) fn drawn_placed(state: &State, skin: &str) -> String {
    let mut data = batch_of(&[state], skin, None, &Arranged::new()).data;
    placed(&mut data["sets"][0]["variants"][0]["tree"]);
    data.to_string()
}

/// The states as batches no longer than `budget` characters each, an item's states kept together. An item that alone is
/// over the budget is an error naming it. With `both`, a paint is the place of its dark and light pair in the batch.
#[cfg(test)]
pub(crate) fn batches(states: &[State], skin: &str, budget: usize, both: Option<&Pairs>) -> Result<Vec<Batch>, String> {
    arranging(states, skin, budget, both, &Arranged::new())
}

/// `batches`, with the `arranged` states carried as their layouts alone.
pub(crate) fn arranging(states: &[State], skin: &str, budget: usize, both: Option<&Pairs>, arranged: &Arranged) -> Result<Vec<Batch>, String> {
    let mut items: Vec<Vec<&State>> = Vec::new();
    for s in states {
        match items.iter_mut().find(|group| group[0].item == s.item) {
            Some(group) => group.push(s),
            None => items.push(vec![s]),
        }
    }
    let size = |group: &[&State]| batch_of(group, skin, both, arranged).data.to_string().len();
    let (mut out, mut open): (Vec<Batch>, Vec<&State>) = (Vec::new(), Vec::new());
    for item in items {
        if size(&item) > budget {
            return Err(format!("{} alone needs {} characters, over the {budget} a script may carry", item[0].item, size(&item)));
        }
        let with: Vec<&State> = open.iter().copied().chain(item.iter().copied()).collect();
        if !open.is_empty() && size(&with) > budget {
            out.push(batch_of(&open, skin, both, arranged));
            open = item;
        } else {
            open = with;
        }
    }
    if !open.is_empty() {
        out.push(batch_of(&open, skin, both, arranged));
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
        let batch = &batches(&[state("compact-icon-button", "emphasis", root)], "tamagui", 45_000, None).unwrap()[0];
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
            "border": { "top": null, "right": null, "bottom": side, "left": null }, "backdropFilter": "blur(8px)",
            "children": [
                { "type": "frame", "name": "Pill", "x": 0, "y": 0, "width": 320, "height": 41, "clip": true, "opacity": 0.4, "grow": 1,
                  "fill": { "hex": "#101012", "alpha": 0.82 }, "radius": [20.5, 20.5, 20.5, 20.5],
                  "shadow": "rgba(0, 0, 0, 0.5) 0px 1px 3px 0px, rgba(0, 0, 0, 0) 0px 2px 4px 0px, rgb(255, 255, 255) 0px 0px 0px 1px inset",
                  "border": { "top": side, "right": side, "bottom": side, "left": side } },
                { "type": "text", "name": "Easy", "x": 0, "y": 45, "width": 28, "height": 15, "characters": "Easy", "lines": 1,
                  "align": "center", "fill": { "hex": "#929297", "alpha": 1 }, "font": { "size": 13, "weight": 400 } }
            ] });
        // When the tree is packed
        let batch = &batches(&[state("dense-action-row", "comfortable", root)], "orca", 45_000, None).unwrap()[0];
        // Then every value is there, the shadow no one sees is left out, and the blur it cannot carry is named
        let tree = &batch.data["sets"][0]["variants"][0]["tree"];
        assert_eq!(tree["s"], json!([0, 0, [1, "#242426"], 0]));
        assert_eq!(tree["k"][0], json!({ "b": [0, 0, 320, 41], "p": "sl", "z": "f-", "n": "Pill", "f": ["#101012", 0.82], "s": [1, "#242426"],
            "e": [[0, 1, 3, 0, ["#000000", 0.5], 0], [0, 0, 0, 1, "#ffffff", 1]], "r": 20.5, "o": 0.4, "c": 1 }), "it grows along the row: it stretches, and fills the row once that is auto-laid-out");
        assert_eq!(tree["k"][1], json!({ "b": [0, 45, 28, 15], "p": "cr", "n": "Easy", "f": "#929297", "tx": "Easy", "fs": [13, 400], "a": "c" }), "centred text nearer the bottom: it holds the middle and the bottom");
        assert_eq!(batch.skipped, ["dense-action-row.comfortable: backdropFilter"]);
    }

    #[test]
    fn given_a_ring_around_a_box_when_packed_then_the_box_clips_unless_its_content_sticks_out() {
        // Given two filled boxes with a ring around them: the text of one fits inside it, the other's is wider than it
        let ringed = |name: &str, y: i64, width: i64| {
            json!({ "type": "frame", "name": name, "x": 0, "y": y, "width": 100, "height": 40, "fill": { "hex": "#1f1f1f", "alpha": 1 },
                "shadow": "rgb(50, 118, 242) 0px 0px 0px 1px",
                "children": [{ "type": "text", "name": "Code", "x": 10, "y": y + 10, "width": width, "height": 20, "characters": "Code", "lines": 1,
                    "fill": { "hex": "#929297", "alpha": 1 }, "font": { "size": 16, "weight": 400 } }] })
        };
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": 100, "children": [ringed("Fits", 0, 80), ringed("Wide", 50, 120)] });
        // When the tree is packed
        let batch = &batches(&[state("text-field", "focused", root)], "orca", 45_000, None).unwrap()[0];
        // Then the first clips, which is what makes the canvas draw its ring, and the second keeps its text and is named
        let boxes = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!((&boxes[0]["e"], &boxes[0]["c"]), (&json!([[0, 0, 0, 1, "#3276f2", 0]]), &json!(1)));
        assert_eq!(boxes[1]["c"], Value::Null);
        assert_eq!(batch.skipped, ["text-field.focused: a shadow's spread on a box its content sticks out of"]);
    }

    #[test]
    fn given_a_fields_text_when_packed_then_it_is_marked_to_keep_its_box_and_holds_both_sides_of_it() {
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
        let batch = &batches(&[state("search-pill", "empty", root)], "orca", 45_000, None).unwrap()[0];
        // Then only the field's text carries the mark, and it alone widens with its parent: its box is the field's
        let texts = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!((&texts[0]["bx"], &texts[1]["bx"]), (&json!(1), &Value::Null));
        assert_eq!((&texts[0]["p"], &texts[1]["p"]), (&json!("sl"), &Value::Null));
    }

    #[test]
    fn given_a_title_the_page_cuts_off_when_packed_then_it_keeps_all_its_words_and_is_marked_as_cut() {
        // Given a title cut to 72 points beside one that fits
        let title = |truncated: bool| json!({ "type": "text", "name": "Graph problems", "x": 0, "y": 0, "width": 72, "height": 21, "characters": "Graph problems", "lines": 1,
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 18, "weight": 600 }, "truncated": truncated });
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": 21, "children": [title(true), title(false)] });
        // When the tree is packed
        let batch = &batches(&[state("menu-screen-header", "two-groups", root)], "tamagui", 45_000, None).unwrap()[0];
        // Then only the cut one is marked, and it still says everything
        let texts = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!((&texts[0]["cu"], &texts[1]["cu"]), (&json!(1), &Value::Null));
        assert_eq!(texts[0]["tx"], json!("Graph problems"));
    }

    #[test]
    fn given_tabular_numerals_and_a_border_in_two_colours_when_packed_then_the_text_is_marked_and_an_unfilled_box_is_named() {
        // Given a time set in tabular numerals, and two tabs with a grey right edge and a light underline, one filled and one not
        let time = json!({ "type": "text", "name": "09:41", "x": 0, "y": 0, "width": 34, "height": 15, "characters": "09:41", "lines": 1,
            "fill": { "hex": "#929297", "alpha": 1 }, "font": { "size": 12, "weight": 400, "tabular": true } });
        let side = |hex: &str, width: u32| json!({ "width": width, "color": { "hex": hex, "alpha": 1 } });
        let tab = |y: u32, fill: Value| json!({ "type": "frame", "name": "tab", "x": 0, "y": y, "width": 200, "height": 44, "fill": fill,
            "border": { "top": null, "right": side("#333333", 1), "bottom": side("#acacac", 2), "left": null } });
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": 120,
            "children": [time, tab(20, json!({ "hex": "#262626", "alpha": 1 })), tab(70, Value::Null)] });
        // When the tree is packed
        let batch = &batches(&[state("session-header", "connected", root)], "orca", 45_000, None).unwrap()[0];
        // Then the text carries the mark, both tabs keep each side's own colour, and the one no fill backs is named
        let layers = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!(layers[0]["tn"], json!(1));
        assert_eq!((&layers[1]["s"], &layers[2]["s"]), (&json!([0, [1, "#333333"], [2, "#acacac"], 0]), &json!([0, [1, "#333333"], [2, "#acacac"], 0])));
        assert_eq!(batch.skipped, ["session-header.connected: a border in two colours on a box with no fill"]);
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
        let batch = &batches(&[state("tab-dock", "five-tabs", root)], "orca", 45_000, None).unwrap()[0];
        // Then the bar stretches between its sides and keeps the bottom, and the badge is read from its room as before
        let boxes = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!((&boxes[0]["p"], &boxes[1]["p"]), (&json!("sr"), &json!("cc")));
    }

    #[test]
    fn given_a_bordered_card_whose_content_fills_it_when_packed_then_the_content_stretches_with_the_card() {
        // Given a card with a 1 px border and 12 px of padding, a field that fills what is left, and a badge that does not
        let side = json!({ "width": 1, "color": { "hex": "#333333", "alpha": 1 } });
        let inside = |name: &str, x: f64, width: f64| json!({ "type": "frame", "name": name, "x": x, "y": 13, "width": width, "height": 48 });
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 346, "height": 74,
            "border": { "top": side, "right": side, "bottom": side, "left": side }, "layout": { "direction": "column", "padding": [12, 12, 12, 12] },
            "children": [inside("Field", 13.0, 320.0), inside("Badge", 113.0, 120.0)] });
        // When the tree is packed
        let batch = &batches(&[state("composer", "empty", root)], "orca", 45_000, None).unwrap()[0];
        // Then the field holds both sides, so a wider card widens it, and the badge keeps the middle
        let boxes = &batch.data["sets"][0]["variants"][0]["tree"]["k"];
        assert_eq!((&boxes[0]["p"], &boxes[1]["p"]), (&json!("ss"), &json!("cs")));
    }

    #[test]
    fn given_a_flex_row_when_packed_then_it_names_its_auto_layout_and_which_boxes_fill_it_or_stand_out_of_it() {
        // Given a bordered card laid out as a row with a gap of 8: an icon, a label box that grows, and a badge placed out of flow
        let side = json!({ "width": 1, "color": { "hex": "#333333", "alpha": 1 } });
        let inside = |name: &str, at: [f64; 4], more: Value| {
            let mut layer = json!({ "type": "frame", "name": name, "x": at[0], "y": at[1], "width": at[2], "height": at[3] });
            layer.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            layer
        };
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 300, "height": 62,
            "border": { "top": side, "right": side, "bottom": side, "left": side },
            "layout": { "direction": "row", "gap": 8, "padding": [12, 16, 12, 16], "justify": "flex-start", "align": "center", "wrap": false },
            "children": [inside("Icon", [17.0, 21.0, 20.0, 20.0], json!({})), inside("Label", [45.0, 13.0, 238.0, 36.0], json!({ "grow": 1 })),
                inside("Badge", [280.0, 4.0, 12.0, 12.0], json!({ "absolute": true, "held": "tr" }))] });
        // When the tree is packed
        let batch = &batches(&[state("card", "default", root)], "orca", 45_000, None).unwrap()[0];
        // Then the card is a horizontal auto-layout with that gap, padding and alignment
        let tree = &batch.data["sets"][0]["variants"][0]["tree"];
        assert_eq!(tree["l"], json!(["h", 8, [12, 16, 12, 16], "l", "c"]), "{tree}");
        // And the icon keeps its size, the label fills the row, and the badge stands out of the flow
        let kids = &tree["k"];
        assert_eq!((&kids[0]["z"], &kids[1]["z"], &kids[2]["z"], &kids[2]["ab"]), (&Value::Null, &json!("f-"), &Value::Null, &json!(1)), "{tree}");
    }

    #[test]
    fn given_a_flex_row_when_what_it_was_drawn_from_before_layouts_is_asked_then_it_is_the_tree_as_written_then() {
        // Given a row with a box that grows along it and a badge out of its flow
        let inside = |name: &str, at: [f64; 4], more: Value| {
            let mut layer = json!({ "type": "frame", "name": name, "x": at[0], "y": at[1], "width": at[2], "height": at[3] });
            layer.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            layer
        };
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 300, "height": 62,
            "layout": { "direction": "row", "gap": 8, "padding": [12, 16, 12, 16], "justify": "flex-start", "align": "center", "wrap": false },
            "children": [inside("Label", [16.0, 12.0, 268.0, 38.0], json!({ "grow": 1, "fill": { "hex": "#1c1c1e", "alpha": 1 } })),
                inside("Badge", [280.0, 4.0, 12.0, 12.0], json!({ "absolute": true, "held": "tr" }))] });
        let card = state("card", "default", root);
        // When what a variant drawn before layouts were carried was drawn from is asked
        let (now, then) = (drawn(&card, "orca"), drawn_placed(&card, "orca"));
        // Then it is the tree as it was written then: the layout, the fill and the out-of-flow mark gone, every other key in its place
        let variant = |tree: &str| format!(r##"{{"icons":[],"sets":[{{"name":"Card","backdrop":"#0a0a0b","variants":[{{"name":"Skin=orca, State=default","tree":{tree}}}]}}]}}"##);
        assert_eq!(now, variant(r##"{"b":[0,0,300,62],"l":["h",8,[12,16,12,16],"l","c"],"k":[{"b":[16,12,268,38],"p":"ss","z":"f-","n":"Label","f":"#1c1c1e"},{"b":[280,4,12,12],"p":"rl","ab":1,"n":"Badge"}]}"##));
        assert_eq!(then, variant(r##"{"b":[0,0,300,62],"k":[{"b":[16,12,268,38],"p":"ss","n":"Label","f":"#1c1c1e"},{"b":[280,4,12,12],"p":"rl","n":"Badge"}]}"##));
    }

    #[test]
    fn given_a_column_with_a_pill_that_wraps_its_label_when_packed_then_the_pill_hugs_and_the_bar_that_spans_the_column_fills_it() {
        // Given a column whose boxes stretch: a bar as wide as the column, and a pill only as large as its label and padding
        let label = json!({ "type": "text", "name": "Easy", "x": 10, "y": 44, "width": 40, "height": 16, "characters": "Easy", "lines": 1, "font": { "size": 13, "weight": 400 } });
        let pill = json!({ "type": "frame", "name": "Pill", "x": 0, "y": 40, "width": 60, "height": 24, "alignSelf": "flex-start",
            "layout": { "direction": "row", "gap": 0, "padding": [4, 10, 4, 10], "justify": "normal", "align": "center", "wrap": false }, "children": [label] });
        let bar = json!({ "type": "frame", "name": "Bar", "x": 0, "y": 0, "width": 200, "height": 32, "fill": { "hex": "#101012", "alpha": 1 } });
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": 64,
            "layout": { "direction": "column", "gap": 8, "padding": [0, 0, 0, 0], "justify": "normal", "align": "stretch", "wrap": false }, "children": [bar, pill] });
        // When the tree is packed
        let batch = &batches(&[state("card", "default", root)], "orca", 45_000, None).unwrap()[0];
        // Then the column is a vertical auto-layout of its own size, its bar fills the width and its pill does not
        let tree = &batch.data["sets"][0]["variants"][0]["tree"];
        assert_eq!(tree["l"], json!(["v", 8, 0, "l", "l"]), "{tree}");
        assert_eq!((&tree["k"][0]["z"], &tree["k"][1]["z"]), (&json!("f-"), &Value::Null), "{tree}");
        // And the pill hugs its label both ways
        assert_eq!(tree["k"][1]["l"], json!(["h", 0, [4, 10, 4, 10], "l", "c", "pc"]), "{tree}");
    }

    #[test]
    fn given_a_stretched_box_with_side_margins_when_packed_then_the_column_pads_by_them_and_the_box_fills_it() {
        // Given a column whose only box stretches inside a margin of 16 a side, which the column's own padding does not hold
        let card = json!({ "type": "frame", "name": "Card", "x": 16, "y": 0, "width": 338, "height": 50, "fill": { "hex": "#101012", "alpha": 1 } });
        let root = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 370, "height": 50,
            "layout": { "direction": "column", "gap": 0, "padding": [0, 0, 0, 0], "justify": "normal", "align": "stretch", "wrap": false }, "children": [card] });
        // When the tree is packed
        let batch = &batches(&[state("inset-group", "slot", root)], "shadcn", 45_000, None).unwrap()[0];
        // Then the margin is the column's padding and the box fills what is inside it
        let tree = &batch.data["sets"][0]["variants"][0]["tree"];
        assert_eq!(tree["l"], json!(["v", 0, [0, 16, 0, 16], "l", "l"]), "{tree}");
        assert_eq!(tree["k"][0]["z"], "f-", "{tree}");
    }

    #[test]
    fn given_block_boxes_one_under_another_when_packed_then_only_the_evenly_spaced_ones_are_a_column() {
        // Given two bubbles the page lays out as blocks: lines 6 apart inside 12, and lines 6 then 14 apart
        let line = |y: f64| json!({ "type": "frame", "name": "Line", "x": 12, "y": y, "width": 176, "height": 20 });
        let bubble = |height: f64, lines: Vec<Value>| json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": height, "children": lines });
        let states = [
            state("bubble", "even", bubble(70.0, vec![line(12.0), line(38.0)])),
            state("bubble", "uneven", bubble(104.0, vec![line(12.0), line(38.0), line(72.0)])),
        ];

        // When they are packed
        let batch = &batches(&states, "orca", 45_000, None).unwrap()[0];

        // Then the even one is a column, each line as wide as it, and the other stays placed
        let [even, uneven] = [0, 1].map(|at| batch.data["sets"][0]["variants"][at]["tree"].clone());
        assert_eq!((&even["l"], &even["k"][0]["z"]), (&json!(["v", 6, 12, "l", "l"]), &json!("f-")), "{even}");
        assert!(uneven["l"].is_null(), "{uneven}");
    }

    #[test]
    fn given_layouts_auto_layout_cannot_say_when_packed_then_they_stay_placed_boxes() {
        // Given a wrapped row, a reversed row and a row that spreads its room around its boxes
        let cell = json!({ "type": "frame", "name": "Cell", "x": 0, "y": 0, "width": 40, "height": 40 });
        let row = |layout: Value| json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": 40, "layout": layout, "children": [cell] });
        let states = [
            state("row", "wrapped", row(json!({ "direction": "row", "gap": 0, "padding": [0, 0, 0, 0], "justify": "normal", "align": "normal", "wrap": true }))),
            state("row", "reversed", row(json!({ "direction": "row-reverse", "gap": 0, "padding": [0, 0, 0, 0], "justify": "normal", "align": "normal", "wrap": false }))),
            state("row", "around", row(json!({ "direction": "row", "gap": 0, "padding": [0, 0, 0, 0], "justify": "space-around", "align": "normal", "wrap": false }))),
        ];
        // When they are packed
        let batch = &batches(&states, "orca", 45_000, None).unwrap()[0];
        // Then none names an auto-layout
        let named: Vec<&Value> = batch.data["sets"][0]["variants"].as_array().unwrap().iter().map(|variant| &variant["tree"]["l"]).collect();
        assert_eq!(named, [&Value::Null; 3]);
    }

    #[test]
    fn given_cells_that_share_a_row_when_packed_then_each_scales_with_the_row_and_a_lone_one_stretches() {
        // Given a bar whose three cells each grow along its row, and a bar with one growing cell
        let cell = |x: f64, width: f64| json!({ "type": "frame", "name": "Cell", "x": x, "y": 0, "width": width, "height": 52, "grow": 1 });
        let bar = |cells: Vec<Value>| json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 300, "height": 52, "layout": { "direction": "row", "padding": [0, 0, 0, 0] }, "children": cells });
        // When both are packed
        let states = [state("tab-dock", "three-tabs", bar(vec![cell(0.0, 100.0), cell(100.0, 100.0), cell(200.0, 100.0)])), state("tab-dock", "one-tab", bar(vec![cell(0.0, 300.0)]))];
        let batch = &batches(&states, "orca", 45_000, None).unwrap()[0];
        // Then the shared cells scale, since stretching would lay each over its neighbours, and the lone cell stretches
        let pins = |variant: usize| -> Vec<Value> { batch.data["sets"][0]["variants"][variant]["tree"]["k"].as_array().unwrap().iter().map(|cell| cell["p"].clone()).collect() };
        assert_eq!((pins(0), pins(1)), (vec![json!("xs"), json!("xs"), json!("xs")], vec![json!("ss")]));
    }

    #[test]
    fn given_more_states_than_one_script_carries_when_batched_then_items_stay_whole_and_an_oversized_one_is_named() {
        // Given two items of two states each, the same icon in all four
        let root = |x: f64| json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 42, "height": 42, "children": [icon_layer(x)] });
        let states = [state("icon", "default", root(12.0)), state("icon", "filled", root(12.0)), state("search-pill", "empty", root(13.0)), state("search-pill", "filled", root(13.0))];
        let one = batches(&states, "tamagui", 45_000, None).unwrap();
        // When the budget holds one item but not two
        let budget = one[0].data.to_string().len() - 1;
        let split = batches(&states, "tamagui", budget, None).unwrap();
        // Then one script becomes two, each with one whole item and the icon once
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].data["icons"].as_array().unwrap().len(), 1);
        assert_eq!(split.iter().map(|b| b.sets.clone()).collect::<Vec<_>>(), [["Icon"], ["SearchPill"]]);
        assert_eq!(split[1].data["sets"][0]["variants"].as_array().unwrap().len(), 2);
        // And a budget below one item says which item is too big
        assert!(batches(&states, "tamagui", 50, None).unwrap_err().starts_with("icon alone needs "));
    }

    /// A badge with a border, a label and an icon, and the colors item that names the badge's fill, in the given paints.
    fn two_states(fill: &str, line: &str, ink: &str, backdrop: &str) -> Vec<State> {
        let side = json!({ "width": 1, "color": { "hex": line, "alpha": 0.5 } });
        let badge = json!({ "type": "frame", "name": "Badge", "x": 0, "y": 0, "width": 60, "height": 24, "fill": { "hex": fill, "alpha": 1 },
            "border": { "top": side, "right": side, "bottom": side, "left": side }, "children": [
                { "type": "text", "name": "New", "x": 4, "y": 4, "width": 30, "height": 16, "characters": "New", "lines": 1, "fill": { "hex": ink, "alpha": 1 }, "font": { "size": 13, "weight": 400 } },
                { "type": "svg", "name": "svg", "x": 40, "y": 4, "width": 16, "height": 16, "svg": format!("<svg width=\"16\" fill=\"none\" stroke=\"{0}\"><path stroke=\"{0}\" d=\"M5 5\"/></svg>", rgb(ink)) }] });
        let swatches = json!({ "type": "frame", "name": "div", "x": 0, "y": 0, "width": 200, "height": 40, "children": [
            { "type": "frame", "name": "Color-colors.bgRaised", "x": 0, "y": 0, "width": 40, "height": 40, "fill": { "hex": fill, "alpha": 1 } },
            { "type": "frame", "name": "Color-colors.sheetSurface", "x": 50, "y": 0, "width": 40, "height": 40, "fill": { "hex": fill, "alpha": 1 } },
            { "type": "frame", "name": "Color-tabs.terminal.cursor", "x": 100, "y": 0, "width": 40, "height": 40, "fill": { "hex": ink, "alpha": 1 } }] });
        [("badge", "default", badge), ("colors", "theme", swatches)].into_iter().map(|(item, name, root)| {
            State { item: item.into(), state: name.into(), capture: json!({ "screen": { "dpr": 3 }, "backdrop": { "hex": backdrop, "alpha": 1 }, "root": root }) }
        }).collect()
    }

    fn rgb(hex: &str) -> String {
        let n = u32::from_str_radix(&hex[1..], 16).unwrap();
        format!("rgb({}, {}, {})", n >> 16, (n >> 8) & 255, n & 255)
    }

    #[test]
    fn given_an_icon_whose_one_dark_colour_is_two_in_the_light_when_packed_with_both_then_each_part_keeps_its_own_pair() {
        // Given a spinner whose unused root fill is black in both appearances, and whose arc is black, then white
        let spinner = |arc: &str| {
            let svg = format!("<svg width=\"20\" fill=\"rgb(0, 0, 0)\"><path fill=\"none\" stroke=\"{arc}\" d=\"M5 5\"/><path fill=\"none\" stroke=\"{arc}\" d=\"M6 6\"/></svg>");
            let root = json!({ "type": "frame", "name": "Spinner", "x": 0, "y": 0, "width": 20, "height": 20, "children": [{ "type": "svg", "name": "svg", "x": 0, "y": 0, "width": 20, "height": 20, "svg": svg }] });
            vec![State { item: "spinner".into(), state: "default".into(), capture: json!({ "screen": { "dpr": 3 }, "backdrop": { "hex": "#0a0a0b", "alpha": 1 }, "root": root }) }]
        };
        let dark = spinner("rgba(0, 0, 0, 0.5)");
        let both = pairs(&dark, spinner("rgba(255, 255, 255, 0.5)")).unwrap();
        // When its dark state is packed with the light one beside it
        let batch = &batches(&dark, "rn", 45_000, Some(&both)).unwrap()[0];
        // Then both arcs stand for black and white under a colour of their own, and the root's black for black
        let pairs = batch.data["colours"].as_array().unwrap();
        let place = |name: &str| json!(pairs.iter().position(|pair| pair[0] == name).unwrap_or(usize::MAX));
        let markup = "<svg width=\"20\" fill=\"rgb(0, 0, 0)\"><path fill=\"none\" stroke=\"rgba(0, 0, 1, 0.5)\" d=\"M5 5\"/><path fill=\"none\" stroke=\"rgba(0, 0, 1, 0.5)\" d=\"M6 6\"/></svg>";
        assert_eq!(batch.data["icons"][0], json!([markup, { "#000000": place("unnamed/000000_000000"), "#000001": place("unnamed/000000-50_ffffff-50") }]), "{pairs:?}");
    }

    #[test]
    fn given_states_captured_dark_and_light_when_packed_with_both_then_each_paint_is_a_place_among_the_pairs_named_after_its_swatch() {
        // Given a badge and the colors item, captured in the dark and in the light appearance
        let dark = two_states("#1c1c1e", "#ffffff", "#f5f5f7", "#0a0a0b");
        let both = pairs(&dark, two_states("#ffffff", "#000000", "#171719", "#f2f2f7")).unwrap();
        // When the dark states are packed with the light ones beside them
        let batch = &batches(&dark, "orca", 45_000, Some(&both)).unwrap()[0];
        // Then every paint is a place among the pairs: a pair a swatch shows has the swatch's name, another its two colours
        let pairs = batch.data["colours"].as_array().unwrap();
        let place = |name: &str| json!(pairs.iter().position(|pair| pair[0] == name).unwrap_or(usize::MAX));
        assert_eq!(pairs[place("colors/bgRaised").as_u64().unwrap() as usize], json!(["colors/bgRaised", "#1c1c1e", "#ffffff"]));
        assert_eq!(pairs[place("unnamed/ffffff-50_000000-50").as_u64().unwrap() as usize], json!(["unnamed/ffffff-50_000000-50", ["#ffffff", 0.5], ["#000000", 0.5]]));
        let badge = &batch.data["sets"][0];
        let tree = &badge["variants"][0]["tree"];
        assert_eq!((&tree["f"], &tree["s"]), (&place("colors/bgRaised"), &json!([1, place("unnamed/ffffff-50_000000-50")])));
        assert_eq!((&tree["k"][0]["f"], &badge["backdrop"]), (&place("tabs/terminal/cursor"), &place("unnamed/0a0a0b_f2f2f7")));
        // And a swatch is its own name's place, also where an earlier name shows the same pair
        let swatches = &batch.data["sets"][1]["variants"][0]["tree"]["k"];
        assert_eq!((&swatches[0]["f"], &swatches[1]["f"]), (&place("colors/bgRaised"), &place("colors/sheetSurface")));
        assert_eq!(pairs[place("colors/sheetSurface").as_u64().unwrap() as usize], json!(["colors/sheetSurface", "#1c1c1e", "#ffffff"]));
        // And the icon carries which pair each of its colours is
        assert_eq!(batch.data["icons"][0], json!(["<svg width=\"16\" fill=\"none\" stroke=\"rgb(245, 245, 247)\"><path d=\"M5 5\"/></svg>", { "#f5f5f7": place("tabs/terminal/cursor") }]));
        // And packed without the light ones, the same states carry their dark colours as before
        let alone = &batches(&dark, "orca", 45_000, None).unwrap()[0];
        assert_eq!((&alone.data["sets"][0]["variants"][0]["tree"]["f"], &alone.data["colours"]), (&json!("#1c1c1e"), &Value::Null));
    }

    #[test]
    fn given_a_light_capture_drawn_differently_when_paired_then_the_state_is_named() {
        // Given a light capture whose badge lost its icon, and one with no light capture at all
        let dark = two_states("#1c1c1e", "#ffffff", "#f5f5f7", "#0a0a0b");
        let mut light = two_states("#ffffff", "#000000", "#171719", "#f2f2f7");
        light[0].capture["root"]["children"].as_array_mut().unwrap().pop();
        // When they are paired
        let reshaped = pairs(&dark, light).err();
        let missing = pairs(&dark, Vec::new()).err();
        // Then each failure names its state
        assert_eq!(reshaped.as_deref(), Some("badge.default is drawn with other layers in the light capture than in the dark one"));
        assert_eq!(missing.as_deref(), Some("badge.default has no light capture"));
    }
}
