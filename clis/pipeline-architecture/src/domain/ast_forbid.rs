//! The `rule:` body of the ast-grep rules that read `ringContent` (`wf check --layout`, region `ast-grep-forbid`): what a ring may not name is listed
//! once in the manifest, and the rule file holds the YAML that matches those paths in every spelling (`use`, a path in code, a type path, a `use` list).
use serde_json::Value as Json;
use std::collections::BTreeSet;

fn strings(value: &Json) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

/// The match nodes of one forbidden path: `tokio` (a crate) or `std::fs` (a module of one).
fn path_nodes(path: &str, out: &mut String) {
    let mut add = |text: &str| out.push_str(text);
    match path.split_once("::") {
        None => {
            for kind in ["scoped_identifier", "scoped_type_identifier", "scoped_use_list"] {
                add(&format!("    - kind: {kind}\n      regex: '^{path}::'\n"));
            }
            add(&format!("    - kind: identifier\n      regex: '^{path}$'\n      inside:\n        any:\n          - kind: use_declaration\n          - kind: use_list\n"));
        }
        Some((krate, module)) => {
            for kind in ["scoped_identifier", "scoped_type_identifier"] {
                add(&format!("    - kind: {kind}\n      regex: '^{krate}::{module}\\b'\n"));
            }
            add(&format!(
                "    - kind: scoped_use_list\n      regex: '^{krate}::\\{{'\n      has:\n        kind: use_list\n        has:\n          any:\n            - kind: identifier\n              regex: '^{module}$'\n            - kind: scoped_identifier\n              regex: '^{module}::'\n            - kind: scoped_use_list\n              regex: '^{module}::'\n            - kind: use_wildcard\n              regex: '^{module}::'\n            - kind: use_as_clause\n              regex: '^{module}\\b'\n"
            ));
        }
    }
}

fn rule_of(paths: &[String], names: &[String]) -> String {
    let mut out = String::from("rule:\n  any:\n");
    for path in paths {
        path_nodes(path, &mut out);
    }
    if !names.is_empty() {
        for kind in ["identifier", "type_identifier"] {
            out.push_str(&format!("    - kind: {kind}\n      regex: '^({})$'\n", names.join("|")));
        }
    }
    // a test module may name them; the `inner-rings-do-no-io` rule exempts the same modules
    out.push_str("  not:\n    inside:\n      kind: mod_item\n      stopBy: end\n      has:\n        field: name\n        regex: '^tests?$'\n");
    out
}

/// The rule body of an entry of the manifest's `generated` list: `ring` reads the `forbidUse` of that ring in every Rust type, `exclusive` the
/// `exclusiveTo` paths and names, and `surface` the rings of each store crate its consumers may not name.
pub(crate) fn render(entry: &Json, manifest: &Json) -> String {
    let types = manifest["types"].as_object().into_iter().flatten().filter(|(_, spec)| spec["ecosystem"] == "rust");
    let (mut paths, mut names) = (BTreeSet::new(), BTreeSet::new());
    if let Some(ring) = entry["ring"].as_str() {
        for (_, spec) in types {
            paths.extend(strings(&spec["ringContent"]["rings"][ring]["forbidUse"]));
        }
    } else if entry["exclusive"].as_bool() == Some(true) {
        for (_, spec) in types {
            for rule in spec["ringContent"]["exclusiveTo"].as_array().into_iter().flatten() {
                paths.extend(strings(&rule["paths"]));
                names.extend(strings(&rule["names"]));
            }
        }
    } else if entry["surface"].as_bool() == Some(true) {
        for krate in manifest["crateSurfaces"].as_array().into_iter().flatten() {
            let name = krate["crate"].as_str().unwrap_or("");
            paths.extend(strings(&krate["consumersMayNotImport"]).into_iter().map(|ring| format!("{name}::{ring}")));
        }
    }
    rule_of(&paths.into_iter().collect::<Vec<_>>(), &names.into_iter().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_a_crate_and_a_module_when_the_rule_is_rendered_then_each_gets_its_spellings() {
        let manifest = json!({ "types": { "lib": { "ecosystem": "rust", "ringContent": { "rings": { "domain": { "forbidUse": ["tokio", "std::fs"] } } } } } });
        let body = render(&json!({ "ring": "domain" }), &manifest);
        assert!(body.starts_with("rule:\n  any:\n"));
        assert!(body.contains("regex: '^tokio::'") && body.contains("regex: '^std::fs\\b'"));
        assert!(body.contains("regex: '^tokio$'"));
    }

    #[test]
    fn given_a_store_crate_when_the_surface_is_rendered_then_the_banned_ring_is_a_path_under_the_crate() {
        let manifest = json!({ "types": {}, "crateSurfaces": [{ "crate": "ci_store", "consumersMayNotImport": ["infrastructure"] }] });
        assert!(render(&json!({ "surface": true }), &manifest).contains("regex: '^ci_store::infrastructure\\b'"));
    }
}
