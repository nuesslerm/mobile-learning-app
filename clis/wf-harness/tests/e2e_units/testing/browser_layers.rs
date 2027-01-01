use crate::browser_support::{browser_session, line, serve_page};
use base64::Engine as _;
use serde_json::{json, Value};

const CARD_PAGE: &str = r#"<!doctype html><title>card</title><body style="margin:0;background:rgb(10,10,11)">
<div data-testid="card" style="display:flex;flex-direction:row;align-items:center;gap:8px;padding:12px 16px;width:240px;box-sizing:border-box;margin:20px;background:rgb(28,28,30);border:1px solid rgba(255,255,255,0.5);border-radius:12px">
<svg width="16" height="16" viewBox="0 0 16 16" style="color:rgb(38,208,70);flex-shrink:0"><circle cx="8" cy="8" r="6" fill="currentColor"/></svg>
<span style="color:#f5f5f7;font:600 16px/20px Arial;text-transform:uppercase">Two Sum</span>
<div style="display:none">hidden</div>
<div></div>
<input data-testid="query" placeholder="Search" style="width:60px;border:0;padding:0;font:13px Arial;background:transparent">
</div>"#;

const FIELDS_PAGE: &str = r#"<!doctype html><title>fields</title><body style="margin:0">
<div data-testid="fields" style="width:200px">
<textarea placeholder="Ask anything" style="display:block;width:200px;height:44px;box-sizing:border-box;border:0;padding:0;margin:0;resize:none;font:16px/22px Arial"></textarea>
<input placeholder="Search" style="display:block;width:200px;height:30px;box-sizing:border-box;border:0;padding:0;margin:0;font:16px/22px Arial">
<div><span style="font:12px Arial;font-variant-numeric:tabular-nums">09:41</span><span style="font:12px Arial">09:41</span></div>
</div>"#;

const WORDS_PAGE: &str = r##"<!doctype html><title>words</title><body style="margin:0">
<div data-testid="chart" style="width:100px"><svg width="100" height="100" style="display:block"><g transform="translate(50 50)"><circle r="40" fill="#30d158"/><text fill="#fff" style="font:500 12px Arial">24</text></g><text transform="translate(10 60) rotate(-90)" fill="#fff" style="font:12px Arial">side</text></svg></div>"##;

const PICTURES_PAGE: &str = r##"<!doctype html><title>pictures</title><body style="margin:0">
<div data-testid="pictures" style="width:100px">
<div data-testid="shown-whole" style="width:100px;height:100px;background:url('data:image/svg+xml,%3Csvg xmlns=%22http://www.w3.org/2000/svg%22 viewBox=%220 0 40 20%22%3E%3Crect width=%2240%22 height=%2220%22 fill=%22%2330d158%22/%3E%3C/svg%3E') center/contain no-repeat"></div>
<img data-testid="as-image" style="display:block;width:80px;height:40px" src="data:image/svg+xml,%3Csvg xmlns=%22http://www.w3.org/2000/svg%22 width=%2240%22 height=%2220%22%3E%3Crect width=%2240%22 height=%2220%22 fill=%22%230a84ff%22/%3E%3C/svg%3E">
<img data-testid="photo" style="display:block;width:10px;height:10px" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7">
</div>"##;

const OUTLINES_PAGE: &str = r#"<!doctype html><title>outlines</title><body style="margin:0">
<div data-testid="outlines" style="width:200px">
<div data-testid="ringed" style="height:40px;background:rgb(31,31,31);outline:1px solid rgb(50,118,242)"></div>
<div data-testid="ringed-and-raised" style="height:40px;background:rgb(31,31,31);box-shadow:rgba(0,0,0,0.5) 0px 1px 3px 0px;outline:2px solid rgb(50,118,242)"></div>
<input data-testid="focused" autofocus style="display:block;height:40px;background:rgb(31,31,31)">
</div>"#;

const BUTTONS_PAGE: &str = r#"<!doctype html><title>buttons</title><body style="margin:0">
<div data-testid="buttons" style="display:flex;width:200px">
<div role="button" data-testid="bar-back" aria-label="Back to the list" style="width:36px;height:36px;background:rgb(28,28,30)"></div>
<div role="button" aria-label="More actions" style="width:36px;height:36px;background:rgb(28,28,30)"></div>
</div>"#;

fn child<'a>(layer: &'a Value, kind: &str) -> &'a Value {
    layer["children"].as_array().unwrap().iter().find(|c| c["type"] == kind).unwrap_or_else(|| panic!("no {kind} in {layer}"))
}

#[test]
fn given_a_drawn_card_when_its_layers_are_read_then_boxes_paints_text_and_layout_come_back_relative_to_it() {
    // Given a card with a border, an icon, uppercased text, a hidden and an empty element, and an empty field.
    let s = browser_session("wf-browser-layers-", &serve_page(CARD_PAGE));
    s.open("card", json!({}));
    s.result(&["open-link", &s.base, "--device", "card"]);

    // When the card's layers are read.
    let read = s.result(&["layers", "--id", "card", "--device", "card"]);

    // Then the card is the origin and carries its paint and its flex layout.
    let root = &read["root"];
    assert_eq!((&root["name"], &root["x"], &root["y"], &root["width"]), (&json!("card"), &json!(0), &json!(0), &json!(240)), "{read}");
    assert_eq!(read["origin"], json!({ "x": 20, "y": 20 }), "where the card stood on the screen, inside its margin");
    assert_eq!(root["fill"], json!({ "hex": "#1c1c1e", "alpha": 1 }));
    assert_eq!(read["backdrop"], json!({ "hex": "#0a0a0b", "alpha": 1 }), "the page colour behind the card");
    assert_eq!(root["border"]["top"], json!({ "width": 1, "color": { "hex": "#ffffff", "alpha": 0.5 } }));
    assert_eq!(root["radius"], json!([12, 12, 12, 12]));
    assert_eq!(root["layout"], json!({ "direction": "row", "gap": 8, "padding": [12, 16, 12, 16], "justify": "normal", "align": "center", "wrap": false }));

    // And the hidden and the empty element are left out: an icon, the text's element and the field remain.
    let children = root["children"].as_array().unwrap();
    assert_eq!(children.iter().map(|c| c["type"].as_str().unwrap()).collect::<Vec<_>>(), ["svg", "frame", "frame"], "{read}");
    let icon = child(root, "svg");
    assert_eq!((&icon["x"], &icon["width"]), (&json!(17), &json!(16)), "{icon}");
    assert!(icon["svg"].as_str().unwrap().contains(r#"fill="rgb(38, 208, 70)""#), "{icon}");

    // And text comes back as drawn, with its font, and a field's placeholder is marked as one.
    let text = child(&children[1], "text");
    assert_eq!(text["characters"], "TWO SUM");
    assert_eq!(text["fill"], json!({ "hex": "#f5f5f7", "alpha": 1 }));
    assert_eq!(text["font"], json!({ "family": "Arial", "size": 16, "weight": 600, "italic": false, "lineHeight": 20, "letterSpacing": 0 }));
    assert_eq!(text["lines"], 1);
    assert_eq!(children[2]["id"], "query");
    let placeholder = child(&children[2], "text");
    assert_eq!((&placeholder["characters"], &placeholder["placeholder"], &placeholder["field"]), (&json!("Search"), &json!(true), &json!(true)), "{placeholder}");
    assert_eq!(read["layers"], 6);
}

#[test]
fn given_boxes_with_an_outline_when_layers_are_read_then_it_is_a_shadow_that_only_spreads_and_the_browsers_focus_ring_is_none() {
    // Given a box with an outline, one with a shadow and an outline, and a focused field with the browser's own ring.
    let s = browser_session("wf-browser-layers-outlines-", &serve_page(OUTLINES_PAGE));
    s.open("outlines", json!({}));
    s.result(&["open-link", &s.base, "--device", "outlines"]);

    // When their layers are read.
    let read = s.result(&["layers", "--id", "outlines", "--device", "outlines"]);

    // Then each outline is a shadow as wide as it is, after the box's own, and the focused field has none.
    let boxes = read["root"]["children"].as_array().unwrap();
    assert_eq!(boxes[0]["shadow"], "rgb(50, 118, 242) 0px 0px 0px 1px", "{read}");
    assert_eq!(boxes[1]["shadow"], "rgba(0, 0, 0, 0.5) 0px 1px 3px 0px, rgb(50, 118, 242) 0px 0px 0px 2px", "{read}");
    assert_eq!((&boxes[2]["id"], &boxes[2]["shadow"]), (&json!("focused"), &Value::Null), "{read}");
}

#[test]
fn given_a_page_when_layers_are_written_to_a_file_or_asked_for_a_missing_id_then_the_answer_says_where_or_why() {
    // Given the card page on a device.
    let s = browser_session("wf-browser-layers-out-", &serve_page(CARD_PAGE));
    s.open("card", json!({}));
    s.result(&["open-link", &s.base, "--device", "card"]);
    let out = s.root.path().join("card.layers.json");
    let path = out.display().to_string();

    // When the layers go to a file, and a test id that is not on the page is asked for.
    let written = s.result(&["layers", "--id", "card", "--out", &path, "--device", "card"]);
    let missing = s.wf(&["layers", "--id", "absent", "--device", "card"]);
    let unnamed = s.wf(&["layers", "--device", "card"]);

    // Then the file holds the same tree the verb prints, and the misses fail with the reason.
    let direct = s.result(&["layers", "--id", "card", "--device", "card"]);
    assert_eq!(written, json!({ "path": path, "screen": direct["screen"], "backdrop": direct["backdrop"], "layers": 6 }));
    assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(&out).unwrap()).unwrap(), direct);
    assert_eq!(missing.exit_code, 1, "{}", missing.stdout);
    assert_eq!(line(&missing)["error"], "no element with the test id absent");
    assert_eq!(unnamed.exit_code, 2, "{}", unnamed.stdout);
}

const MARKED_PAGE: &str = r#"<!doctype html><title>marked</title><body style="margin:0">
<div data-testid="screen" style="display:flex;flex-direction:column;width:200px">
<div data-ds-root="Row" style="display:contents"><div data-ds-root="Button" style="display:contents"><div style="height:40px;background:rgb(28,28,30)"></div></div></div>
<div style="height:20px;background:rgb(1,2,3)"></div>
</div>"#;

#[test]
fn given_components_marked_at_their_root_when_layers_are_read_then_each_drawn_root_names_its_components() {
    // Given a screen whose first box is the root of a Button inside a Row, both marked on boxless wrappers.
    let s = browser_session("wf-browser-layers-marked-", &serve_page(MARKED_PAGE));
    s.open("marked", json!({}));
    s.result(&["open-link", &s.base, "--device", "marked"]);

    // When the screen's layers are read.
    let read = s.result(&["layers", "--id", "screen", "--device", "marked"]);

    // Then the wrappers are not layers: the box sits under the screen and names its components, outermost first.
    let children = read["root"]["children"].as_array().unwrap();
    assert_eq!(children.len(), 2, "{read}");
    assert_eq!((&children[0]["components"], &children[0]["y"], &children[0]["width"], &children[0]["height"]), (&json!(["Row", "Button"]), &json!(0), &json!(200), &json!(40)));
    assert_eq!((&children[1]["components"], &children[1]["y"]), (&Value::Null, &json!(40)), "an unmarked box names none");
}

#[test]
fn given_a_screen_without_a_test_id_when_layers_are_read_by_member_then_the_tree_starts_at_that_members_drawn_root() {
    // Given a page whose Button is marked on a boxless wrapper and carries no test id.
    let s = browser_session("wf-browser-layers-member-", &serve_page(MARKED_PAGE));
    s.open("marked", json!({}));
    s.result(&["open-link", &s.base, "--device", "marked"]);

    // When the layers are read by the member's name, by a member the page does not draw, and by both handles.
    let read = s.result(&["layers", "--member", "Button", "--device", "marked"]);
    let missing = s.wf(&["layers", "--member", "Sheet", "--device", "marked"]);
    let both = s.wf(&["layers", "--id", "screen", "--member", "Button", "--device", "marked"]);

    // Then the tree is the box the Button draws, and the misses fail with the reason.
    assert_eq!((&read["root"]["width"], &read["root"]["height"], &read["origin"]), (&json!(200), &json!(40), &json!({ "x": 0, "y": 0 })), "{read}");
    assert_eq!(missing.exit_code, 1, "{}", missing.stdout);
    assert_eq!(line(&missing)["error"], "no drawn root of the member Sheet");
    assert_eq!(both.exit_code, 2, "{}", both.stdout);
}

const PLACED_PAGE: &str = r#"<!doctype html><title>placed</title><body style="margin:0">
<div data-testid="screen" style="position:relative;width:200px;height:100px">
<div style="position:absolute;left:20px;right:20px;bottom:10px;height:30px;background:rgb(28,28,30)"></div>
<div style="position:absolute;top:0;left:90px;width:20px;height:20px;background:rgb(1,2,3)"></div>
<div style="height:20px;background:rgb(4,5,6)"></div>
</div>"#;

#[test]
fn given_boxes_placed_out_of_flow_when_layers_are_read_then_each_names_the_edges_its_style_holds() {
    // Given a bar placed by its left, right and bottom edges, a badge placed by its top and left, and a box in flow.
    let s = browser_session("wf-browser-layers-placed-", &serve_page(PLACED_PAGE));
    s.open("placed", json!({}));
    s.result(&["open-link", &s.base, "--device", "placed"]);

    // When the screen's layers are read.
    let read = s.result(&["layers", "--id", "screen", "--device", "placed"]);

    // Then each placed box names its held edges, top first then clockwise, and the box in flow names none.
    let children = read["root"]["children"].as_array().unwrap();
    let held: Vec<&Value> = children.iter().map(|c| &c["held"]).collect();
    assert_eq!(held, [&json!("rbl"), &json!("tl"), &Value::Null], "{read}");
}

#[test]
fn given_a_text_area_two_lines_tall_when_its_layers_are_read_then_its_text_says_how_many_lines_its_box_holds() {
    // Given a text area 44 px tall whose lines are 22 px, above a one-line field 30 px tall with the same line height.
    let s = browser_session("wf-browser-layers-fields-", &serve_page(FIELDS_PAGE));
    s.open("fields", json!({}));
    s.result(&["open-link", &s.base, "--device", "fields"]);

    // When the layers are read.
    let read = s.result(&["layers", "--id", "fields", "--device", "fields"]);

    // Then the text area's text keeps the area's box and counts the two lines it holds, and the field's text is one line.
    let children = read["root"]["children"].as_array().unwrap();
    let (area, field) = (child(&children[0], "text"), child(&children[1], "text"));
    assert_eq!((&area["height"], &area["lines"], &area["field"]), (&json!(44), &json!(2), &json!(true)), "{read}");
    assert_eq!((&field["height"], &field["lines"]), (&json!(30), &json!(1)), "{read}");
}

const CUT_PAGE: &str = r#"<!doctype html><title>cut</title><body style="margin:0">
<div data-testid="titles" style="width:200px;font:16px/22px Arial">
<div style="width:72px;padding-right:8px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">Graph problems of the week</div>
<div style="width:72px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">Lists</div>
</div>"#;

#[test]
fn given_a_drawing_with_words_when_layers_are_read_then_upright_ones_are_text_layers_and_a_turned_one_stays_in_the_markup() {
    // Given a drawing with a white number on a disc, moved to its middle, and a label turned on its side
    let s = browser_session("wf-browser-layers-words-", &serve_page(WORDS_PAGE));
    s.open("words", json!({}));
    s.result(&["open-link", &s.base, "--device", "words"]);

    // When its layers are read
    let read = s.result(&["layers", "--id", "chart", "--device", "words"]);

    // Then the number is a text with its own font and colour over the drawing, which no longer holds it
    let drawing = child(&read["root"], "frame");
    let (disc, number) = (child(drawing, "svg"), child(drawing, "text"));
    assert_eq!((&number["characters"], &number["fill"]["hex"], &number["font"]["size"], &number["font"]["weight"]), (&json!("24"), &json!("#ffffff"), &json!(12), &json!(500)), "{number}");
    assert!((45.0..56.0).contains(&number["x"].as_f64().unwrap()), "{number}");
    let markup = disc["svg"].as_str().unwrap();
    assert!(markup.contains("<circle") && !markup.contains(">24<") && markup.contains(">side<"), "{markup}");
    assert_eq!(drawing["children"].as_array().unwrap().len(), 2, "{drawing}");
}

#[test]
fn given_vector_pictures_and_a_photo_when_layers_are_read_then_the_vectors_are_drawings_where_they_show_and_the_photo_an_image() {
    // Given a wide vector picture centred in a square box, one in an image element, and a photo
    let s = browser_session("wf-browser-layers-pictures-", &serve_page(PICTURES_PAGE));
    s.open("pictures", json!({}));
    s.result(&["open-link", &s.base, "--device", "pictures"]);

    // When the layers are read
    let read = s.result(&["layers", "--id", "pictures", "--device", "pictures"]);

    // Then each vector picture is a drawing at the place and size the page shows it, and no longer a background
    let layer = |id: &str| read["root"]["children"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("no {id} in {read}"));
    let [whole, image] = ["shown-whole", "as-image"].map(|id| child(layer(id), "svg"));
    let place = |l: &Value| ["x", "y", "width", "height"].map(|side| l[side].as_f64().unwrap());
    assert_eq!((place(whole), place(image)), ([0.0, 25.0, 100.0, 50.0], [0.0, 100.0, 80.0, 40.0]), "{read}");
    assert!(layer("shown-whole")["backgroundImage"].is_null(), "{read}");
    assert!(whole["svg"].as_str().unwrap().contains("rgb(48, 209, 88)") && image["svg"].as_str().unwrap().contains("rgb(10, 132, 255)"), "{read}");

    // And the photo stays an image
    assert_eq!(layer("photo")["type"], "image", "{read}");
}

#[test]
fn given_a_title_the_page_cuts_off_when_layers_are_read_then_it_gives_all_its_words_in_the_width_the_page_leaves_them() {
    // Given a title too long for its 72 px, padded on the right, and one that fits
    let s = browser_session("wf-browser-layers-cut-", &serve_page(CUT_PAGE));
    s.open("cut", json!({}));
    s.result(&["open-link", &s.base, "--device", "cut"]);

    // When their layers are read
    let read = s.result(&["layers", "--id", "titles", "--device", "cut"]);

    // Then the long one is marked as cut in the 72 px, and the short one keeps the width of its word
    let titles = read["root"]["children"].as_array().unwrap();
    let (long, short) = (child(&titles[0], "text"), child(&titles[1], "text"));
    assert_eq!((&long["characters"], &long["width"], &long["truncated"]), (&json!("Graph problems of the week"), &json!(72), &json!(true)), "{long}");
    assert_eq!(short["truncated"], Value::Null, "{short}");
    assert!(short["width"].as_f64().unwrap() < 60.0, "{short}");
}

#[test]
fn given_a_time_set_in_tabular_numerals_when_layers_are_read_then_its_font_says_so_and_plain_text_does_not() {
    // Given a time set in tabular numerals beside the same time in the font's own figures.
    let s = browser_session("wf-browser-layers-tabular-", &serve_page(FIELDS_PAGE));
    s.open("fields", json!({}));
    s.result(&["open-link", &s.base, "--device", "fields"]);

    // When the layers are read.
    let read = s.result(&["layers", "--id", "fields", "--device", "fields"]);

    // Then only the first text's font is marked tabular.
    let times = read["root"]["children"][2]["children"].as_array().unwrap();
    let (tabular, plain) = (child(&times[0], "text"), child(&times[1], "text"));
    assert_eq!((&tabular["font"]["tabular"], &plain["font"]["tabular"]), (&json!(true), &Value::Null), "{read}");
}

#[test]
fn given_a_button_with_a_test_id_and_a_label_when_layers_are_read_then_the_layer_keeps_the_label_beside_its_name() {
    // Given a button with a test id and an accessible label, beside one that has the label alone.
    let s = browser_session("wf-browser-layers-buttons-", &serve_page(BUTTONS_PAGE));
    s.open("buttons", json!({}));
    s.result(&["open-link", &s.base, "--device", "buttons"]);

    // When the layers are read.
    let read = s.result(&["layers", "--id", "buttons", "--device", "buttons"]);

    // Then the first is named by its test id and keeps its label, and the second is named by its label and repeats nothing.
    let buttons = read["root"]["children"].as_array().unwrap();
    assert_eq!((&buttons[0]["name"], &buttons[0]["id"], &buttons[0]["label"]), (&json!("bar-back"), &json!("bar-back"), &json!("Back to the list")), "{read}");
    assert_eq!((&buttons[1]["name"], &buttons[1]["label"]), (&json!("More actions"), &Value::Null), "{read}");
}

const CAPTIONED_PAGE: &str = r#"<!doctype html><title>captioned</title><body style="margin:0;background:rgb(0,0,0)">
<div data-testid="hero" style="position:relative;width:200px;height:100px;background:center/cover no-repeat url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==')">
<div data-testid="caption" style="position:absolute;top:0;left:0;width:200px;height:100px;background:rgb(255,255,255)"></div></div>
<div data-testid="broken" style="width:50px;height:50px;background-image:url('data:image/png;base64,AAAA');background-size:cover"></div>
<div style="width:120px;font:20px/24px sans-serif;text-align:center">Two words that wrap here</div>"#;

#[test]
fn given_a_picture_with_a_box_on_it_when_the_screens_layers_are_read_then_the_picture_comes_without_the_box_and_wrapped_text_with_its_breaks() {
    // Given a red picture that a white box covers, a picture that is none, and a text that wraps
    let s = browser_session("wf-browser-layers-captioned-", &serve_page(CAPTIONED_PAGE));
    s.open("captioned", json!({}));
    s.result(&["open-link", &s.base, "--device", "captioned"]);

    // When the layers of the screen are read
    let read = s.result(&["layers", "--screen", "--device", "captioned"]);

    // Then the picture has the box's size in the screen's pixels and is red all over
    let layer = |id: &str| read["root"]["children"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("no {id} in {read}"));
    let png = base64::engine::general_purpose::STANDARD.decode(layer("hero")["pixels"].as_str().unwrap_or_else(|| panic!("no pixels in {read}"))).unwrap();
    let picture = harness_core::golden::decode(&png).unwrap();
    let dpr = read["screen"]["dpr"].as_f64().unwrap();
    assert_eq!((picture.width as f64, picture.height as f64), (200.0 * dpr, 100.0 * dpr));
    assert!(picture.rgba.chunks(4).all(|pixel| pixel == [255, 0, 0, 255]), "{:?}", &picture.rgba[..4]);
    // And the one that cannot be drawn says so
    assert!(layer("broken")["pixels"].is_null() && layer("broken")["unread"].is_string(), "{read}");
    // And the text breaks where the page broke it
    let text = read["root"]["children"].as_array().unwrap().iter().find_map(|c| c["children"].as_array()?.iter().find(|t| t["type"] == "text")).unwrap();
    let characters = text["characters"].as_str().unwrap();
    assert_eq!((characters.matches('\n').count() as u64 + 1, text["brokenAsShown"].as_bool()), (text["lines"].as_u64().unwrap(), Some(true)), "{text}");
    assert_eq!(characters.replace('\n', " "), "Two words that wrap here");
}

const WEBGL_PAGE: &str = r#"<!doctype html><title>webgl</title><body style="margin:0;background:rgb(10,10,11)">
<canvas data-testid="drawn" width="40" height="40" style="display:block;width:40px;height:40px"></canvas>
<script>const gl = document.querySelector('canvas').getContext('webgl'); gl.clearColor(0, 1, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT);</script>"#;

#[test]
fn given_a_webgl_canvas_when_its_layers_are_read_then_a_session_that_keeps_drawings_has_its_pixels_and_another_says_what_is_missing() {
    // Given one page with a WebGL canvas in a session that keeps drawings and in one that does not
    let s = browser_session("wf-browser-layers-webgl-", &serve_page(WEBGL_PAGE));
    let canvas = |name: &str, options: Value| {
        s.open(name, options);
        s.result(&["open-link", &s.base, "--device", name]);
        // When the layers of the screen are read after the page was shown
        let read = s.result(&["layers", "--screen", "--device", name]);
        read["root"]["children"].as_array().unwrap().iter().find(|c| c["id"] == "drawn").unwrap_or_else(|| panic!("no canvas in {read}")).clone()
    };

    let (kept, lost) = (canvas("kept", json!({ "keepDrawings": true })), canvas("lost", json!({})));

    // Then the first has the picture the page shows
    let png = base64::engine::general_purpose::STANDARD.decode(kept["pixels"].as_str().unwrap_or_else(|| panic!("no pixels in {kept}"))).unwrap();
    assert!(harness_core::golden::decode(&png).unwrap().rgba.chunks(4).all(|pixel| pixel == [0, 255, 0, 255]));
    // And the second names the option instead of handing out an empty picture
    assert!(lost["pixels"].is_null() && lost["unread"].as_str().is_some_and(|why| why.contains("--keep-drawings")), "{lost}");
}

const FRAMED_PAGE: &str = r#"<!doctype html><title>framed</title><body style="margin:0;background:rgb(10,10,11)">
<iframe data-testid="editor" style="position:absolute;left:20px;top:100px;width:200px;height:120px;border:2px solid rgb(255,255,255);box-sizing:border-box"
 srcdoc="<body style='margin:0;background:rgb(40,44,52)'><div style='position:absolute;left:10px;top:30px;font:16px/20px Arial;color:rgb(224,108,117)'>class Solution</div></body>"></iframe>
<iframe data-testid="elsewhere" sandbox srcdoc="<p>Hidden</p>" style="position:absolute;left:20px;top:300px;width:100px;height:50px;border:0"></iframe>"#;

#[test]
fn given_a_page_inside_the_page_when_the_screens_layers_are_read_then_its_text_is_a_layer_where_it_shows_and_a_closed_one_is_a_picture() {
    // Given an editor in a frame of the same origin, and a frame that gives no access
    let s = browser_session("wf-browser-layers-framed-", &serve_page(FRAMED_PAGE));
    s.open("framed", json!({ "renderMode": "plain" }));
    s.result(&["open-link", &s.base, "--device", "framed"]);

    // When the layers of the screen are read
    let read = s.result(&["layers", "--screen", "--device", "framed"]);

    // Then the editor is a box that clips, with its page's colour and its text at their places on the screen
    let layer = |id: &str| read["root"]["children"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("no {id} in {read}"));
    let (editor, page) = (layer("editor"), &layer("editor")["children"][0]);
    assert_eq!((&editor["type"], &editor["clip"], &page["fill"]["hex"]), (&json!("frame"), &json!(true), &json!("#282c34")), "{editor}");
    let words = &page["children"][0]["children"][0];
    assert_eq!((&words["characters"], &page["children"][0]["x"], &page["children"][0]["y"]), (&json!("class Solution"), &json!(32), &json!(132)), "{editor}");
    // And the other is a picture of its place, as large as it is on the screen's pixels
    let closed = base64::engine::general_purpose::STANDARD.decode(layer("elsewhere")["pixels"].as_str().expect("a picture")).unwrap();
    let side = |at: usize| f64::from(u32::from_be_bytes(closed[at..at + 4].try_into().unwrap())) / read["screen"]["dpr"].as_f64().unwrap();
    assert_eq!((side(16), side(20)), (100.0, 50.0), "{read}");
}

const SCROLLED_PAGE: &str = r#"<!doctype html><title>scrolled</title><body style="margin:0;background:rgb(10,10,11)">
<div style="height:4000px"><div data-testid="bar" style="height:44px;background:rgb(28,28,30)"><span>Settings</span></div>
<div data-testid="far-box" style="position:absolute;top:3000px;width:50px;height:50px;background:rgb(28,28,30)"></div>
<div style="position:absolute;top:3200px">Further down</div></div>
<div data-testid="sheet" style="position:fixed;bottom:0;left:0;right:0;height:120px;background:rgb(44,44,46)">Options</div>"#;

#[test]
fn given_a_long_page_with_an_open_sheet_when_the_screens_layers_are_read_then_it_is_what_the_screen_shows_in_the_screens_box() {
    // Given a page much taller than the screen with no test id at its root, and a sheet beside its tree
    let s = browser_session("wf-browser-layers-screen-", &serve_page(SCROLLED_PAGE));
    s.open("long", json!({}));
    s.result(&["open-link", &s.base, "--device", "long"]);

    // When the layers of the screen are read, and then of the screen and an element at once
    let read = s.result(&["layers", "--screen", "--device", "long"]);
    let both = s.wf(&["layers", "--screen", "--id", "bar", "--device", "long"]);

    // Then the root is the size of the screen and stands on the page's colour
    let root = &read["root"];
    assert_eq!((&root["name"], &root["width"], &root["height"]), (&json!("screen"), &read["screen"]["width"], &read["screen"]["height"]), "{read}");
    assert_eq!(read["backdrop"], json!({ "hex": "#0a0a0b", "alpha": 1 }));
    // And it holds the bar and the sheet, and nothing of what is further down
    let text = root.to_string();
    for (part, there) in [("\"bar\"", true), ("Settings", true), ("\"sheet\"", true), ("Options", true), ("far-box", false), ("Further down", false)] {
        assert_eq!(text.contains(part), there, "{part} in {text}");
    }
    // And both at once is a wrong call
    assert_eq!(both.exit_code, 2, "{}", both.stdout);
}
