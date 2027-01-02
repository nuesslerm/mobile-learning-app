//! What a cell holds: in the browser the screen's own layers, on the iPhone a name and a box for each element over its
//! screenshot. And how the cells are shared out among programs.
use serde_json::{json, Value};

/// Test ids the fixture build adds to say where it is; no part of the app's screens.
pub(super) const MARKERS: &str = "fuzzer-fixture-";
const APPLICATION: &str = "XCUIElementTypeApplication";

fn number(row: &Value, key: &str) -> f64 {
    row["frame"][key].as_f64().unwrap_or_default()
}

/// How large the iPhone's screen is that lists these elements.
pub fn screen_of(elements: &Value) -> [f64; 2] {
    let app = elements.as_array().into_iter().flatten().find(|row| row["type"] == APPLICATION);
    app.map_or([0.0; 2], |row| ["width", "height"].map(|key| number(row, key)))
}

/// The elements an iPhone lists as `[x, y, width, height, name]`, each name its test id and its label; an element that
/// has neither, is not shown, or has its middle off the screen is left out, and so is one that repeats another's name and box.
pub fn named_boxes(elements: &Value) -> Vec<Value> {
    let rows = || elements.as_array().into_iter().flatten();
    let screen = screen_of(elements);
    let mut out: Vec<Value> = Vec::new();
    for row in rows().filter(|row| row["visible"] == json!(true) && row["type"] != APPLICATION) {
        let [id, label] = ["AXUniqueId", "AXLabel"].map(|key| row[key].as_str().unwrap_or_default().trim());
        let [x, y, width, height] = ["x", "y", "width", "height"].map(|key| number(row, key));
        let (across, down) = (x + width / 2.0, y + height / 2.0);
        let shown = across >= 0.0 && down >= 0.0 && across < screen[0] && down < screen[1];
        if !shown || id.starts_with(MARKERS) || (id.is_empty() && label.is_empty()) {
            continue;
        }
        let name = if id.is_empty() || id == label || label.is_empty() { [id, label].into_iter().find(|one| !one.is_empty()).unwrap_or_default().to_string() } else { format!("{id} · {label}") };
        let one = json!([x, y, width, height, name]);
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

/// Things in their order, in as few runs as hold no more than `most` each; one that alone is larger has a run of its own.
pub fn runs<T>(all: Vec<T>, most: usize, size: impl Fn(&T) -> usize) -> Vec<Vec<T>> {
    let (mut out, mut held): (Vec<Vec<T>>, usize) = (Vec::new(), 0);
    for one in all {
        let own = size(&one);
        match out.last_mut().filter(|_| held + own <= most) {
            Some(run) => {
                run.push(one);
                held += own;
            }
            None => {
                out.push(vec![one]);
                held = own;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: &str, id: &str, label: &str, at: [f64; 4], visible: bool) -> Value {
        json!({ "type": kind, "AXUniqueId": id, "AXLabel": label, "visible": visible, "frame": { "x": at[0], "y": at[1], "width": at[2], "height": at[3] } })
    }

    #[test]
    fn given_an_iphones_elements_when_boxes_are_named_then_each_shown_element_has_its_id_and_label_once() {
        // Given a screen with a labelled button listed twice, a title, a nameless box, a marker, and a row below the screen
        let button = || row("XCUIElementTypeButton", "MenuButton", "Open app menu", [16.0, 60.0, 44.0, 44.0], true);
        let elements = json!([row(APPLICATION, "Expo Go", "Expo Go", [0.0, 0.0, 402.0, 874.0], true), button(), button(),
            row("XCUIElementTypeStaticText", "", "Library", [72.0, 60.0, 90.0, 40.0], true), row("XCUIElementTypeOther", "", "", [0.0, 0.0, 402.0, 874.0], true),
            row("XCUIElementTypeOther", "fuzzer-fixture-route", "/", [0.0, 0.0, 1.0, 1.0], true), row("XCUIElementTypeStaticText", "Foot", "Foot", [0.0, 900.0, 402.0, 40.0], true),
            row("XCUIElementTypeStaticText", "Gone", "Gone", [0.0, 100.0, 402.0, 40.0], false)]);
        // When their boxes are named
        let boxes = named_boxes(&elements);
        // Then the button is there once with both names, the title by its text, and nothing else
        assert_eq!(boxes, [json!([16.0, 60.0, 44.0, 44.0, "MenuButton · Open app menu"]), json!([72.0, 60.0, 90.0, 40.0, "Library"])]);
    }

    #[test]
    fn given_things_of_several_sizes_when_shared_out_then_their_order_holds_and_only_a_single_large_one_is_over() {
        // Given sizes of which one alone is over the limit of ten
        let all = vec![4, 5, 3, 12, 1];
        // When they are shared out
        let runs = runs(all, 10, |one| *one);
        // Then they are packed in order
        assert_eq!(runs, [vec![4, 5], vec![3], vec![12], vec![1]]);
    }
}
