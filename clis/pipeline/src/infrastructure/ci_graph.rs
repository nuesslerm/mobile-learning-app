//! `wf ci graph [<workflow>...] [--format json|mermaid] [--dir <path>] [--keep-inactive]`: the job graph of GitHub workflow files as GitHub draws a run, from the
//! YAML alone. A local reusable workflow (`uses: ./.github/workflows/x.yml`) is replaced by its own jobs, named `<caller> / <job>`, and the caller's `with:`
//! inputs are put into the callee's `if:` conditions: a job that is false for them (a `stages: core` run of the shared pipeline) is dropped, one that cannot be
//! decided from inputs alone (`needs.*`, `github.*`, `vars.*`) stays. The default workflows are the `ci-hosted-*.yml` entry points.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use wf_kit::args::{parse_spec, Positional, Spec};
use yaml_rust2::{Yaml, YamlLoader};

const SPEC: Spec = Spec { values: &["format", "dir"], flags: &["keep-inactive"], positional: Positional::Any, ..Spec::NONE };
const LOCAL: &str = "./.github/workflows/";
const MAX_DEPTH: usize = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tri {
    Yes,
    No,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
enum Val {
    Known(String),
    Unknown,
}

type Inputs = BTreeMap<String, Option<String>>;

fn truthy(text: &str) -> bool {
    !(text.is_empty() || text == "false" || text == "0")
}

fn known_bool(b: bool) -> Val {
    Val::Known(b.to_string())
}

struct Eval<'a> {
    tokens: Vec<String>,
    at: usize,
    inputs: &'a Inputs,
}

fn tokenize(src: &str) -> Vec<String> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '\'' {
            let mut text = String::from("'");
            i += 1;
            while i < chars.len() {
                if chars[i] == '\'' {
                    if chars.get(i + 1) == Some(&'\'') {
                        text.push('\'');
                        i += 2;
                        continue;
                    }
                    break;
                }
                text.push(chars[i]);
                i += 1;
            }
            i += 1;
            out.push(text);
        } else if ["==", "!=", "&&", "||", "<=", ">="].iter().any(|op| chars[i..].starts_with(&op.chars().collect::<Vec<_>>())) {
            out.push(chars[i..i + 2].iter().collect());
            i += 2;
        } else if "()!,<>[]".contains(c) {
            out.push(c.to_string());
            i += 1;
        } else {
            let start = i;
            while i < chars.len() && !chars[i].is_whitespace() && !"()!,<>=&|[]'".contains(chars[i]) {
                i += 1;
            }
            if i == start {
                i += 1;
            }
            out.push(chars[start..i].iter().collect());
        }
    }
    out
}

impl Eval<'_> {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.at).map(String::as_str)
    }

    fn eat(&mut self, token: &str) -> bool {
        let hit = self.peek() == Some(token);
        if hit {
            self.at += 1;
        }
        hit
    }

    fn or(&mut self) -> Val {
        let mut left = self.and();
        while self.eat("||") {
            let right = self.and();
            left = match (&left, &right) {
                (Val::Known(l), _) if truthy(l) => left,
                (Val::Known(_), _) => right,
                (Val::Unknown, Val::Known(r)) if truthy(r) => right,
                _ => Val::Unknown,
            };
        }
        left
    }

    fn and(&mut self) -> Val {
        let mut left = self.cmp();
        while self.eat("&&") {
            let right = self.cmp();
            left = match (&left, &right) {
                (Val::Known(l), _) if !truthy(l) => left,
                (Val::Known(_), _) => right,
                (Val::Unknown, Val::Known(r)) if !truthy(r) => right,
                _ => Val::Unknown,
            };
        }
        left
    }

    fn cmp(&mut self) -> Val {
        let left = self.unary();
        let equal = if self.eat("==") {
            true
        } else if self.eat("!=") {
            false
        } else {
            return left;
        };
        let right = self.unary();
        match (left, right) {
            (Val::Known(l), Val::Known(r)) => known_bool(l.eq_ignore_ascii_case(&r) == equal),
            _ => Val::Unknown,
        }
    }

    fn unary(&mut self) -> Val {
        if self.eat("!") {
            return match self.unary() {
                Val::Known(v) => known_bool(!truthy(&v)),
                Val::Unknown => Val::Unknown,
            };
        }
        self.primary()
    }

    fn skip_group(&mut self) {
        let mut depth = 1;
        while let Some(token) = self.tokens.get(self.at) {
            self.at += 1;
            match token.as_str() {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn primary(&mut self) -> Val {
        let Some(token) = self.tokens.get(self.at).cloned() else { return Val::Unknown };
        self.at += 1;
        if token == "(" {
            let inner = self.or();
            self.eat(")");
            return inner;
        }
        if let Some(text) = token.strip_prefix('\'') {
            return Val::Known(text.to_string());
        }
        if self.eat("(") {
            self.skip_group();
            return Val::Unknown;
        }
        match token.as_str() {
            "true" | "false" | "null" => Val::Known(if token == "null" { String::new() } else { token }),
            _ => match token.strip_prefix("inputs.").and_then(|name| self.inputs.get(name)) {
                Some(Some(value)) => Val::Known(value.clone()),
                _ => Val::Unknown,
            },
        }
    }
}

/// What a job's `if:` is for the caller's inputs; no `if:` is always true.
pub(crate) fn condition(expr: &str, inputs: &Inputs) -> Tri {
    let trimmed = expr.trim();
    let body = trimmed.strip_prefix("${{").and_then(|rest| rest.strip_suffix("}}")).unwrap_or(trimmed);
    let mut eval = Eval { tokens: tokenize(body), at: 0, inputs };
    match eval.or() {
        Val::Known(v) if truthy(&v) => Tri::Yes,
        Val::Known(_) => Tri::No,
        Val::Unknown => Tri::Unknown,
    }
}

fn scalar(y: &Yaml) -> Option<String> {
    match y {
        Yaml::String(s) | Yaml::Real(s) => Some(s.clone()),
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn names(y: &Yaml) -> Vec<String> {
    match y {
        Yaml::Array(items) => items.iter().filter_map(scalar).collect(),
        other => scalar(other).into_iter().collect(),
    }
}

fn literal(text: String) -> Option<String> {
    (!text.contains("${{")).then_some(text)
}

#[derive(Default)]
struct Graph {
    nodes: Vec<Value>,
    state: BTreeMap<String, Tri>,
    edges: BTreeSet<(String, String)>,
}

struct Span {
    entry: Vec<String>,
    exit: Vec<String>,
}

fn defaults_of(doc: &Yaml, given: &Inputs) -> Inputs {
    let mut inputs: Inputs = BTreeMap::new();
    if let Some(declared) = doc["on"]["workflow_call"]["inputs"].as_hash() {
        for (name, spec) in declared {
            if let Some(name) = name.as_str() {
                inputs.insert(name.to_string(), scalar(&spec["default"]).and_then(literal));
            }
        }
    }
    for (name, value) in given {
        inputs.insert(name.clone(), value.clone());
    }
    inputs
}

fn expand(dir: &Path, file: &str, prefix: &str, given: &Inputs, parent: Tri, depth: usize, graph: &mut Graph) -> Result<BTreeMap<String, Span>, String> {
    let text = std::fs::read_to_string(dir.join(file)).map_err(|e| format!("{file}: {e}"))?;
    let docs = YamlLoader::load_from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    let doc = docs.first().ok_or_else(|| format!("{file}: empty"))?;
    let inputs = defaults_of(doc, given);
    let jobs = doc["jobs"].as_hash().ok_or_else(|| format!("{file}: no jobs"))?;
    let mut spans: BTreeMap<String, Span> = BTreeMap::new();
    let mut needs: Vec<(String, Vec<String>)> = Vec::new();
    for (key, job) in jobs {
        let Some(key) = key.as_str() else { continue };
        let id = format!("{prefix}{key}");
        let own = scalar(&job["if"]).map_or(Tri::Yes, |expr| condition(&expr, &inputs));
        let state = match (parent, own) {
            (Tri::No, _) | (_, Tri::No) => Tri::No,
            (Tri::Unknown, _) | (_, Tri::Unknown) => Tri::Unknown,
            _ => Tri::Yes,
        };
        needs.push((key.to_string(), names(&job["needs"])));
        let local = job["uses"].as_str().and_then(|u| u.strip_prefix(LOCAL)).filter(|_| depth < MAX_DEPTH);
        let inner = match local {
            Some(callee) => {
                let with: Inputs = job["with"].as_hash().map(|h| h.iter().filter_map(|(k, v)| Some((k.as_str()?.to_string(), scalar(v).and_then(literal)))).collect()).unwrap_or_default();
                let inner = expand(dir, callee, &format!("{id} / "), &with, state, depth + 1, graph)?;
                (!inner.is_empty()).then_some(inner)
            }
            None => None,
        };
        let span = match inner {
            Some(inner) => Span { entry: roots_of(&inner, graph), exit: leaves_of(&inner, graph) },
            None => {
                let steps = job["steps"].as_vec().map_or(0, Vec::len);
                graph.nodes.push(json!({
                    "id": id,
                    "name": scalar(&job["name"]).unwrap_or_else(|| key.to_string()),
                    "workflow": file,
                    "steps": steps,
                    "matrix": !job["strategy"]["matrix"].is_badvalue(),
                    "reusable": job["uses"].as_str(),
                    "runs_on": scalar(&job["runs-on"]),
                }));
                graph.state.insert(id.clone(), state);
                Span { entry: vec![id.clone()], exit: vec![id] }
            }
        };
        spans.insert(key.to_string(), span);
    }
    for (key, wanted) in needs {
        for dep in wanted {
            let (Some(from), Some(to)) = (spans.get(&dep), spans.get(&key)) else { continue };
            for a in &from.exit {
                for b in &to.entry {
                    graph.edges.insert((a.clone(), b.clone()));
                }
            }
        }
    }
    Ok(spans)
}

fn nodes_in(spans: &BTreeMap<String, Span>) -> BTreeSet<String> {
    spans.values().flat_map(|s| s.entry.iter().chain(s.exit.iter()).cloned()).collect()
}

fn roots_of(spans: &BTreeMap<String, Span>, graph: &Graph) -> Vec<String> {
    let inside = nodes_in(spans);
    inside.into_iter().filter(|n| !graph.edges.iter().any(|(_, to)| to == n)).collect()
}

fn leaves_of(spans: &BTreeMap<String, Span>, graph: &Graph) -> Vec<String> {
    let inside = nodes_in(spans);
    inside.into_iter().filter(|n| !graph.edges.iter().any(|(from, _)| from == n)).collect()
}

/// Drops the jobs that are false for their inputs, joining each dropped job's dependencies to its dependents.
fn prune(graph: &mut Graph) {
    let dropped: Vec<String> = graph.state.iter().filter(|(_, s)| **s == Tri::No).map(|(id, _)| id.clone()).collect();
    for id in &dropped {
        let before: Vec<String> = graph.edges.iter().filter(|(_, to)| to == id).map(|(from, _)| from.clone()).collect();
        let after: Vec<String> = graph.edges.iter().filter(|(from, _)| from == id).map(|(_, to)| to.clone()).collect();
        graph.edges.retain(|(from, to)| from != id && to != id);
        for a in &before {
            for b in &after {
                graph.edges.insert((a.clone(), b.clone()));
            }
        }
    }
    graph.nodes.retain(|n| !dropped.iter().any(|d| n["id"] == d.as_str()));
}

fn levels(graph: &Graph) -> BTreeMap<String, usize> {
    let ids: Vec<String> = graph.nodes.iter().filter_map(|n| n["id"].as_str().map(str::to_string)).collect();
    let mut level: BTreeMap<String, usize> = ids.iter().map(|i| (i.clone(), 0)).collect();
    for _ in 0..ids.len() {
        let mut moved = false;
        for (from, to) in &graph.edges {
            let next = level.get(from).copied().unwrap_or(0) + 1;
            if let Some(l) = level.get_mut(to) {
                if *l < next {
                    *l = next;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    level
}

fn metrics(graph: &Graph) -> Value {
    let level = levels(graph);
    let depth = level.values().copied().max().map_or(0, |m| m + 1);
    let mut width: BTreeMap<usize, usize> = BTreeMap::new();
    for l in level.values() {
        *width.entry(*l).or_default() += 1;
    }
    let mut path: Vec<String> = Vec::new();
    let mut at = level.iter().max_by_key(|(id, l)| (**l, std::cmp::Reverse((*id).clone()))).map(|(id, _)| id.clone());
    while let Some(current) = at {
        at = graph.edges.iter().filter(|(_, to)| *to == current).map(|(from, _)| from.clone()).max_by_key(|f| level.get(f).copied().unwrap_or(0));
        path.push(current);
    }
    path.reverse();
    let steps: u64 = graph.nodes.iter().filter_map(|n| n["steps"].as_u64()).sum();
    let matrices = graph.nodes.iter().filter(|n| n["matrix"] == true).count();
    json!({"jobs": graph.nodes.len(), "steps": steps, "matrix_jobs": matrices, "edges": graph.edges.len(), "depth": depth, "max_width": width.values().copied().max().unwrap_or(0), "critical_path": path})
}

fn graph_of(dir: &Path, file: &str, keep_inactive: bool) -> Result<Value, String> {
    let mut graph = Graph::default();
    expand(dir, file, "", &Inputs::new(), Tri::Yes, 0, &mut graph)?;
    if !keep_inactive {
        prune(&mut graph);
    }
    let nodes: Vec<Value> = graph
        .nodes
        .iter()
        .cloned()
        .map(|mut n| {
            let id = n["id"].as_str().unwrap_or_default().to_string();
            n["active"] = json!(match graph.state.get(&id) {
                Some(Tri::No) => "no",
                Some(Tri::Unknown) => "unknown",
                _ => "yes",
            });
            n
        })
        .collect();
    let edges: Vec<Value> = graph.edges.iter().map(|(a, b)| json!([a, b])).collect();
    let summary = metrics(&graph);
    Ok(json!({"workflow": file, "nodes": nodes, "edges": edges, "metrics": summary}))
}

fn mermaid_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

fn mermaid(graph: &Value) -> String {
    let mut out = String::from("flowchart LR\n");
    for node in graph["nodes"].as_array().into_iter().flatten() {
        let id = node["id"].as_str().unwrap_or_default();
        let badge = if node["matrix"] == true { " ×matrix" } else { "" };
        out.push_str(&format!("  {}[\"{}{}\"]\n", mermaid_id(id), id.replace('"', "'"), badge));
    }
    for edge in graph["edges"].as_array().into_iter().flatten() {
        out.push_str(&format!("  {} --> {}\n", mermaid_id(edge[0].as_str().unwrap_or_default()), mermaid_id(edge[1].as_str().unwrap_or_default())));
    }
    out
}

fn default_workflows(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("ci-hosted-") && name.ends_with(".yml"))
        .collect();
    found.sort();
    found
}

fn graph(rest: &[String]) -> Option<i32> {
    let parsed = parse_spec(rest, &SPEC)?;
    let dir = parsed.val("dir").map_or_else(|| wf_kit::root::repo_root().join(".github/workflows"), std::path::PathBuf::from);
    let files = if parsed.positional.is_empty() { default_workflows(&dir) } else { parsed.positional.clone() };
    let format = parsed.val("format").unwrap_or("json");
    if !matches!(format, "json" | "mermaid") {
        println!("{}", json!({"ok": false, "error": "--format is json or mermaid", "next": "wf ci graph --format mermaid"}));
        return Some(0);
    }
    let mut graphs = Vec::new();
    for file in &files {
        match graph_of(&dir, file, parsed.flag("keep-inactive")) {
            Ok(g) => graphs.push(g),
            Err(why) => {
                println!("{}", json!({"ok": false, "error": why, "next": "wf ci graph --dir .github/workflows <file>.yml"}));
                return Some(1);
            }
        }
    }
    if format == "mermaid" {
        for g in &graphs {
            println!("%% {}\n{}", g["workflow"].as_str().unwrap_or_default(), mermaid(g));
        }
    } else {
        println!("{}", json!({"ok": true, "graphs": graphs}));
    }
    Some(0)
}

/// `wf ci graph`.
pub fn run(verb: &str, rest: &[String]) -> Option<i32> {
    (verb == "graph").then(|| graph(rest)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(pairs: &[(&str, &str)]) -> Inputs {
        pairs.iter().map(|(k, v)| (k.to_string(), Some(v.to_string()))).collect()
    }

    #[test]
    fn a_stage_condition_is_decided_by_the_callers_inputs_and_other_terms_stay_unknown() {
        // Given a stage-gated condition that also reads run state
        let gate = "${{ (needs.plan.outputs.x != '0') && (inputs.stages == 'all' || inputs.stages == 'core') }}";

        // When it is evaluated for three callers
        let core = condition(gate, &inputs(&[("stages", "core")]));
        let deploy = condition(gate, &inputs(&[("stages", "deploy")]));
        let open = condition(gate, &Inputs::new());

        // Then the matching stage cannot be decided, the other is dropped, and unknown inputs stay unknown
        assert_eq!((core, deploy, open), (Tri::Unknown, Tri::No, Tri::Unknown));
    }

    #[test]
    fn a_function_call_is_unknown_and_a_negation_of_a_known_value_flips_it() {
        // Given conditions with a call and a negation
        // When they are evaluated
        // Then the call is unknown and the negation flips
        assert_eq!(condition("!cancelled() && inputs.ship", &inputs(&[("ship", "false")])), Tri::No);
        assert_eq!(condition("!inputs.ship", &inputs(&[("ship", "false")])), Tri::Yes);
        assert_eq!(condition("contains(fromJSON('[1]'), x)", &Inputs::new()), Tri::Unknown);
    }
}
