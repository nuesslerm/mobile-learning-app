//! `wf ci graph [<workflow>...] [--format json|mermaid|html] [--dir <path>] [--keep-inactive]`: the job graph of GitHub workflow files as GitHub draws a run, from the
//! YAML alone. A local reusable workflow (`uses: ./.github/workflows/x.yml`) is replaced by its own jobs, named `<caller> / <job>`, and the caller's `with:`
//! inputs are put into the callee's `if:` conditions: a job that is false for them (a `stages: core` run of the shared pipeline) is dropped, one that cannot be
//! decided from inputs alone (`needs.*`, `github.*`, `vars.*`) stays. The default workflows are the `ci-hosted-*.yml` entry points.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use wf_kit::args::{parse_spec, Positional, Spec};
use yaml_rust2::{Yaml, YamlLoader};

const SPEC: Spec = Spec { values: &["format", "dir", "costs", "cap", "setup"], flags: &["keep-inactive", "diff", "merge", "simulate", "cold"], positional: Positional::Any, ..Spec::NONE };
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
    let level = levels(&graph);
    let nodes: Vec<Value> = graph
        .nodes
        .iter()
        .cloned()
        .map(|mut n| {
            let id = n["id"].as_str().unwrap_or_default().to_string();
            n["level"] = json!(level.get(&id).copied().unwrap_or(0));
            n["entry"] = json!(file);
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


const PAGE: &str = "<!doctype html><meta charset=utf-8><title>wf ci graph</title><style>body{background:#0d1117;color:#e6edf3;font:13px system-ui,sans-serif;margin:24px}h2{font-weight:600}svg{background:#010409;border:1px solid #30363d;border-radius:6px}.n rect{fill:#161b22;stroke:#30363d}.n.m rect{stroke:#8b949e;stroke-dasharray:4 2}.n.c rect{stroke:#f0883e;stroke-width:2}.n.u{opacity:.6}.n text{fill:#e6edf3;font-size:11px}.n .s{fill:#8b949e}.e{fill:none;stroke:#484f58;stroke-width:1.2}.e.c{stroke:#f0883e;stroke-width:2}small{color:#8b949e}</style>";
const COL: usize = 250;
const ROW: usize = 46;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn svg(graph: &Value) -> String {
    let nodes = graph["nodes"].as_array().cloned().unwrap_or_default();
    let critical: Vec<&str> = graph["metrics"]["critical_path"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut row_of: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut per_level: BTreeMap<usize, usize> = BTreeMap::new();
    for n in &nodes {
        let level = n["level"].as_u64().unwrap_or(0) as usize;
        let slot = per_level.entry(level).or_default();
        row_of.insert(n["id"].as_str().unwrap_or_default().to_string(), (level, *slot));
        *slot += 1;
    }
    let width = (per_level.len() * COL + 40).max(300);
    let height = per_level.values().copied().max().unwrap_or(1) * ROW + 40;
    let at = |id: &str| row_of.get(id).map(|(l, r)| (20 + l * COL, 20 + r * ROW));
    let mut out = format!("<svg width=\"{width}\" height=\"{height}\">");
    for e in graph["edges"].as_array().into_iter().flatten() {
        let (a, b) = (e[0].as_str().unwrap_or_default(), e[1].as_str().unwrap_or_default());
        if let (Some((x1, y1)), Some((x2, y2))) = (at(a), at(b)) {
            let on = critical.windows(2).any(|w| w[0] == a && w[1] == b);
            let (sx, sy, ex, ey) = (x1 + COL - 50, y1 + 16, x2, y2 + 16);
            out.push_str(&format!("<path class=\"e{}\" d=\"M{sx},{sy} C{},{sy} {},{ey} {ex},{ey}\"/>", if on { " c" } else { "" }, sx + 30, ex - 30));
        }
    }
    for n in &nodes {
        let id = n["id"].as_str().unwrap_or_default();
        let Some((x, y)) = at(id) else { continue };
        let class = format!("n{}{}{}", if n["matrix"] == true { " m" } else { "" }, if critical.contains(&id) { " c" } else { "" }, if n["active"] == "unknown" { " u" } else { "" });
        let steps = n["steps"].as_u64().unwrap_or(0);
        out.push_str(&format!(
            "<g class=\"{class}\"><rect x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"32\" rx=\"6\"/><text x=\"{}\" y=\"{}\">{}</text><text class=\"s\" x=\"{}\" y=\"{}\">{steps} steps{}</text></g>",
            COL - 50,
            x + 8,
            y + 13,
            escape(&id.chars().take(34).collect::<String>()),
            x + 8,
            y + 26,
            if n["matrix"] == true { " · matrix" } else { "" }
        ));
    }
    out.push_str("</svg>");
    out
}

fn html(graphs: &[Value]) -> String {
    let mut out = String::from(PAGE);
    for g in graphs {
        let m = &g["metrics"];
        out.push_str(&format!(
            "<h2>{} <small>{} jobs · {} steps · {} matrix · depth {} · width {}</small></h2>{}",
            escape(g["workflow"].as_str().unwrap_or_default()),
            m["jobs"],
            m["steps"],
            m["matrix_jobs"],
            m["depth"],
            m["max_width"],
            svg(g)
        ));
    }
    out
}

const TOTALS: [&str; 6] = ["jobs", "steps", "matrix_jobs", "edges", "depth", "max_width"];

fn read_graphs(path: &str) -> Result<Vec<Value>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let json: Value = serde_json::from_str(text.lines().last().unwrap_or_default()).or_else(|_| serde_json::from_str(&text)).map_err(|e| format!("{path}: {e}"))?;
    json["graphs"].as_array().cloned().ok_or_else(|| format!("{path}: no graphs (a `wf ci graph` output)"))
}

fn totals(graphs: &[Value]) -> Value {
    let mut out = serde_json::Map::new();
    for key in TOTALS {
        let values = graphs.iter().filter_map(|g| g["metrics"][key].as_i64());
        let value = if matches!(key, "depth" | "max_width") { values.max().unwrap_or(0) } else { values.sum() };
        out.insert(key.to_string(), json!(value));
    }
    Value::Object(out)
}

fn delta(before: &Value, after: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for key in TOTALS {
        out.insert(key.to_string(), json!(after[key].as_i64().unwrap_or(0) - before[key].as_i64().unwrap_or(0)));
    }
    Value::Object(out)
}

/// The metrics of two `wf ci graph` outputs side by side: summed over the workflows (depth and width: the largest) and per workflow.
pub(crate) fn compare(before: &[Value], after: &[Value]) -> Value {
    let named = |graphs: &[Value], name: &str| graphs.iter().find(|g| g["workflow"] == name).map(|g| g["metrics"].clone());
    let mut names: Vec<String> = before.iter().chain(after.iter()).filter_map(|g| g["workflow"].as_str().map(str::to_string)).collect();
    names.sort();
    names.dedup();
    let rows: Vec<Value> = names.iter().map(|n| json!({"workflow": n, "before": named(before, n), "after": named(after, n)})).collect();
    let (b, a) = (totals(before), totals(after));
    json!({"ok": true, "before": b, "after": a, "delta": delta(&b, &a), "workflows": rows})
}

const RUNNER_CAP: usize = 20;

fn workflow_key(file: &str) -> String {
    file.trim_start_matches("ci-hosted-").trim_end_matches(".yml").replace('-', "_")
}

fn last_segment(id: &str) -> &str {
    id.rsplit(" / ").next().unwrap_or(id)
}

/// The graphs as one union: the workflows side by side, their jobs prefixed `<workflow>: `.
pub(crate) fn merge(graphs: &[Value]) -> Value {
    let mut nodes: BTreeMap<String, Value> = BTreeMap::new();
    let mut edges: BTreeSet<(String, String)> = BTreeSet::new();
    for g in graphs {
        let file = g["workflow"].as_str().unwrap_or_default();
        let name_of = |id: &str| format!("{}: {id}", workflow_key(file));
        for n in g["nodes"].as_array().into_iter().flatten() {
            let id = name_of(n["id"].as_str().unwrap_or_default());
            let mut node = n.clone();
            node["orig"] = n["id"].clone();
            node["id"] = json!(id);
            node["workflows"] = json!([n["entry"].clone()]);
            nodes.insert(id, node);
        }
        for e in g["edges"].as_array().into_iter().flatten() {
            edges.insert((name_of(e[0].as_str().unwrap_or_default()), name_of(e[1].as_str().unwrap_or_default())));
        }
    }
    let mut graph = Graph { nodes: nodes.into_values().collect(), state: BTreeMap::new(), edges };
    let level = levels(&graph);
    for n in &mut graph.nodes {
        n["level"] = json!(level.get(n["id"].as_str().unwrap_or_default()).copied().unwrap_or(0));
    }
    let summary = metrics(&graph);
    json!({"workflow": "all six, side by side", "nodes": graph.nodes, "edges": graph.edges.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(), "metrics": summary})
}

/// The cost of a node: the seconds and shard count the table holds for the job of its workflow .
fn cost_of(table: &Value, node: &Value, field: &str) -> Option<(f64, usize)> {
    let id = node["orig"].as_str().or_else(|| node["id"].as_str()).unwrap_or_default();
    let name = node["name"].as_str().unwrap_or_default();
    let tail: Vec<&str> = id.rsplit(" / ").take(2).collect();
    let joined = if tail.len() == 2 { format!("{} / {}", tail[1], tail[0]) } else { id.to_string() };
    let mut keys = vec![name.to_string(), last_segment(id).to_string(), joined, id.trim_start_matches("run / ").to_string()];
    keys.retain(|k| !k.contains("${{"));
    let first = id.trim_start_matches("run / ").split(" / ").next().unwrap_or_default().to_string();
    let mut best: Option<(f64, usize)> = None;
    let files: Vec<&str> = match node["workflows"].as_array() {
        Some(list) => list.iter().filter_map(Value::as_str).collect(),
        None => node["entry"].as_str().into_iter().collect(),
    };
    for file in files {
        let jobs = &table["workflows"][workflow_key(file)];
        let hit = keys.iter().find_map(|k| jobs[k.as_str()].as_object()).or_else(|| jobs.as_object().and_then(|all| all.iter().find(|(k, _)| k.starts_with(&format!("{first} / "))).and_then(|(_, v)| v.as_object())));
        if let Some(hit) = hit {
            let seconds = hit[field].as_f64().unwrap_or(0.0);
            let shards = hit["shards"].as_u64().unwrap_or(1).max(1) as usize;
            if best.map_or(true, |(s, _)| seconds > s) {
                best = Some((seconds, shards));
            }
        }
    }
    best
}

/// What the graph costs and how long it takes: a list schedule of the jobs under the runner cap, longest remaining chain first.
pub(crate) fn simulate(graph: &Value, table: &Value, cap: usize, field: &str) -> Value {
    let nodes = graph["nodes"].as_array().cloned().unwrap_or_default();
    let default = table["default_s"].as_f64().unwrap_or(60.0);
    let mut uncosted: Vec<String> = Vec::new();
    let mut cost: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    for n in &nodes {
        let id = n["id"].as_str().unwrap_or_default().to_string();
        let (seconds, shards) = cost_of(table, n, field).unwrap_or_else(|| {
            uncosted.push(id.clone());
            (default, 1)
        });
        cost.insert(id, (seconds, shards.min(cap).max(1)));
    }
    let mut deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut after: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in graph["edges"].as_array().into_iter().flatten() {
        let (a, b) = (e[0].as_str().unwrap_or_default().to_string(), e[1].as_str().unwrap_or_default().to_string());
        deps.entry(b.clone()).or_default().push(a.clone());
        after.entry(a).or_default().push(b);
    }
    let mut tail: BTreeMap<String, f64> = BTreeMap::new();
    fn remaining(id: &str, cost: &BTreeMap<String, (f64, usize)>, after: &BTreeMap<String, Vec<String>>, memo: &mut BTreeMap<String, f64>) -> f64 {
        if let Some(v) = memo.get(id) {
            return *v;
        }
        let next = after.get(id).into_iter().flatten().map(|n| remaining(n, cost, after, memo)).fold(0.0, f64::max);
        let total = cost.get(id).map_or(0.0, |c| c.0) + next;
        memo.insert(id.to_string(), total);
        total
    }
    for id in cost.keys() {
        remaining(id, &cost, &after, &mut tail);
    }
    let critical = tail.values().copied().fold(0.0, f64::max);
    let mut finished: BTreeMap<String, f64> = BTreeMap::new();
    let mut running: Vec<(f64, String, usize)> = Vec::new();
    let mut waiting: BTreeSet<String> = cost.keys().cloned().collect();
    let (mut now, mut busy, mut peak, mut runner_s) = (0.0_f64, 0usize, 0usize, 0.0_f64);
    while !waiting.is_empty() || !running.is_empty() {
        let mut ready: Vec<String> = waiting.iter().filter(|id| deps.get(*id).map_or(true, |d| d.iter().all(|x| finished.contains_key(x)))).cloned().collect();
        ready.sort_by(|a, b| tail[b].partial_cmp(&tail[a]).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(b)));
        for id in ready {
            let (seconds, shards) = cost[&id];
            if busy + shards <= cap || busy == 0 {
                waiting.remove(&id);
                busy += shards;
                peak = peak.max(busy);
                runner_s += seconds * shards as f64;
                running.push((now + seconds, id, shards));
            }
        }
        running.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let Some((end, id, shards)) = running.pop() else { break };
        now = end;
        busy -= shards;
        finished.insert(id, end);
    }
    json!({"makespan_s": now.round(), "critical_path_s": critical.round(), "runner_s": runner_s.round(), "peak_concurrency": peak, "cap": cap, "uncosted": uncosted})
}

/// What the layout function would make of the graph: jobs and simulated run time before and after, with `setup_s` seconds of runner setup per job.
fn layout_of(graph: &Value, table: &Value, cap: usize, field: &str, setup_s: f64) -> Value {
    let nodes = graph["nodes"].as_array().cloned().unwrap_or_default();
    let index: BTreeMap<&str, usize> = nodes.iter().enumerate().filter_map(|(i, n)| Some((n["id"].as_str()?, i))).collect();
    let mut jobs: Vec<super::ci_layout::Job> = nodes
        .iter()
        .map(|n| {
            let id = n["id"].as_str().unwrap_or_default().to_string();
            let (seconds, shards) = cost_of(table, n, field).unwrap_or((0.0, 1));
            super::ci_layout::Job { members: vec![id.clone()], id, work_s: (seconds - setup_s).max(0.0), shards: shards.min(cap).max(1), splittable: shards > 1, deps: Vec::new() }
        })
        .collect();
    for e in graph["edges"].as_array().into_iter().flatten() {
        if let (Some(a), Some(b)) = (e[0].as_str().and_then(|x| index.get(x)), e[1].as_str().and_then(|x| index.get(x))) {
            jobs[*b].deps.push(*a);
        }
    }
    let laid = super::ci_layout::layout(&jobs, setup_s, cap);
    json!({"setup_s": setup_s, "jobs_before": jobs.len(), "jobs_after": laid.len(), "makespan_before_s": super::ci_layout::makespan(&jobs, setup_s, cap).round(), "makespan_after_s": super::ci_layout::makespan(&laid, setup_s, cap).round()})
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
    if parsed.flag("diff") {
        let [before, after] = parsed.positional.as_slice() else {
            println!("{}", json!({"ok": false, "error": "--diff takes two files", "next": "wf ci graph --diff before.json after.json"}));
            return Some(1);
        };
        return Some(match (read_graphs(before), read_graphs(after)) {
            (Ok(b), Ok(a)) => {
                println!("{}", compare(&b, &a));
                0
            }
            (Err(why), _) | (_, Err(why)) => {
                println!("{}", json!({"ok": false, "error": why, "next": "wf ci graph > before.json"}));
                1
            }
        });
    }
    let dir = parsed.val("dir").map_or_else(|| wf_kit::root::repo_root().join(".github/workflows"), std::path::PathBuf::from);
    let files = if parsed.positional.is_empty() { default_workflows(&dir) } else { parsed.positional.clone() };
    let format = parsed.val("format").unwrap_or("json");
    if !matches!(format, "json" | "mermaid" | "html") {
        println!("{}", json!({"ok": false, "error": "--format is json, mermaid or html", "next": "wf ci graph --format html"}));
        return Some(0);
    }
    let mut graphs: Vec<Value> = Vec::new();
    for file in &files {
        match graph_of(&dir, file, parsed.flag("keep-inactive")) {
            Ok(g) => graphs.push(g),
            Err(why) => {
                println!("{}", json!({"ok": false, "error": why, "next": "wf ci graph --dir .github/workflows <file>.yml"}));
                return Some(1);
            }
        }
    }
    if parsed.flag("merge") {
        graphs = vec![merge(&graphs)];
    }
    if parsed.flag("simulate") {
        let table: Value = match parsed.val("costs") {
            Some(path) => std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null),
            None => match super::ci_graph_costs::from_db() {
                Ok(table) => table,
                Err(e) => {
                    println!("{}", json!({"ok": false, "error": format!("the job costs come from the CI database: {e}"), "next": "wf ci graph --simulate --costs <file>"}));
                    return Some(1);
                }
            },
        };
        let cap = parsed.val("cap").and_then(|c| c.parse().ok()).unwrap_or(RUNNER_CAP);
        for g in &mut graphs {
            let field = if parsed.flag("cold") { "cold_s" } else { "expected_s" };
            let result = simulate(g, &table, cap, field);
            g["metrics"]["simulation"] = result;
            let setup_s = parsed.val("setup").and_then(|v| v.parse().ok()).unwrap_or(30.0);
            g["metrics"]["layout"] = layout_of(g, &table, cap, field, setup_s);
        }
    }
    if format == "html" {
        println!("{}", html(&graphs));
    } else if format == "mermaid" {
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
