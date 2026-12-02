use crate::infrastructure::attached::Frame;
use crate::Cdp;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const LIMIT: usize = 500;

pub(crate) fn controls(
    cdp: &Cdp,
    session: &str,
    root: &str,
    frames: &[Frame],
) -> Result<Vec<Value>, String> {
    let mut in_scope = HashSet::new();
    let mut selected = Vec::new();
    for frame in frames {
        if frame.id == root
            || frame
                .parent
                .as_deref()
                .is_some_and(|parent| in_scope.contains(parent))
        {
            in_scope.insert(frame.id.as_str());
            selected.push(frame);
        }
    }
    let snapshot = cdp.call_on(
        "DOMSnapshot.captureSnapshot",
        json!({ "computedStyles": [] }),
        Some(session),
    )?;
    let ids = test_ids(&snapshot);
    let mut result = Vec::new();
    for frame in selected {
        let ax = cdp.call_on(
            "Accessibility.getFullAXTree",
            json!({ "frameId": frame.id }),
            Some(session),
        )?;
        for node in items(&ax["nodes"]) {
            let Some(role) = node["role"]["value"]
                .as_str()
                .filter(|role| interactive(role))
            else {
                continue;
            };
            if node["ignored"] == true {
                continue;
            }
            let test_id = node["backendDOMNodeId"]
                .as_u64()
                .and_then(|id| ids.get(&id))
                .map(|s| s.chars().take(256).collect::<String>());
            let name = node["name"]["value"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(160)
                .collect::<String>();
            result.push(json!({ "id": test_id, "role": role, "name": name, "frame": if frame.id == root { "app" } else { "editor" } }));
            if result.len() == LIMIT {
                return Ok(result);
            }
        }
    }
    Ok(result)
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn test_ids(snapshot: &Value) -> HashMap<u64, &str> {
    let strings = items(&snapshot["strings"]);
    let string = |index: &Value| strings.get(index.as_u64()? as usize)?.as_str();
    let mut ids = HashMap::new();
    for doc in items(&snapshot["documents"]) {
        let nodes = &doc["nodes"];
        let backends = items(&nodes["backendNodeId"]);
        for (backend, attrs) in backends.iter().zip(items(&nodes["attributes"])) {
            let Some(backend) = backend.as_u64() else {
                continue;
            };
            if let Some(id) = items(attrs).chunks_exact(2).find_map(|pair| {
                (string(&pair[0]) == Some("data-testid"))
                    .then(|| string(&pair[1]))
                    .flatten()
            }) {
                ids.insert(backend, id);
            }
        }
    }
    ids
}

fn interactive(role: &str) -> bool {
    matches!(
        role,
        "button"
            | "checkbox"
            | "combobox"
            | "link"
            | "listbox"
            | "menuitem"
            | "menuitemcheckbox"
            | "menuitemradio"
            | "option"
            | "radio"
            | "scrollbar"
            | "searchbox"
            | "slider"
            | "spinbutton"
            | "switch"
            | "tab"
            | "textbox"
            | "treeitem"
            | "DisclosureTriangle"
    )
}
