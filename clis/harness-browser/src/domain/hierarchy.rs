use serde_json::{json, Value};
use std::collections::HashMap;

type Key<'a> = (&'a str, &'a str, &'a str, &'a str, usize);

fn index(rows: &[Value]) -> Vec<(Key<'_>, &Value)> {
    let mut occurrences = HashMap::new();
    rows.iter()
        .map(|row| {
            let frame = row["frame"].as_str().unwrap_or_default();
            let role = row["role"].as_str().unwrap_or_default();
            let id = row["id"].as_str().filter(|id| !id.is_empty());
            let content = ["name", "label", "text"]
                .into_iter()
                .find_map(|field| row[field].as_str().filter(|value| !value.is_empty()))
                .unwrap_or_default();
            let identity = id.map_or((frame, "content", role, content), |id| {
                (frame, "id", "", id)
            });
            let count = occurrences.entry(identity).or_insert(0);
            let (frame, kind, role, value) = identity;
            let key = (frame, kind, role, value, *count);
            *count += 1;
            (key, row)
        })
        .collect()
}

pub(crate) fn diff(scope: &str, before: Option<&[Value]>, after: &[Value]) -> Value {
    let Some(before) = before else {
        return json!({ "platform": "browser", "scope": scope, "baseline": false, "added": [], "removed": [], "changed": [] });
    };
    let before = index(before);
    let after = index(after);
    let old: HashMap<_, _> = before.iter().copied().collect();
    let new: HashMap<_, _> = after.iter().copied().collect();
    let mut additions = Vec::new();
    let mut changes = Vec::new();
    for (key, row) in after {
        match old.get(&key) {
            None => additions.push(row),
            Some(previous)
                if ["role", "name", "label", "text"]
                    .iter()
                    .any(|field| previous[*field] != row[*field]) =>
            {
                changes.push(json!({ "before": previous, "after": row }));
            }
            _ => {}
        }
    }
    let removed: Vec<_> = before
        .into_iter()
        .filter(|(key, _)| !new.contains_key(key))
        .map(|(_, row)| row)
        .collect();
    json!({ "platform": "browser", "scope": scope, "baseline": true, "added": additions, "removed": removed, "changed": changes })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(frame: &str, role: &str, name: &str) -> Value {
        json!({ "frame": frame, "role": role, "name": name })
    }

    #[test]
    fn given_no_baseline_when_the_hierarchy_is_diffed_then_nothing_is_reported_and_the_baseline_flag_is_false() {
        let diff = diff("page", None, &[row("main", "button", "Save")]);
        assert_eq!((diff["baseline"].clone(), diff["added"].clone()), (json!(false), json!([])));
    }

    #[test]
    fn given_a_baseline_when_a_row_appears_disappears_and_is_renamed_then_each_is_reported_in_its_own_list() {
        let before = [row("main", "button", "Save"), row("main", "link", "Help"), row("main", "heading", "Title")];
        let after = [row("main", "button", "Save"), row("main", "heading", "Title"), row("main", "textbox", "Name")];
        let diff = diff("page", Some(&before), &after);
        assert_eq!(diff["added"], json!([row("main", "textbox", "Name")]));
        assert_eq!(diff["removed"], json!([row("main", "link", "Help")]));
        assert_eq!(diff["changed"], json!([]));
    }

    #[test]
    fn given_a_row_with_an_id_when_its_label_changes_then_it_is_one_changed_row_and_not_an_add_and_a_remove() {
        let before = [json!({ "frame": "main", "role": "button", "id": "save", "name": "Save" })];
        let after = [json!({ "frame": "main", "role": "button", "id": "save", "name": "Saved" })];
        let diff = diff("page", Some(&before), &after);
        assert_eq!((diff["added"].clone(), diff["removed"].clone()), (json!([]), json!([])));
        assert_eq!(diff["changed"][0]["after"]["name"], "Saved");
    }

    #[test]
    fn given_two_identical_rows_when_one_is_dropped_then_exactly_one_is_reported_removed() {
        let before = [row("main", "button", "Ok"), row("main", "button", "Ok")];
        let after = [row("main", "button", "Ok")];
        assert_eq!(diff("page", Some(&before), &after)["removed"].as_array().unwrap().len(), 1);
    }
}
