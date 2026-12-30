//! The crates a `Cargo.lock` resolves for one deployable. A change for another crate ships nothing.
use std::collections::{BTreeMap, BTreeSet};

/// The crates of the roots (package names) that a `Cargo.lock` resolves, each with its version, source and checksum.
pub(crate) fn crate_closure(lock: &toml::Table, roots: &[String]) -> BTreeSet<String> {
    let packages: Vec<&toml::Table> = lock.get("package").and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_table).collect();
    let field = |p: &toml::Table, k: &str| p.get(k).and_then(toml::Value::as_str).unwrap_or_default().to_string();
    let mut by_name: BTreeMap<String, Vec<&toml::Table>> = BTreeMap::new();
    for p in &packages {
        by_name.entry(field(p, "name")).or_default().push(p);
    }
    // a dependency is written `name`, `name version` or `name version (source)`
    let find = |spec: &str| -> Option<&toml::Table> {
        let mut words = spec.split(' ');
        let (name, version) = (words.next()?, words.next());
        by_name.get(name)?.iter().find(|p| version.is_none_or(|v| field(p, "version") == v)).copied()
    };
    let (mut seen, mut stack): (BTreeSet<String>, Vec<&toml::Table>) = (BTreeSet::new(), roots.iter().filter_map(|r| find(r)).collect());
    while let Some(p) = stack.pop() {
        if !seen.insert(format!("{} {} {} {}", field(p, "name"), field(p, "version"), field(p, "source"), field(p, "checksum"))) {
            continue;
        }
        stack.extend(p.get("dependencies").and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).filter_map(&find));
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_reaches_its_crates_dependencies_and_not_another_service_s() {
        let lock = |serde: &str| -> toml::Table {
            format!(
                "[[package]]\nname = \"svc\"\nversion = \"0.1.0\"\ndependencies = [\"kit\", \"serde 1.0.{serde}\"]\n\n\
                 [[package]]\nname = \"kit\"\nversion = \"0.1.0\"\n\n\
                 [[package]]\nname = \"serde\"\nversion = \"1.0.{serde}\"\nsource = \"registry\"\nchecksum = \"c{serde}\"\n\n\
                 [[package]]\nname = \"other\"\nversion = \"0.1.0\"\ndependencies = [\"tokio\"]\n\n\
                 [[package]]\nname = \"tokio\"\nversion = \"1.0.0\"\nsource = \"registry\"\nchecksum = \"t\"\n"
            )
            .parse()
            .unwrap()
        };
        // Given a service crate using kit and serde, When its closure is taken, Then another service's tokio is not in it
        let before = crate_closure(&lock("1"), &["svc".into()]);
        assert_eq!(before.len(), 3, "{before:?}");
        // When serde moves, Then only its entry differs
        let after = crate_closure(&lock("2"), &["svc".into()]);
        assert!(before.symmetric_difference(&after).all(|entry| entry.starts_with("serde ")) && before != after, "{after:?}");
    }
}
