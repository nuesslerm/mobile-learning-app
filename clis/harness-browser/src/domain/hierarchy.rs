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
