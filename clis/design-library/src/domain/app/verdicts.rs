//! What vision models say about one screen on the iPhone beside the same screen in the browser: what each is asked, how its
//! answer is read, and what at least two of them name.
use serde_json::{json, Value};

/// Two boxes that share this much of what they cover together are one place.
const SAME_PLACE: f64 = 0.5;
/// How many models have to name a place before it counts as agreed, and to call it a defect before it is one.
const AGREED: usize = 2;
const DEFECT: &str = "likely defect";
const STYLE: &str = "platform style";
/// A difference of the picture as a whole.
const SCREEN: &str = "screen";

/// The names the prompt gives the two pictures, the iPhone's first.
pub const PICTURES: [&str; 2] = ["iphone.png", "browser.png"];

/// An element a judge may name, with its place in the browser: x, y, width and height in points.
pub type Named = (String, [f64; 4]);

/// One difference a judge named.
#[derive(Debug, PartialEq)]
pub struct Said {
    pub element: String,
    pub difference: String,
    pub kind: &'static str,
}

pub fn prompt(named: &[Named], [width, height]: [f64; 2]) -> String {
    let [iphone, browser] = PICTURES;
    let elements: Vec<String> = named.iter().map(|(id, at)| format!("- {id} at {:?}", at.map(|side| side.round() as i64))).collect();
    [
        format!("Two screenshots show the same screen of one app in the same state: {iphone} on an iPhone, {browser} in a web browser. Open both pictures with your file read tool, look at them, and list what is different between them. The iPhone's status bar at the top is no difference."),
        "Answer from that one look at each. Run no command, crop or enlarge nothing and write no file: a rough answer now is worth more than an exact one later.".into(),
        String::new(),
        "For each difference say which it is:".into(),
        format!("- \"{STYLE}\": how each platform draws the same thing, such as the font, how bold text is, the look of a native switch, or a shift of a few points."),
        format!("- \"{DEFECT}\": something a designer would want fixed, such as a control or text that is missing, cut off, overlapping, unreadable, in the wrong colour, or in another place."),
        String::new(),
        format!("Name the element each difference is about by its id from this list, the smallest that fits. Positions are [x, y, width, height] in points on a screen of {width} by {height}. Use \"{SCREEN}\" when none fits."),
        elements.join("\n"),
        String::new(),
        format!("Answer with one JSON array and nothing else, the most important difference first, at most ten. Each entry is {{\"element\": \"<id>\", \"difference\": \"<one short sentence>\", \"kind\": \"{STYLE}\" or \"{DEFECT}\"}}. Answer [] when the two look the same."),
    ]
    .join("\n")
}

/// The differences an answer lists, whatever it says around them; nothing where it holds no list.
pub fn read(answer: &str) -> Option<Vec<Said>> {
    let (from, to) = (answer.find('[')?, answer.rfind(']')?);
    let list: Vec<Value> = serde_json::from_str(answer.get(from..=to)?).ok()?;
    list.iter().map(|one| {
        let text = |key: &str| one[key].as_str().map(str::trim).filter(|text| !text.is_empty());
        let kind = if text("kind")?.eq_ignore_ascii_case(DEFECT) { DEFECT } else { STYLE };
        Some(Said { element: text("element").unwrap_or(SCREEN).into(), difference: text("difference")?.into(), kind })
    }).collect()
}

fn overlap([ax, ay, aw, ah]: [f64; 4], [bx, by, bw, bh]: [f64; 4]) -> f64 {
    let (wide, high) = ((ax + aw).min(bx + bw) - ax.max(bx), (ay + ah).min(by + bh) - ay.max(by));
    let shared = wide.max(0.0) * high.max(0.0);
    shared / (aw * ah + bw * bh - shared).max(f64::EPSILON)
}

/// The places the models named, those most of them did first: `{element, agreed, kind, said: [{model, kind, difference}]}`.
pub fn places(heard: &[(String, Vec<Said>)], named: &[Named]) -> Vec<Value> {
    let at = |element: &str| named.iter().find(|(id, _)| id == element).map(|(_, at)| *at);
    let same = |a: &str, b: &str| a == b || at(a).zip(at(b)).is_some_and(|(a, b)| overlap(a, b) >= SAME_PLACE);
    let mut places: Vec<Vec<(&str, &Said)>> = Vec::new();
    for (model, said) in heard.iter().flat_map(|(model, all)| all.iter().map(move |one| (model.as_str(), one))) {
        match places.iter_mut().find(|place| same(&place[0].1.element, &said.element)) {
            Some(place) => place.push((model, said)),
            None => places.push(vec![(model, said)]),
        }
    }
    let models = |of: &mut dyn Iterator<Item = &(&str, &Said)>| {
        let mut all: Vec<&str> = of.map(|(model, _)| *model).collect();
        all.sort_unstable();
        all.dedup();
        all.len()
    };
    let mut out: Vec<(usize, Value)> = places.iter().map(|place| {
        let by = models(&mut place.iter());
        let defect = models(&mut place.iter().filter(|(_, said)| said.kind == DEFECT)) >= AGREED.min(by);
        let said: Vec<Value> = place.iter().map(|(model, said)| json!({ "model": model, "kind": said.kind, "difference": said.difference })).collect();
        (by, json!({ "element": place[0].1.element, "agreed": by >= AGREED, "kind": if defect { DEFECT } else { STYLE }, "said": said }))
    }).collect();
    out.sort_by_key(|(by, _)| std::cmp::Reverse(*by));
    out.into_iter().map(|(_, place)| place).collect()
}

/// How many agreed places are likely defects, how many are platform style, and how many places one model alone named.
pub fn counts(places: &Value) -> [usize; 3] {
    let all = || places.as_array().into_iter().flatten();
    let agreed = |kind: &str| all().filter(|one| one["agreed"] == true && one["kind"] == kind).count();
    [agreed(DEFECT), agreed(STYLE), all().filter(|one| one["agreed"] == false).count()]
}

/// A judged pair in the words that stand under its frame.
pub fn line(pair: &Value) -> String {
    let [defects, style, alone] = counts(&pair["places"]);
    let judges = pair["models"].as_array().map_or(0, Vec::len);
    format!("{judges} judges against the twin: {} agreed, {style} platform style; {alone} named by one only", if defects == 1 { "1 likely defect".into() } else { format!("{defects} likely defects") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named() -> Vec<Named> {
        vec![("Bar".into(), [0.0, 780.0, 402.0, 94.0]), ("BarInner".into(), [0.0, 790.0, 402.0, 84.0]), ("Save".into(), [300.0, 790.0, 80.0, 40.0])]
    }

    #[test]
    fn given_three_answers_when_their_places_are_put_together_then_what_two_name_is_agreed_and_a_defect_only_when_two_call_it_one() {
        // Given three models, two of which name the same bar by two ids, two the button and one the whole screen
        let heard = [
            ("a", r#"```json
[{"element": "Bar", "difference": "It sits higher.", "kind": "likely defect"}, {"element": "Save", "difference": "It is filled.", "kind": "likely defect"}]
```"#),
            ("b", r#"Here is what I see: [{"element": "BarInner", "difference": "Raised by 70 points.", "kind": "Likely defect"}, {"element": "Save", "difference": "Blue text.", "kind": "platform style"}]"#),
            ("c", r#"[{"element": "", "difference": "The font is bolder.", "kind": "platform style"}]"#),
        ];
        // When their answers are read and put together
        let heard: Vec<(String, Vec<Said>)> = heard.iter().map(|(model, answer)| (model.to_string(), read(answer).unwrap())).collect();
        let places = Value::Array(places(&heard, &named()));
        // Then the bar is an agreed defect, the button agreed but style, and the font one model's own
        let told: Vec<_> = places.as_array().unwrap().iter().map(|one| (one["element"].as_str().unwrap(), one["agreed"].as_bool().unwrap(), one["kind"].as_str().unwrap())).collect();
        assert_eq!(told, [("Bar", true, DEFECT), ("Save", true, STYLE), (SCREEN, false, STYLE)]);
        assert_eq!(counts(&places), [1, 1, 1]);
        // And each keeps who said what
        assert_eq!(places[0]["said"][1], json!({ "model": "b", "kind": DEFECT, "difference": "Raised by 70 points." }));
    }

    #[test]
    fn given_answers_without_a_list_when_they_are_read_then_they_are_no_answer_and_an_empty_list_is_one() {
        // Given a refusal, a list cut off, an entry that says nothing, and a list of nothing
        let answers = ["I cannot open the pictures.", r#"[{"element": "Bar", "diff"#, r#"[{"element": "Bar"}]"#, "[]"];
        // When they are read
        let read: Vec<Option<usize>> = answers.iter().map(|answer| read(answer).map(|all| all.len())).collect();
        // Then only the list of nothing is an answer
        assert_eq!(read, [None, None, None, Some(0)]);
    }
}
