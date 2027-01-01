//! The pages of the library file. Each holds one section a component, the component's showcase states as the rows of a
//! strict grid whose columns the page decides, and a heading that links to the same component on the other pages.
use super::tree::{set_name, State};
use serde_json::{json, Value};

const SCHEMES: [&str; 2] = ["Dark", "Light"];

/// What a skin's column and page are called; a skin the table lacks goes by its id.
pub(crate) fn label(skin: &str) -> &str {
    match skin {
        "tamagui" => "App",
        "orca" => "Orca",
        "rn" => "RN",
        other => other,
    }
}

/// The plan of the library file for `states` drawn in `skins`: the page `sets` that holds the component sets with the
/// skins as columns, a page a skin with both appearances side by side, and a page an appearance with the skins side by
/// side. A column names the skin and the appearance its cells show.
pub(crate) fn plan(states: &[State], skins: &[&str], sets: &str) -> Value {
    let column = |skin: &str, scheme: Option<&str>, named: &str| json!({ "label": named, "skin": skin, "scheme": scheme });
    let mut pages = vec![json!({ "name": sets, "sets": true, "columns": skins.iter().map(|skin| column(skin, None, label(skin))).collect::<Vec<_>>() })];
    pages.extend(skins.iter().map(|skin| json!({ "name": label(skin), "columns": SCHEMES.map(|scheme| column(skin, Some(scheme), scheme)) })));
    pages.extend(SCHEMES.map(|scheme| json!({ "name": format!("Compare · {scheme}"), "columns": skins.iter().map(|skin| column(skin, Some(scheme), label(skin))).collect::<Vec<_>>() })));
    let mut items = Vec::<(String, Vec<&str>)>::new();
    for state in states {
        let set = set_name(&state.item);
        match items.iter_mut().find(|(named, _)| *named == set) {
            Some((_, rows)) => rows.push(&state.state),
            None => items.push((set, vec![&state.state])),
        }
    }
    json!({ "pages": pages, "items": items.into_iter().map(|(set, rows)| json!({ "set": set, "states": rows })).collect::<Vec<_>>() })
}

/// How many cells the plan's grids hold, over all pages.
pub(crate) fn cells(plan: &Value) -> usize {
    let count = |of: &Value| of.as_array().map_or(0, Vec::len);
    let rows: usize = plan["items"].as_array().into_iter().flatten().map(|item| count(&item["states"])).sum();
    plan["pages"].as_array().into_iter().flatten().map(|page| count(&page["columns"]) * rows).sum()
}

#[cfg(test)]
mod tests {
    use super::{cells, plan};
    use crate::domain::library::tree::State;
    use serde_json::{json, Value};

    fn state(item: &str, state: &str) -> State {
        State { item: item.into(), state: state.into(), capture: Value::Null }
    }

    #[test]
    fn given_two_components_drawn_in_four_skins_when_the_file_is_planned_then_it_has_the_sets_page_a_page_a_skin_and_a_page_an_appearance() {
        // Given a message text with two states and a header with one, captured in that order
        let states = [state("chat-message-text", "assistant"), state("chat-message-text", "user"), state("compact-header", "title")];

        // When the file is planned for the four skins
        let planned = plan(&states, &["tamagui", "orca", "rn", "shadcn"], "Components");

        // Then the pages come in the order a reader goes through them
        let names: Vec<&str> = planned["pages"].as_array().unwrap().iter().filter_map(|page| page["name"].as_str()).collect();
        assert_eq!(names, ["Components", "App", "Orca", "RN", "shadcn", "Compare · Dark", "Compare · Light"]);
        // And the sets page has a column a skin, labelled for a reader and keyed by the code's id, with no appearance pinned
        let columns = |page: usize| planned["pages"][page]["columns"].as_array().unwrap().iter().map(|one| json!([one["label"], one["skin"], one["scheme"]])).collect::<Vec<_>>();
        assert_eq!((&planned["pages"][0]["sets"], columns(0)), (&json!(true), vec![json!(["App", "tamagui", null]), json!(["Orca", "orca", null]), json!(["RN", "rn", null]), json!(["shadcn", "shadcn", null])]));
        // And a skin's page shows that skin in Dark beside Light
        assert_eq!(columns(2), [json!(["Dark", "orca", "Dark"]), json!(["Light", "orca", "Light"])]);
        // And an appearance's page shows the four skins in that appearance
        assert_eq!(columns(6), [json!(["App", "tamagui", "Light"]), json!(["Orca", "orca", "Light"]), json!(["RN", "rn", "Light"]), json!(["shadcn", "shadcn", "Light"])]);
        // And each component is a section named as its set, its states the rows in the order of their files
        assert_eq!(planned["items"], json!([{ "set": "ChatMessageText", "states": ["assistant", "user"] }, { "set": "CompactHeader", "states": ["title"] }]));
        // And the grids hold three rows in 4 + 4 x 2 + 2 x 4 columns
        assert_eq!(cells(&planned), 3 * 20);
    }

    #[test]
    fn given_a_skin_with_no_reader_name_when_the_file_is_planned_then_its_column_and_page_go_by_its_id() {
        // Given one state and a skin the label table lacks
        let states = [state("icon", "default")];

        // When the file is planned for it
        let planned = plan(&states, &["neon"], "Components");

        // Then its column and its page are named by the id
        assert_eq!((&planned["pages"][0]["columns"][0]["label"], &planned["pages"][1]["name"]), (&json!("neon"), &json!("neon")));
    }
}
