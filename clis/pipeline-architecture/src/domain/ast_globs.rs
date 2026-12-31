//! The `files:` globs of the ast-grep rules, generated from the package types (`wf check --layout`, region `rule-files`): a typed
//! Rust package gets the rules of its type the day it is typed, and no rule file lists a crate by hand.
use serde_json::Value as Json;
use std::collections::BTreeSet;
use std::path::Path;

/// A package as the generator sees it: its directory, its declared type and its `[package.metadata.arch]` table.
pub(crate) struct Typed<'a> {
    pub dir: &'a str,
    pub name: &'a str,
    pub ty: Option<&'a str>,
    pub options: &'a Json,
    /// The `.rs` files directly in `src`, named by the caller (the domain does no I/O).
    pub root_files: &'a [String],
}

fn strings(value: &Json) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

/// A package is pure when its type says so or the package opts in with `pure = true` (a flat adapter crate that holds only rules and ports).
pub(crate) fn is_pure(ty: Option<&str>, options: &Json, types: &Json) -> bool {
    ty.and_then(|t| types.get(t)).is_some_and(|s| s["pure"].as_bool() == Some(true)) || options["pure"].as_bool() == Some(true)
}

/// Whether an entry names the package: by its type, by an option of its arch table, or (for a rule over rings) by naming neither.
fn selects(entry: &Json, p: &Typed, ty: &str, whole_src: bool) -> bool {
    let set = |option: &str| p.options[option].as_bool() == Some(true);
    let wanted = strings(&entry["types"]);
    let named = wanted.iter().any(|t| t == ty) || entry["option"].as_str().is_some_and(set) || entry["allTypes"].as_bool() == Some(true);
    let by_default = if whole_src { entry["pureOverride"].as_bool() == Some(true) && set("pure") } else { wanted.is_empty() && entry["option"].is_null() };
    named || by_default
}

/// The glob lines of one rule file. An entry names the packages it covers by `types` or by an `option` of their arch table set to true (and `pureOverride` adds every package that opts in
/// as pure) and what it covers in them by `rings`: `["domain"]` (of every package when neither `types` nor `option` is given) is `src/domain/**/*.rs`, `"*"` is every ring of the type, and the
/// entry's `ringFiles` adds `src/<ring>.rs` where that file exists. Without `rings` it covers the whole `src`. `under` keeps the packages of one top folder,
/// `binaries` only the files a binary starts in.
pub(crate) fn render(root: &Path, entry: &Json, types: &Json, packages: &[Typed]) -> String {
    let ring_files = entry["ringFiles"].as_bool() == Some(true);
    let skip = strings(&entry["skipRings"]);
    let all_types = entry["allTypes"].as_bool() == Some(true);
    let excluded = strings(&entry["excludePackages"]);
    let excluded_types = strings(&entry["excludeTypes"]);
    let all_rings = entry["rings"].as_str() == Some("*");
    let rings = strings(&entry["rings"]);
    // ast-grep matches a glob against the path from the directory of its sgconfig.yml (`backend/` for `backend/arch-rules`), so a package
    // below that directory is spelled without it and one outside it keeps its repository path (`../libraries/x` is matched by `**/libraries/x`).
    let base = Path::new(entry["file"].as_str().unwrap_or("")).parent().and_then(Path::parent).and_then(Path::to_str).unwrap_or("");
    let under = entry["under"].as_str().map(|dir| format!("{dir}/"));
    let mut globs = BTreeSet::new();
    for p in packages.iter().filter(|p| under.as_ref().is_none_or(|dir| p.dir.starts_with(dir))) {
        let shown = p.dir.strip_prefix(base).map(|r| r.trim_start_matches('/')).filter(|_| !base.is_empty()).unwrap_or(p.dir);
        let Some(ty) = p.ty.filter(|t| types.get(*t).is_some_and(|s| s["ecosystem"] == "rust")) else { continue };
        if excluded.iter().any(|n| n == p.name) || excluded_types.iter().any(|t| t == ty) {
            continue;
        }
        if !selects(entry, p, ty, rings.is_empty() && !all_rings) {
            continue;
        }
        let src = root.join(p.dir).join("src");
        if !src.is_dir() {
            continue;
        }
        if entry["binaries"].as_bool() == Some(true) {
            if src.join("main.rs").is_file() {
                globs.insert(format!("**/{shown}/src/main.rs"));
            }
            if src.join("bin").is_dir() {
                globs.insert(format!("**/{shown}/src/bin/**/*.rs"));
            }
            continue;
        }
        if rings.is_empty() && !all_rings {
            if skip.is_empty() {
                globs.insert(format!("**/{shown}/src/**/*.rs"));
                continue;
            }
            if all_types {
                // a glob's `*` crosses `/`, so the crate root files are named one by one
                for file in p.root_files {
                    globs.insert(format!("**/{shown}/src/{file}"));
                }
                if src.join("bin").is_dir() {
                    globs.insert(format!("**/{shown}/src/bin/**/*.rs"));
                }
            }
            for root_file in ["lib.rs", "ports.rs"].into_iter().filter(|f| !all_types && src.join(f).is_file()) {
                globs.insert(format!("**/{shown}/src/{root_file}"));
            }
            for ring in types[ty]["rings"].as_object().into_iter().flat_map(|r| r.keys()).filter(|r| !skip.contains(r) && src.join(r).is_dir()) {
                globs.insert(format!("**/{shown}/src/{ring}/**/*.rs"));
            }
            continue;
        }
        let own: Vec<String> = types[ty]["rings"].as_object().map(|r| r.keys().cloned().collect()).unwrap_or_default();
        let names = if all_rings { own.clone() } else { rings.iter().filter(|r| own.contains(r)).cloned().collect() };
        for ring in names {
            if src.join(&ring).is_dir() {
                globs.insert(format!("**/{shown}/src/{ring}/**/*.rs"));
            }
            if ring_files && src.join(format!("{ring}.rs")).is_file() {
                globs.insert(format!("**/{shown}/src/{ring}.rs"));
            }
        }
    }
    globs.iter().map(|g| format!("  - \"{g}\"\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_a_type_or_an_own_flag_when_purity_is_asked_then_either_makes_a_package_pure() {
        let types = json!({ "core": { "pure": true }, "lib": { "pure": false } });
        assert!(is_pure(Some("core"), &json!({}), &types));
        assert!(is_pure(Some("lib"), &json!({ "pure": true }), &types));
        assert!(!is_pure(Some("lib"), &json!({}), &types));
        assert!(!is_pure(None, &json!({}), &types));
    }

    #[test]
    fn given_rust_packages_when_an_entry_asks_for_a_ring_then_only_packages_that_have_the_ring_get_a_glob_in_sorted_order() {
        let root = std::env::temp_dir().join(format!("ast-globs-{}", std::process::id()));
        for dir in ["backend/b/src/domain", "backend/a/src/domain", "backend/c/src/api"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let types = json!({ "svc": { "ecosystem": "rust", "rings": { "domain": [], "api": [] } } });
        let options = json!({});
        let packages: Vec<Typed> = ["backend/b", "backend/a", "backend/c"].into_iter().map(|dir| Typed { dir, name: dir, ty: Some("svc"), options: &options, root_files: &[] }).collect();
        let entry = json!({ "file": "backend/arch-rules/x.yml", "types": ["svc"], "rings": ["domain"] });
        let globs = render(&root, &entry, &types, &packages);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(globs, "  - \"**/a/src/domain/**/*.rs\"\n  - \"**/b/src/domain/**/*.rs\"\n");
    }

    #[test]
    fn given_an_excluded_type_when_a_whole_src_is_asked_for_then_only_the_other_types_get_a_glob() {
        let root = std::env::temp_dir().join(format!("ast-globs-types-{}", std::process::id()));
        for dir in ["clis/a/src", "dbs/b/src"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let types = json!({ "cli": { "ecosystem": "rust", "rings": {} }, "db": { "ecosystem": "rust", "rings": {} } });
        let options = json!({});
        let packages = [Typed { dir: "clis/a", name: "a", ty: Some("cli"), options: &options, root_files: &[] }, Typed { dir: "dbs/b", name: "b", ty: Some("db"), options: &options, root_files: &[] }];
        let entry = json!({ "file": "x/rules/y.yml", "allTypes": true, "excludeTypes": ["db"] });
        let globs = render(&root, &entry, &types, &packages);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(globs, "  - \"**/clis/a/src/**/*.rs\"\n");
    }
    #[test]
    fn given_an_entry_for_one_folder_when_rendered_then_only_its_packages_get_a_glob() {
        // Given a tool and a library of the same type
        let root = tempfile::tempdir().unwrap();
        for dir in ["clis/a/src/bin", "libraries/b/src/bin"] {
            std::fs::create_dir_all(root.path().join(dir)).unwrap();
        }
        let types = json!({ "lib": { "ecosystem": "rust", "rings": {} } });
        let options = json!({});
        let packages = ["clis/a", "libraries/b"].map(|dir| Typed { dir, name: dir, ty: Some("lib"), options: &options, root_files: &[] });

        // When a rule asks for all types under clis
        let globs = render(root.path(), &json!({ "file": "clis/rules/y.yml", "allTypes": true, "under": "clis" }), &types, &packages);

        // Then the library is left out, and a rule about binaries covers only the files they start in
        assert_eq!(globs, "  - \"**/a/src/**/*.rs\"\n");
        let binaries = render(root.path(), &json!({ "file": "clis/rules/y.yml", "allTypes": true, "under": "clis", "binaries": true }), &types, &packages);
        assert_eq!(binaries, "  - \"**/a/src/bin/**/*.rs\"\n");
    }
}
