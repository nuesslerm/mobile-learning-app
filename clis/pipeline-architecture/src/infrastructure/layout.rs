//! `wf check --layout`: every package declares a type from `data/package-types.json`, sits the way the type says, depends only on what the
//! type allows, and the generated regions of config files match the manifest. Report-only: it prints the findings and exits 0 unless
//! `--strict` is given. Read from the tree with no toolchain, like `ts_packages`.
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const MANIFEST: &str = "clis/pipeline/data/package-types.json";
pub const KNOWN: &str = "clis/pipeline/data/layout-known.json";
const SKIP: [&str; 5] = ["node_modules", "target", "references", "dist", "fixtures"];

pub const LAYOUT: wf_kit::args::Spec = wf_kit::args::Spec { flags: &["layout", "strict", "write", "write-known"], positional: wf_kit::args::Positional::None, ..wf_kit::args::Spec::NONE };

pub struct Report {
    pub json: Json,
    pub findings: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Normal,
    /// A normal dependency behind a feature (`optional = true`): how a crate ships its doubles behind `testing`.
    Optional,
    Dev,
}

struct Package {
    dir: String,
    name: String,
    ty: Option<String>,
    options: Json,
    deps: Vec<(String, Kind)>,
}

struct Finding {
    pass: &'static str,
    dir: String,
    message: String,
}

fn read_json(path: &Path) -> Option<Json> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn strings(value: &Json) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

fn rel(root: &Path, dir: &Path) -> String {
    dir.strip_prefix(root).map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

fn cargo_package(dir: String, manifest: &toml::Value) -> Option<Package> {
    let package = manifest.get("package")?;
    let name = package.get("name")?.as_str()?.to_string();
    let arch = package.get("metadata").and_then(|m| m.get("arch"));
    let ty = arch.and_then(|a| a.get("type")).and_then(|t| t.as_str()).map(str::to_string);
    let options = arch.and_then(|a| serde_json::to_value(a).ok()).unwrap_or(Json::Null);
    let mut deps = Vec::new();
    for (table, kind) in [("dependencies", Kind::Normal), ("build-dependencies", Kind::Normal), ("dev-dependencies", Kind::Dev)] {
        for (key, entry) in manifest.get(table).and_then(|t| t.as_table()).into_iter().flatten() {
            let real = entry.get("package").and_then(|p| p.as_str()).unwrap_or(key);
            let optional = kind == Kind::Normal && entry.get("optional").and_then(|o| o.as_bool()) == Some(true);
            deps.push((real.to_string(), if optional { Kind::Optional } else { kind }));
        }
    }
    Some(Package { dir, name, ty, options, deps })
}

fn node_package(dir: String, manifest: &Json) -> Package {
    let arch = manifest.get("arch");
    let ty = arch.and_then(|a| a["type"].as_str()).map(str::to_string);
    let mut deps = Vec::new();
    for (table, kind) in [("dependencies", Kind::Normal), ("peerDependencies", Kind::Normal), ("devDependencies", Kind::Dev)] {
        for key in manifest.get(table).and_then(Json::as_object).into_iter().flat_map(|o| o.keys()) {
            deps.push((key.clone(), kind));
        }
    }
    let name = manifest["name"].as_str().map_or_else(|| dir.clone(), str::to_string);
    Package { dir, name, ty, options: arch.cloned().unwrap_or(Json::Null), deps }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<Package>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut subdirs = Vec::new();
    let mut here = BTreeSet::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.path().is_dir() {
            if !SKIP.contains(&name.as_str()) && !name.starts_with('.') {
                subdirs.push(entry.path());
            }
        } else {
            here.insert(name);
        }
    }
    let at = rel(root, dir);
    let has_cargo = here.contains("Cargo.toml");
    if has_cargo {
        let manifest = crate::infrastructure::manifests::read(&dir.join("Cargo.toml"));
        out.extend(manifest.and_then(|m| cargo_package(at.clone(), &m)));
    }
    // A package.json next to a Cargo.toml is the Nx wrapper of that crate, not a package of its own.
    if !at.is_empty() && !has_cargo {
        if here.contains("package.json") {
            out.extend(read_json(&dir.join("package.json")).map(|m| node_package(at.clone(), &m)));
        } else if let Some(project) = read_json(&dir.join("project.json")).filter(|p| p.get("arch").is_some()) {
            let name = project["name"].as_str().unwrap_or(&at).to_string();
            let ty = project["arch"]["type"].as_str().map(str::to_string);
            out.push(Package { dir: at.clone(), name, ty, options: project["arch"].clone(), deps: Vec::new() });
        }
    }
    subdirs.sort();
    for sub in subdirs {
        walk(root, &sub, out);
    }
}

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail),
    }
}

fn exists(base: &Path, alternatives: &str) -> bool {
    alternatives.split('|').any(|alt| base.join(alt).exists())
}

fn ring_root(base: &Path, spec: &Json) -> Option<String> {
    strings(&spec["ringRoots"]).into_iter().find(|r| base.join(r).is_dir())
}

fn placement(root: &Path, p: &Package, ty: &str, spec: &Json, out: &mut Vec<Finding>) {
    let mut add = |message: String| out.push(Finding { pass: "placement", dir: p.dir.clone(), message });
    let base = root.join(&p.dir);
    let Some(ring) = ring_root(&base, spec) else { return add(format!("type {ty} has no {} directory", strings(&spec["ringRoots"]).join(" or "))) };
    let at = base.join(&ring);
    let shown = |name: &str| if ring == "." { name.to_string() } else { format!("{ring}/{name}") };
    for need in strings(&spec["requiredFiles"]) {
        if !exists(&at, &need) {
            add(format!("type {ty} requires {}", shown(&need)));
        }
    }
    for group in spec["requiredAnyOf"].as_array().into_iter().flatten() {
        let names = strings(group);
        if !names.iter().any(|n| exists(&at, n)) {
            add(format!("type {ty} requires one of {}", names.iter().map(|n| shown(n)).collect::<Vec<_>>().join(", ")));
        }
    }
    for name in strings(&spec["forbiddenFiles"]).into_iter().chain(strings(&spec["forbiddenDirs"])) {
        if at.join(&name).exists() {
            add(format!("type {ty} forbids {}", shown(&name)));
        }
    }
    let mut allowed = strings(&spec["allowedRoot"]);
    allowed.extend(spec["rings"].as_object().into_iter().flat_map(|r| r.keys().flat_map(|k| [k.clone(), format!("{k}.rs")])));
    allowed.extend(strings(&p.options["widgets"]));
    allowed.extend(strings(&p.options["subFeatures"]));
    allowed.extend(strings(&p.options["dirs"]));
    let forbidden: Vec<String> = strings(&spec["forbiddenFiles"]).into_iter().chain(strings(&spec["forbiddenDirs"])).collect();
    let mut names: Vec<String> = std::fs::read_dir(&at).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    for name in names {
        let ignored = name.starts_with('.') || SKIP.contains(&name.as_str());
        if !ignored && !forbidden.contains(&name) && !allowed.iter().any(|a| matches(a, &name)) {
            add(format!("{} is not part of type {ty}; allowed: {}", shown(&name), allowed.join(", ")));
        }
    }
}

fn holds_rust(dir: &Path) -> bool {
    let mut files = Vec::new();
    walk_files(dir, &mut files);
    files.iter().any(|f| f.extension().is_some_and(|e| e == "rs"))
}

/// A Rust package whose type lists `ringContent.rootFiles` keeps its `.rs` files at the crate root only under those names and everything else inside a ring or a root directory the
/// type lists: the packages of a type whose `allowedRoot` is a wildcard (a hexagonal CLI) have no other check on what sits beside the rings.
fn content(root: &Path, p: &Package, spec: &Json, out: &mut Vec<Finding>) {
    let content = &spec["ringContent"];
    if spec["ecosystem"] != "rust" || !content["rootFiles"].is_array() || !strings(&spec["allowedRoot"]).iter().any(|a| a == "*") {
        return;
    }
    let at = root.join(&p.dir).join("src");
    let mut allowed = strings(&content["rootFiles"]);
    allowed.extend(strings(&content["rootDirs"]));
    allowed.extend(strings(&p.options["dirs"]));
    allowed.extend(spec["rings"].as_object().into_iter().flat_map(|r| r.keys().flat_map(|k| [k.clone(), format!("{k}.rs")])));
    let mut names: Vec<(String, bool)> = std::fs::read_dir(&at).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path().is_dir())).collect();
    names.sort();
    for (name, is_dir) in names {
        let rust = if is_dir { holds_rust(&at.join(&name)) } else { name.ends_with(".rs") };
        if rust && !allowed.iter().any(|a| matches(a, &name)) {
            out.push(Finding { pass: "content", dir: p.dir.clone(), message: format!("src/{name} is outside the rings and the root files of its type") });
        }
    }
}

/// A feature that opts into layer-scoped checks (`metadata.layerChecks` in its project.json) has a `lint:<ring>` target for every ring directory it holds,
/// reading exactly that ring: the staged gate lints a touched ring through it, so a ring without one would be skipped silently.
fn layer_targets(root: &Path, p: &Package, spec: &Json, out: &mut Vec<Finding>) {
    let base = root.join(&p.dir);
    let Some(project) = read_json(&base.join("project.json")).filter(|j| j["metadata"]["layerChecks"].is_object()) else { return };
    let names: Vec<String> = spec["rings"].as_object().into_iter().flat_map(|r| r.keys().cloned()).collect();
    let mut rings = names.clone();
    for sub in strings(&p.options["subFeatures"]) {
        rings.extend(names.iter().map(|name| format!("{sub}/{name}")));
    }
    for ring in rings.into_iter().filter(|ring| base.join(ring).is_dir()) {
        let target = format!("lint:{}", ring.replace('/', "-"));
        let reads = strings(&project["targets"][&target]["inputs"]).contains(&format!("{{projectRoot}}/{ring}/**/*"));
        if !reads {
            out.push(Finding { pass: "layers", dir: p.dir.clone(), message: format!("ring {ring} has no {target} target reading {{projectRoot}}/{ring}/**/*") });
        }
    }
    ring_triggers(&base, p, &project, spec, out);
}

/// What each ring's targets read (`ringTrigger` in the manifest): `test:unit:<ring>` reads the ring and the inner rings it imports; a ring holding flow tests has a
/// `test:flow:<ring>` target reading only outer rings, so an inner-ring change never reruns a flow test; every ring-scoped target carries its `ring:<ring>` tag.
fn ring_triggers(base: &Path, p: &Package, project: &Json, spec: &Json, out: &mut Vec<Finding>) {
    if spec["ringTrigger"].is_null() {
        return;
    }
    let under = if ring_root(base, spec).as_deref() == Some("src") { "src/" } else { "" };
    let reads = |target: &str, ring: &str| strings(&project["targets"][target]["inputs"]).iter().any(|i| i.starts_with(&format!("{{projectRoot}}/{under}{ring}/")));
    let mut add = |message: String| out.push(Finding { pass: "triggers", dir: p.dir.clone(), message });
    let in_app = !base.join("package.json").is_file();
    let ring_dirs = |ring: &str| -> Vec<(String, String)> {
        let mut dirs = vec![(ring.to_string(), ring.to_string())];
        dirs.extend(strings(&p.options["subFeatures"]).into_iter().map(|sub| (format!("{sub}/{ring}"), format!("{sub}-{ring}"))));
        dirs
    };
    for (ring, imports) in spec["ringTrigger"]["unit"].as_object().into_iter().flatten() {
        let target = format!("test:unit:{ring}");
        if project["targets"].get(&target).is_none() {
            continue;
        }
        for dep in strings(imports).into_iter().filter(|dep| !reads(&target, dep)) {
            add(format!("{target} does not read {{projectRoot}}/{dep}/, a ring {ring} imports"));
        }
    }
    let flow = &spec["ringTrigger"]["flow"];
    let inner = strings(&spec["unitOnlyRings"]);
    for ring in spec["rings"].as_object().into_iter().flat_map(|r| r.keys()) {
        for (dir, suffix) in ring_dirs(ring) {
            let target = format!("test:flow:{suffix}");
            let mut files = Vec::new();
            walk_files(&base.join(&dir), &mut files);
            let holds_flow = files.iter().any(|f| f.file_name().is_some_and(|n| n.to_string_lossy().contains(".flow.test.")));
            let has = project["targets"].get(&target).is_some();
            if in_app && holds_flow && flow.get(ring).is_some() && !has {
                add(format!("ring {dir} holds flow tests but has no {target} target"));
            }
            if has && inner.contains(ring) {
                add(format!("{target} runs flow tests of the inner ring {ring}: only {} rings trigger flow tests", flow.as_object().map(|f| f.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default()));
            }
            if has {
                // a sub-feature's flow target reads its own ring; the rings it imports sit in the sub-feature too
                let sub = dir != *ring;
                for need in strings(&flow[ring]).iter().filter(|need| !sub || *need == ring) {
                    let at = if sub { dir.clone() } else { need.clone() };
                    if !reads(&target, &at) {
                        add(format!("{target} does not read {{projectRoot}}/{at}/, which a {ring} flow test renders"));
                    }
                }
                for inner_ring in inner.iter().filter(|r| reads(&target, r)) {
                    add(format!("{target} reads the inner ring {{projectRoot}}/{inner_ring}/: an inner-ring change must not rerun flow tests"));
                }
            }
            for prefix in ["lint", "test:unit", "test:flow"] {
                let name = format!("{prefix}:{suffix}");
                let tagged = strings(&project["targets"][&name]["metadata"]["tags"]).contains(&format!("ring:{ring}"));
                if project["targets"].get(&name).is_some() && !tagged {
                    add(format!("{name} lacks the ring:{ring} tag"));
                }
            }
        }
    }
}

/// An inner ring (`unitOnlyRings` of the type) holds unit tests only: a `*.flow.test.*` file in it renders in a flow run that an inner-ring change must not trigger.
/// A flow test that renders belongs in `ui/` (or `di/`, `routes/`); one that does not is a `*.test.*` unit test.
fn flow_placement(root: &Path, p: &Package, spec: &Json, out: &mut Vec<Finding>) {
    let inner = strings(&spec["unitOnlyRings"]);
    let base = root.join(&p.dir);
    let Some(ring_root) = ring_root(&base, spec) else { return };
    let at = base.join(&ring_root);
    let mut homes = Vec::new();
    for ring in &inner {
        homes.push((ring.clone(), at.join(ring)));
        homes.extend(strings(&p.options["subFeatures"]).into_iter().map(|sub| (format!("{sub}/{ring}"), at.join(&sub).join(ring))));
    }
    for (ring, dir) in homes.into_iter().filter(|(_, dir)| dir.is_dir()) {
        let mut files = Vec::new();
        walk_files(&dir, &mut files);
        files.sort();
        for file in files.iter().filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().contains(".flow.test."))) {
            let shown = file.strip_prefix(&base).unwrap_or(file).to_string_lossy().to_string();
            out.push(Finding { pass: "flowPlacement", dir: p.dir.clone(), message: format!("{shown} is a flow test in the inner ring {ring}: inner rings hold unit tests (`*.test.*`); a test that renders belongs in ui/") });
        }
    }
}

/// The files under `dir` (not into `node_modules`, `target` or fixtures) whose text or name says `want`.
fn walk_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if SKIP.contains(&name.as_str()) || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            walk_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Whether a ring holds a test of the kind its type requires (`ringTests` in the manifest): a `*.test.*` file in a TypeScript ring; in a Rust ring a `#[test]` for `unit`, and for
/// `contract` and `flow` a `#[test]` or a file or folder of the crate's `tests/` named for the kind (`contract*`, the older `integration*`, `flow*`).
fn ring_has_test(base: &Path, ring_dir: &Path, ecosystem: &str, ring: &str, kind: &str) -> bool {
    let mut files = Vec::new();
    if ring_dir.is_dir() {
        walk_files(ring_dir, &mut files);
    } else {
        files.push(base.join(format!("src/{ring}.rs")));
    }
    if ecosystem == "ts" {
        return files.iter().any(|f| f.file_name().is_some_and(|n| n.to_string_lossy().contains(".test.")));
    }
    let in_ring = files.iter().any(|f| std::fs::read_to_string(f).is_ok_and(|t| t.contains("#[test]") || t.contains("#[tokio::test")));
    if in_ring || kind == "unit" {
        return in_ring;
    }
    let names: &[&str] = if kind == "flow" { &["flow"] } else { &["contract", "integration"] };
    std::fs::read_dir(base.join("tests")).into_iter().flatten().flatten().any(|e| names.iter().any(|n| e.file_name().to_string_lossy().starts_with(n)))
}

/// A ring of a typed package holds a test of the kind the manifest requires of it (`ringTests`): the layers each have their kind of test (issue 117, B1 and G1).
fn ring_tests(root: &Path, p: &Package, spec: &Json, out: &mut Vec<Finding>) {
    let Some(required) = spec["ringTests"].as_object() else { return };
    let base = root.join(&p.dir);
    let Some(ring_root) = ring_root(&base, spec) else { return };
    let at = base.join(&ring_root);
    let ecosystem = spec["ecosystem"].as_str().unwrap_or("");
    for (ring, kind) in required {
        let kind = kind.as_str().unwrap_or("");
        let dir = at.join(ring);
        if !dir.is_dir() && !at.join(format!("{ring}.rs")).is_file() {
            continue;
        }
        if !ring_has_test(&base, &dir, ecosystem, ring, kind) {
            out.push(Finding { pass: "tests", dir: p.dir.clone(), message: format!("ring {ring} has no {kind} test") });
        }
    }
}

/// A boolean of the package's type (`pure`, `io`, `devOnly`, `noConsumerDeps`) that the package's own `[package.metadata.arch]` table may set too: one type holds crates that differ in it.
fn flag(p: &Package, types: &Json, name: &str) -> bool {
    p.options[name].as_bool() == Some(true) || p.ty.as_deref().and_then(|t| types.get(t)).is_some_and(|spec| spec[name].as_bool() == Some(true))
}

fn edges(packages: &[Package], types: &Json, out: &mut Vec<Finding>) {
    let by_name: BTreeMap<&str, &Package> = packages.iter().map(|p| (p.name.as_str(), p)).collect();
    for from in packages {
        for (dep, kind) in &from.deps {
            let Some(to) = by_name.get(dep.as_str()).filter(|t| t.dir != from.dir) else { continue };
            let Some(to_ty) = to.ty.as_deref().filter(|t| types.get(*t).is_some()) else { continue };
            let dev_only = flag(to, types, "devOnly");
            let how = if *kind == Kind::Dev { "dev-depends on" } else { "depends on" };
            let mut add = |message: String| out.push(Finding { pass: "edges", dir: from.dir.clone(), message });
            if dev_only && *kind == Kind::Normal {
                add(format!("depends on {} ({to_ty}), which is reachable only through dev-dependencies", to.name));
                continue;
            }
            if dev_only && *kind == Kind::Optional {
                continue;
            }
            let Some(from_ty) = from.ty.as_deref().and_then(|t| types.get(t).map(|s| (t, s))) else { continue };
            let mut allowed = strings(&from_ty.1["mayDependOn"]);
            if *kind == Kind::Dev {
                allowed.extend(strings(&from_ty.1["mayDevDependOn"]));
            }
            if *kind != Kind::Dev && flag(to, types, "io") && crate::domain::ast_globs::is_pure(from.ty.as_deref(), &from.options, types) {
                add(format!("a pure package depends on {} ({to_ty}), which does I/O", to.name));
                continue;
            }
            let counts_as = types[to_ty]["edgeAs"].as_str().unwrap_or(to_ty);
            if !allowed.iter().any(|a| a == to_ty || a == counts_as) {
                add(format!("{} {} ({to_ty}); type {} may depend on [{}]", how, to.name, from_ty.0, allowed.join(", ")));
            }
        }
    }
}

/// The packages each package reaches through normal and build dependencies: what a production build of it contains.
fn reach<'a>(by_name: &BTreeMap<&'a str, &'a Package>) -> BTreeMap<&'a str, BTreeSet<&'a str>> {
    let direct = |name: &str| -> Vec<&'a str> { by_name[name].deps.iter().filter(|(_, k)| *k != Kind::Dev).filter_map(|(d, _)| by_name.get_key_value(d.as_str()).map(|(k, _)| *k)).collect() };
    let mut all = BTreeMap::new();
    for start in by_name.keys() {
        let (mut seen, mut stack) = (BTreeSet::new(), direct(start));
        while let Some(next) = stack.pop() {
            if seen.insert(next) {
                stack.extend(direct(next));
            }
        }
        all.insert(*start, seen);
    }
    all
}

/// A type with `noConsumerDeps` (an adapter library) names nothing that consumes it, not even as a dev-dependency: Cargo allows that cycle,
/// and it would make the consumer's types part of the library's own tests and its crate graph part of the library's Nx inputs.
fn consumers(packages: &[Package], types: &Json, out: &mut Vec<Finding>) {
    let by_name: BTreeMap<&str, &Package> = packages.iter().map(|p| (p.name.as_str(), p)).collect();
    let reached = reach(&by_name);
    for lib in packages.iter().filter(|p| flag(p, types, "noConsumerDeps")) {
        let named: BTreeSet<&str> = lib.deps.iter().map(|(d, _)| d.as_str()).filter(|d| *d != lib.name && reached.get(d).is_some_and(|through| through.contains(lib.name.as_str()))).collect();
        for consumer in named {
            out.push(Finding { pass: "edges", dir: lib.dir.clone(), message: format!("depends on {consumer}, which consumes it") });
        }
    }
}

fn purity(packages: &[Package], types: &Json, out: &mut Vec<Finding>) {
    for p in packages {
        let pure = crate::domain::ast_globs::is_pure(p.ty.as_deref(), &p.options, types);
        for (dep, _) in p.deps.iter().filter(|(d, k)| pure && *k != Kind::Dev && crate::infrastructure::core_purity::IO_CRATES.contains(&d.as_str())) {
            out.push(Finding { pass: "edges", dir: p.dir.clone(), message: format!("a pure type depends on the I/O crate {dep}") });
        }
    }
}

/// The ls-lint keys of every typed package, from its type's `lsLint` entries.
fn ls_lint(root: &Path, types: &Json, packages: &[Package]) -> String {
    let mut sorted: Vec<&Package> = packages.iter().collect();
    sorted.sort_by(|a, b| a.dir.cmp(&b.dir));
    let mut out = String::new();
    for p in sorted {
        let Some(spec) = p.ty.as_deref().and_then(|t| types.get(t)) else { continue };
        let modules = strings(&p.options["modules"]);
        for entry in spec["lsLint"].as_array().into_iter().flatten() {
            let path = entry["path"].as_str().unwrap_or("src");
            // a key for a directory the package does not have would be a dead reference
            let fixed = path.split('*').next().unwrap_or(path).trim_end_matches('/');
            if !root.join(&p.dir).join(fixed).exists() {
                continue;
            }
            out.push_str(&format!("  {}/{path}:\n", p.dir));
            let mut rules: BTreeMap<String, String> = BTreeMap::new();
            for (ext, value) in entry["rules"].as_object().into_iter().flatten() {
                let value = value.as_str().unwrap_or("");
                match ext.strip_suffix("@modules") {
                    Some(base) if !modules.is_empty() => {
                        rules.insert(base.to_string(), value.replace("{modules}", &modules.iter().map(|m| format!("|{m}")).collect::<String>()));
                    }
                    Some(_) => {}
                    None => {
                        rules.entry(ext.clone()).or_insert_with(|| value.to_string());
                    }
                }
            }
            for (ext, value) in rules {
                out.push_str(&format!("    {ext}: {value}\n"));
            }
        }
    }
    out
}

fn js_key(name: &str) -> String {
    if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { name.to_string() } else { format!("'{name}'") }
}

fn js_list(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|i| format!("'{i}'")).collect::<Vec<_>>().join(", "))
}

/// The in-app features (a `project.json` with an `arch` key and no `package.json`) and the feature packages under `scope`, as the
/// `FEATURES` and `PACKAGES` constants the app's dependency-cruiser config and lint script read.
fn feature_map(root: &Path, scope: &str, types: &Json, packages: &[Package]) -> String {
    let mut sorted: Vec<&Package> = packages.iter().filter(|p| p.dir.strip_prefix(scope).is_some_and(|r| r.starts_with('/') && !r[1..].contains('/'))).collect();
    sorted.sort_by(|a, b| a.dir.cmp(&b.dir));
    let (mut features, mut standalone) = (String::new(), Vec::new());
    for p in sorted {
        let Some(ty) = p.ty.as_deref().filter(|t| types.get(*t).is_some_and(|s| s["ecosystem"] == "ts")) else { continue };
        let name = p.dir[scope.len() + 1..].to_string();
        if root.join(&p.dir).join("package.json").exists() {
            standalone.push(name);
            continue;
        }
        let mut fields = vec![format!("type: '{ty}'")];
        for option in ["widgets", "subFeatures"] {
            let list = strings(&p.options[option]);
            if !list.is_empty() {
                fields.push(format!("{option}: {}", js_list(&list)));
            }
        }
        features.push_str(&format!("  {}: {{ {} }},\n", js_key(&name), fields.join(", ")));
    }
    format!("const FEATURES = {{\n{features}}};\nconst PACKAGES = {};\n", js_list(&standalone))
}

/// The ring names of every TypeScript feature type and the rings each may import (`testing` is a ring the presets handle apart).
fn ring_map(types: &Json) -> String {
    let mut out = String::from("const RINGS = {\n");
    for (name, spec) in types.as_object().into_iter().flatten().filter(|(_, s)| s["ecosystem"] == "ts") {
        let rings: Vec<String> = spec["rings"].as_object().into_iter().flatten().filter(|(k, _)| *k != "testing").map(|(k, v)| format!("{k}: {}", js_list(&strings(v)))).collect();
        out.push_str(&format!("  '{name}': {{ {} }},\n", rings.join(", ")));
    }
    out + "};\n"
}

/// What each TypeScript feature type allows in its rings (`ringContent`): the rings that may hold `.tsx` files and the ones that may import an I/O library.
fn ring_content(types: &Json) -> String {
    let mut out = String::from("const RING_CONTENT = {\n");
    for (name, spec) in types.as_object().into_iter().flatten().filter(|(_, s)| s["ecosystem"] == "ts" && s["ringContent"].is_object()) {
        let with = |flag: &str| -> Vec<String> { spec["ringContent"]["rings"].as_object().into_iter().flatten().filter(|(_, r)| r[flag].as_bool() == Some(true)).map(|(k, _)| k.clone()).collect() };
        out.push_str(&format!("  '{name}': {{ tsx: {}, io: {}, ioLibraries: {} }},\n", js_list(&with("tsx")), js_list(&with("io")), js_list(&strings(&spec["ringContent"]["ioLibraries"]))));
    }
    out + "};\n"
}

fn cell(items: &[String]) -> String {
    if items.is_empty() { "none".into() } else { items.iter().map(|i| format!("`{}`", i.replace('|', " or "))).collect::<Vec<_>>().join(", ") }
}

/// What `ringContent` bans or allows per ring, in a few words: the number of paths a Rust ring may not name, the TypeScript rings that may hold `.tsx` or import an I/O library.
fn ring_content_cell(spec: &Json) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (ring, rule) in spec["ringContent"]["rings"].as_object().into_iter().flatten() {
        let banned = strings(&rule["forbidUse"]).len();
        if banned > 0 {
            parts.push(format!("`{ring}` names none of {banned} I/O paths"));
        }
        for (flag, what) in [("tsx", ".tsx files"), ("io", "I/O libraries")] {
            if rule[flag].as_bool() == Some(true) {
                parts.push(format!("`{ring}` may hold {what}"));
            }
        }
    }
    if spec["ringContent"]["exclusiveTo"].is_array() {
        parts.push("SeaORM entities and migrations only in `infrastructure`".into());
    }
    if parts.is_empty() { "none".into() } else { parts.join("; ") }
}

/// One table row per package type: the shape the manifest declares, so the doc cannot disagree with the check.
fn shape_table(types: &Json) -> String {
    let mut out = String::from("| Type | Ecosystem | Pure | Rings (may import) | Ring content | Required | At the root | Forbidden | May depend on | May dev-depend on |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n");
    for (name, spec) in types.as_object().into_iter().flatten() {
        let rings: Vec<String> = spec["rings"].as_object().into_iter().flatten().map(|(k, v)| if strings(v).is_empty() { k.clone() } else { format!("{k} -> {}", strings(v).join(", ")) }).collect();
        let mut required = strings(&spec["requiredFiles"]);
        required.extend(spec["requiredAnyOf"].as_array().into_iter().flatten().map(|g| strings(g).join(" or ")));
        let mut forbidden = strings(&spec["forbiddenDirs"]);
        forbidden.extend(strings(&spec["forbiddenFiles"]));
        let ring_cell = if rings.is_empty() { "none".into() } else { rings.join("; ") };
        let pure = if spec["pure"].as_bool().unwrap_or(false) { "yes" } else { "no" };
        out.push_str(&format!(
            "| `{name}` | {} | {pure} | {ring_cell} | {} | {} | {} | {} | {} | {} |\n",
            spec["ecosystem"].as_str().unwrap_or(""),
            ring_content_cell(spec),
            cell(&required),
            cell(&strings(&spec["allowedRoot"])),
            cell(&forbidden),
            cell(&strings(&spec["mayDependOn"])),
            cell(&strings(&spec["mayDevDependOn"]))
        ));
    }
    out
}

/// What a generated region of the given name holds, one line per entry.
fn render(root: &Path, entry: &Json, manifest: &Json, packages: &[Package]) -> Option<String> {
    let types = &manifest["types"];
    match entry["region"].as_str()? {
        "types" => Some(types.as_object()?.keys().map(|k| format!("- {k}\n")).collect()),
        "ls-lint" => Some(ls_lint(root, types, packages)),
        "feature-map" => Some(feature_map(root, entry["scope"].as_str()?, types, packages)),
        "rings" => Some(ring_map(types)),
        "ring-content" => Some(ring_content(types)),
        "shape-table" => Some(shape_table(types)),
        "ast-grep-forbid" => Some(crate::domain::ast_forbid::render(entry, manifest)),
        "ast-grep-files" => {
            let roots: Vec<Vec<String>> = packages.iter().map(|p| std::fs::read_dir(root.join(&p.dir).join("src")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|f| f.ends_with(".rs")).collect()).collect();
            let typed: Vec<_> = packages.iter().zip(&roots).map(|(p, root_files)| crate::domain::ast_globs::Typed { dir: &p.dir, name: &p.name, ty: p.ty.as_deref(), options: &p.options, root_files }).collect();
            Some(crate::domain::ast_globs::render(root, entry, types, &typed))
        }
        _ => None,
    }
}

fn region_span(lines: &[&str], region: &str) -> Option<(usize, usize)> {
    let begin = lines.iter().position(|l| l.contains(&format!("BEGIN generated:{region}")))?;
    let end = lines.iter().position(|l| l.contains(&format!("END generated:{region}")))?;
    (begin < end).then_some((begin, end))
}

fn drift(root: &Path, manifest: &Json, packages: &[Package], write: bool, out: &mut Vec<Finding>) -> usize {
    let regions = manifest["generated"].as_array().cloned().unwrap_or_default();
    for entry in &regions {
        let (file, region) = (entry["file"].as_str().unwrap_or(""), entry["region"].as_str().unwrap_or(""));
        let mut add = |message: String| out.push(Finding { pass: "drift", dir: file.to_string(), message });
        let Some(want) = render(root, entry, manifest, packages) else { add(format!("region {region} has no generator")); continue };
        let Ok(text) = std::fs::read_to_string(root.join(file)) else { add("the file cannot be read".into()); continue };
        let lines: Vec<&str> = text.lines().collect();
        let Some((b, e)) = region_span(&lines, region) else { add(format!("region {region} has no BEGIN/END generated:{region} marker pair")); continue };
        let have: String = lines[b + 1..e].iter().map(|l| format!("{l}\n")).collect();
        if have == want {
            continue;
        }
        if write {
            let mut next: Vec<String> = lines[..=b].iter().map(|l| l.to_string()).collect();
            next.extend(want.lines().map(str::to_string));
            next.extend(lines[e..].iter().map(|l| l.to_string()));
            let _ = std::fs::write(root.join(file), next.join("\n") + "\n");
        } else {
            add(format!("region {region} is stale; regenerate it with `wf check --layout --write`"));
        }
    }
    regions.len()
}

fn key(f: &Finding) -> String {
    format!("{}|{}|{}", f.pass, f.dir, f.message)
}

fn known_keys(doc: &Json) -> Vec<(String, String)> {
    let entries = doc["known"].as_array().into_iter().flatten();
    entries.map(|e| (format!("{}|{}|{}", e["pass"].as_str().unwrap_or(""), e["package"].as_str().unwrap_or(""), e["message"].as_str().unwrap_or("")), e["reason"].as_str().unwrap_or("").to_string())).collect()
}

/// The known file as committed at HEAD; `None` outside a git checkout or before the file was first committed.
fn committed_known(root: &Path) -> Option<Json> {
    let out = waits::output(std::process::Command::new("git").args(["show", &format!("HEAD:{KNOWN}")]).current_dir(root), std::time::Duration::from_secs(300)).ok().filter(|o| o.status.success())?;
    serde_json::from_slice(&out.stdout).ok()
}

fn default_reason(pass: &str) -> &'static str {
    match pass {
        "membership" => "not yet typed: opts in with its section H item",
        "placement" => "layout predates its type: fixed or retyped in a later H item",
        "edges" => "edge predates its type: decided in H6",
        "tests" => "no test of the kind its ring needs yet: issue 117, G1",
        "content" => "source file beside the rings predates the ring content rules: moved into a ring in a later issue 127 S2 slice",
        _ => "recorded when the known file was created",
    }
}

/// Splits the findings into the new ones and the known ones, and reports every known entry that no longer occurs, has no reason or is
/// new since HEAD: the known file only shrinks.
fn apply_known(root: &Path, found: Vec<Finding>, write_known: bool) -> (Vec<Finding>, usize) {
    let doc = read_json(&root.join(KNOWN)).unwrap_or(Json::Null);
    let known = known_keys(&doc);
    if write_known {
        let reasons: BTreeMap<&str, &str> = known.iter().map(|(k, r)| (k.as_str(), r.as_str())).collect();
        let mut entries: Vec<&Finding> = found.iter().collect();
        entries.sort_by_key(|f| key(f));
        let list: Vec<Json> = entries.iter().map(|f| json!({ "pass": f.pass, "package": f.dir, "message": f.message, "reason": reasons.get(key(f).as_str()).copied().unwrap_or_else(|| default_reason(f.pass)) })).collect();
        let note = "Findings of `wf check --layout` that exist today. The file only shrinks: an entry that no longer occurs must be removed, and an entry added since HEAD fails the check, except that the commit introducing a new kind of finding (`passes`) records what exists once. `wf check --layout --write-known` rewrites it from the current findings.";
        let mut passes: BTreeSet<String> = list.iter().filter_map(|e| e["pass"].as_str().map(str::to_string)).collect();
        passes.extend(strings(&doc["passes"]));
        let text = serde_json::to_string_pretty(&json!({ "version": 1, "note": note, "passes": passes, "known": list })).unwrap_or_default();
        let _ = std::fs::write(root.join(KNOWN), text + "\n");
        return (Vec::new(), found.len());
    }
    let keys: BTreeSet<&str> = known.iter().map(|(k, _)| k.as_str()).collect();
    let mut fresh = Vec::new();
    let mut matched = BTreeSet::new();
    for f in found {
        let k = key(&f);
        if keys.contains(k.as_str()) {
            matched.insert(k);
        } else {
            fresh.push(f);
        }
    }
    let head = committed_known(root);
    let at_head: BTreeSet<String> = head.iter().flat_map(|d| known_keys(d).into_iter().map(|(k, _)| k)).collect();
    // a kind of finding is baselined once: the commit that introduces its pass may record what exists, every later one only shrinks the list
    let established: BTreeSet<String> = head.iter().flat_map(|d| strings(&d["passes"]).into_iter().chain(known_keys(d).into_iter().filter_map(|(k, _)| k.split('|').next().map(str::to_string)))).collect();
    for (k, reason) in &known {
        let mut parts = k.splitn(3, '|');
        let (pass, dir, message) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let mut add = |m: String| fresh.push(Finding { pass: "known", dir: dir.to_string(), message: m });
        if !matched.contains(k) {
            add(format!("the known {pass} entry \"{message}\" no longer occurs; remove it from {KNOWN}"));
        } else if reason.trim().is_empty() {
            add(format!("the known {pass} entry \"{message}\" has no reason"));
        }
        if head.is_some() && !at_head.contains(k) && established.contains(pass) {
            add(format!("the known {pass} entry \"{message}\" is new since HEAD; {KNOWN} only shrinks, fix the finding instead"));
        }
    }
    (fresh, matched.len())
}

pub fn check(root: &Path, write: bool) -> Report {
    check_with(root, write, false)
}

pub fn check_with(root: &Path, write: bool, write_known: bool) -> Report {
    let Some(manifest) = read_json(&root.join(MANIFEST)) else {
        let e = format!("{MANIFEST} is missing or not JSON");
        return Report { json: json!({ "error": e }), findings: vec![e] };
    };
    let types = &manifest["types"];
    let mut packages = Vec::new();
    walk(root, root, &mut packages);
    let mut found = Vec::new();
    for p in &packages {
        match p.ty.as_deref() {
            None => found.push(Finding { pass: "membership", dir: p.dir.clone(), message: "declares no type (add [package.metadata.arch] type, or an arch key)".into() }),
            Some(t) if types.get(t).is_none() => found.push(Finding { pass: "membership", dir: p.dir.clone(), message: format!("type {t} is not in {MANIFEST}") }),
            Some(t) => {
                placement(root, p, t, &types[t], &mut found);
                layer_targets(root, p, &types[t], &mut found);
                flow_placement(root, p, &types[t], &mut found);
                ring_tests(root, p, &types[t], &mut found);
                content(root, p, &types[t], &mut found);
            }
        }
    }
    edges(&packages, types, &mut found);
    consumers(&packages, types, &mut found);
    purity(&packages, types, &mut found);
    let regions = drift(root, &manifest, &packages, write, &mut found);
    let typed: Vec<&Package> = packages.iter().filter(|p| p.ty.as_deref().is_some_and(|t| types.get(t).is_some())).collect();
    let broken: BTreeSet<&str> = found.iter().filter(|f| f.pass != "membership" && f.pass != "drift").map(|f| f.dir.as_str()).collect();
    let mut by_type: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for p in &typed {
        let slot = by_type.entry(p.ty.clone().unwrap_or_default()).or_default();
        slot.0 += 1;
        slot.1 += usize::from(!broken.contains(p.dir.as_str()));
    }
    let passing = typed.iter().filter(|p| !broken.contains(p.dir.as_str())).count();
    let mut by_pass: BTreeMap<&str, usize> = ["membership", "placement", "edges", "tests", "content", "drift", "flowPlacement", "triggers"].into_iter().map(|p| (p, 0)).collect();
    for f in &found {
        *by_pass.entry(f.pass).or_default() += 1;
    }
    let total = found.len();
    let (found, known) = apply_known(root, found, write_known);
    let list: Vec<Json> = found.iter().map(|f| json!({ "pass": f.pass, "package": f.dir, "message": f.message })).collect();
    let findings = found.iter().map(|f| format!("{}: {} ({})", f.dir, f.message, f.pass)).collect();
    let types_json: Json = by_type.iter().map(|(k, (n, ok))| (k.clone(), json!({ "packages": n, "passing": ok }))).collect::<serde_json::Map<_, _>>().into();
    let json = json!({ "mode": "report-only", "packages": packages.len(), "typed": typed.len(), "passing": passing, "unlisted": packages.len() - typed.len(), "findingsTotal": total, "known": known, "new": found.len(), "generatedRegions": regions, "byPass": by_pass, "byType": types_json, "findings": list });
    Report { json, findings }
}

/// `check --layout [--strict]`. A pass proves each package's shape and edges, not that the code inside a ring is good.
pub fn run(args: &[String]) -> Option<i32> {
    let p = wf_kit::args::parse_spec(args, &LAYOUT)?;
    let report = check_with(&wf_kit::root::repo_root(), p.flag("write"), p.flag("write-known"));
    println!("{}", report.json);
    for found in &report.findings {
        wf_kit::wf_err!("wf: layout: {found}");
    }
    Some(i32::from(p.flag("strict") && !report.findings.is_empty() || report.json.get("error").is_some()))
}
