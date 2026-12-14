//! The inliner of the CI graph compiler: a caller workflow (`trigger`, then one job that `uses:` a shared pipeline) becomes one workflow of its own.
//! The callee's jobs are carried over as they are, with the caller's `with:` values put in for `inputs.*`, its top-level `permissions` and `env` as
//! the workflow's, and the caller job's `needs:` and `if:` put in front of each of them, so a run is the same set of jobs as the reusable call drew.
//! Every job is kept, a job whose `if:` is false for the inputs stays and is skipped as it was, so nothing about a run changes but the nesting.

use serde_json::{json, Map, Value};
use super::ci_graph::{condition, Tri};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use yaml_rust2::{Yaml, YamlLoader};

fn to_value(y: &Yaml) -> Value {
    match y {
        Yaml::Integer(i) => json!(i),
        Yaml::Boolean(b) => json!(b),
        Yaml::Real(r) => Value::String(r.clone()),
        Yaml::String(s) => Value::String(s.clone()),
        Yaml::Array(items) => Value::Array(items.iter().map(to_value).collect()),
        Yaml::Hash(h) => Value::Object(h.iter().filter_map(|(k, v)| Some((k.as_str().map(str::to_string).or_else(|| scalar_text(k))?, to_value(v)))).collect()),
        _ => Value::Null,
    }
}

fn scalar_text(y: &Yaml) -> Option<String> {
    match y {
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Boolean(b) => Some(b.to_string()),
        Yaml::Real(r) => Some(r.clone()),
        _ => None,
    }
}

fn load(root: &Path, rel: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    let docs = YamlLoader::load_from_str(&text).map_err(|e| format!("{rel}: {e}"))?;
    docs.first().map(to_value).ok_or_else(|| format!("{rel}: empty"))
}

/// What an inlined call left for a later call: the ids of its jobs, the condition they run on, and what they waited for.
struct Carried {
    ids: Vec<String>,
    ran: Option<String>,
    waited: Vec<String>,
}

/// An input as the expression that stands for it.
fn literal(v: &Value) -> String {
    match v {
        Value::String(s) => format!("'{}'", s.replace('\'', "''")),
        Value::Null => "''".to_string(),
        other => other.to_string(),
    }
}

/// `inputs.<name>` in `text` replaced by the input's literal.
fn substitute(text: &str, inputs: &BTreeMap<String, String>) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("inputs.") {
        let (before, after) = rest.split_at(at);
        let boundary = before.chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '.'));
        out.push_str(before);
        let name: String = after["inputs.".len()..].chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
        if boundary && !name.is_empty() {
            let value = inputs.get(&name).ok_or_else(|| format!("`inputs.{name}` is no input of the pipeline"))?;
            out.push_str(value);
            rest = &after["inputs.".len() + name.len()..];
        } else {
            out.push_str("inputs.");
            rest = &after["inputs.".len()..];
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// `fromJSON('<literal>').a.b` read at generation time: the value of the property (`null` when the object has none), as an expression. A
/// `fromJSON` of a literal that no property is read from stays, so a `runs-on` still takes its JSON.
fn fold_json(text: &str) -> String {
    const OPEN: &str = "fromJSON('";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(OPEN) {
        let start = at + OPEN.len();
        let mut end = None;
        let bytes = rest.as_bytes();
        let mut i = start;
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                end = Some(i);
                break;
            }
            i += 1;
        }
        let Some(end) = end.filter(|e| rest[*e..].starts_with("')")) else { break };
        let after = &rest[end + 2..];
        let path: String = after.chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-')).collect();
        let parsed: Option<Value> = serde_json::from_str(&rest[start..end].replace("''", "'")).ok();
        match (parsed, path.starts_with('.')) {
            (Some(mut value), true) => {
                for key in path.split('.').skip(1) {
                    value = value.get(key).cloned().unwrap_or(Value::Null);
                }
                out.push_str(&rest[..at]);
                out.push_str(&match &value {
                    Value::Object(_) | Value::Array(_) => format!("fromJSON('{}')", value.to_string().replace('\'', "''")),
                    Value::Null => "null".to_string(),
                    other => literal(other),
                });
                rest = &after[path.len()..];
            }
            _ => {
                out.push_str(&rest[..end + 2]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The expressions of a string: all of it when `bare` (an `if:`), else what stands between `${{` and `}}`.
fn put_inputs(text: &str, bare: bool, inputs: &BTreeMap<String, String>) -> Result<String, String> {
    if bare {
        return substitute(text, inputs).map(|t| fold_json(&t));
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find("${{") {
        let Some(close) = rest[open..].find("}}") else { break };
        out.push_str(&rest[..open + 3]);
        out.push_str(&fold_json(&substitute(&rest[open + 3..open + close], inputs)?));
        rest = &rest[open + close..];
    }
    out.push_str(rest);
    Ok(out)
}

fn walk(v: &Value, key: &str, inputs: &BTreeMap<String, String>) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) => Value::String(put_inputs(s, key == "if", inputs)?),
        Value::Array(a) => Value::Array(a.iter().map(|x| walk(x, key, inputs)).collect::<Result<_, _>>()?),
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| Ok((k.clone(), walk(x, k, inputs)?))).collect::<Result<Map<_, _>, String>>()?),
        other => other.clone(),
    })
}

fn bare(expr: &str) -> String {
    let t = expr.trim();
    t.strip_prefix("${{").and_then(|x| x.strip_suffix("}}")).map_or(t, str::trim).to_string()
}

fn names(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

/// The caller workflow of `caller` (relative to `root`) as one workflow: its jobs but the call, then the called pipeline's jobs.
pub fn inline(root: &Path, caller: &str) -> Result<Value, String> {
    let caller_doc = load(root, caller)?;
    let jobs = caller_doc["jobs"].as_object().ok_or_else(|| format!("{caller}: no jobs"))?;
    let calls: Vec<(&String, &Value)> = jobs.iter().filter(|(_, j)| j["uses"].is_string()).collect();
    if calls.is_empty() {
        return Err(format!("{caller}: needs a job that `uses:` a pipeline"));
    }
    let mut out: Map<String, Value> = Map::new();
    for (id, job) in jobs.iter().filter(|(id, _)| !calls.iter().any(|(c, _)| c == id)) {
        out.insert(id.clone(), job.clone());
    }
    // Per call: the ids of the jobs it became and the condition that runs them, for a later call that needs it
    let mut carried: BTreeMap<String, Carried> = BTreeMap::new();
    for (call_id, call) in &calls {
    let callee_path = call["uses"].as_str().and_then(|u| u.strip_prefix("./")).ok_or_else(|| format!("{caller}: `{call_id}` must use a local workflow"))?;
    let callee = load(root, callee_path)?;
    let mut inputs: BTreeMap<String, String> = BTreeMap::new();
    for (name, spec) in callee["on"]["workflow_call"]["inputs"].as_object().into_iter().flatten() {
        inputs.insert(name.clone(), literal(&spec["default"]));
    }
    for (name, value) in call["with"].as_object().into_iter().flatten() {
        match value.as_str().filter(|s| s.contains("${{")) {
            Some(text) => {
                let expr = bare(text);
                if text.trim().matches("${{").count() != 1 || expr.contains("}}") || expr.contains("needs.") {
                    return Err(format!("{caller}: `with.{name}` of `{call_id}` must be one expression that reads no job output, or a literal"));
                }
                inputs.insert(name.clone(), format!("({expr})"));
            }
            None => {
                inputs.insert(name.clone(), literal(value));
            }
        }
    }
    for other in jobs.iter().filter(|(id, j)| !j["uses"].is_string() && id != call_id).map(|(_, j)| j) {
        if names(&other["needs"]).contains(call_id) {
            return Err(format!("{caller}: a job needs `{call_id}`; its outputs and result are not carried over"));
        }
    }
    let call_name = call["name"].as_str().unwrap_or(call_id);
    let mut call_needs: Vec<String> = Vec::new();
    for need in names(&call["needs"]) {
        match carried.get(need.as_str()) {
            Some(c) => call_needs.extend(c.ids.iter().chain(&c.waited).cloned()),
            None => call_needs.push(need),
        }
    }
    let mut call_if = call["if"].as_str().map(bare);
    // `needs.<call>.result != 'skipped'` of an earlier call: that call ran when its own condition held
    for (earlier, Carried { ran, .. }) in &carried {
        if let Some(text) = &call_if {
            let skipped = format!("needs.{earlier}.result != 'skipped'");
            let replaced = text.replace(&skipped, &format!("({})", ran.clone().unwrap_or_else(|| "true".into())));
            if replaced.contains(&format!("needs.{earlier}.")) {
                return Err(format!("{caller}: `{call_id}` reads `needs.{earlier}` beyond `.result != 'skipped'`"));
            }
            call_if = Some(replaced);
        }
    }
    let mut emitted: Vec<String> = Vec::new();
    let callee_jobs = callee["jobs"].as_object().ok_or_else(|| format!("{callee_path}: no jobs"))?;
    // What a called workflow's top-level `env` and `permissions` were for its jobs only: each carries them, the caller's jobs do not
    let callee_env = callee.get("env").map(|e| walk(e, "", &inputs)).transpose()?.and_then(|e| e.as_object().cloned());
    let callee_permissions = callee.get("permissions").map(|p| walk(p, "", &inputs)).transpose()?;
    let callee_concurrency = callee.get("concurrency").map(|c| walk(c, "", &inputs)).transpose()?;
    for (id, job) in callee_jobs {
        if out.contains_key(id) {
            return Err(format!("{callee_path}: job `{id}` is also a job of {caller}"));
        }
        let mut body = walk(job, "", &inputs)?;
        let m = body.as_object_mut().ok_or_else(|| format!("{callee_path}: job `{id}` is no mapping"))?;
        let name = m.get("name").and_then(Value::as_str).unwrap_or(id).to_string();
        let needs: Vec<String> = call_needs.iter().cloned().chain(names(&m.get("needs").cloned().unwrap_or(Value::Null))).fold(Vec::new(), |mut all, n| {
            if !all.contains(&n) {
                all.push(n);
            }
            all
        });
        let own = m.get("if").and_then(Value::as_str).map(bare);
        let condition = match (&call_if, own) {
            (Some(c), Some(o)) => Some(format!("{c} && ({o})")),
            (Some(c), None) => Some(c.clone()),
            (None, o) => o,
        };
        let mut renamed = Map::new();
        for (k, v) in std::mem::take(m) {
            match k.as_str() {
                "name" => {
                    renamed.insert(k, json!(format!("{call_name} / {name}")));
                }
                "needs" | "if" => {}
                _ => {
                    renamed.insert(k, v);
                }
            }
        }
        if !renamed.contains_key("name") {
            let mut with_name = Map::new();
            with_name.insert("name".into(), json!(format!("{call_name} / {name}")));
            with_name.extend(renamed);
            renamed = with_name;
        }
        let mut ordered = Map::new();
        for (k, v) in renamed {
            let after_name = k == "name";
            ordered.insert(k, v);
            if after_name {
                if !needs.is_empty() {
                    ordered.insert("needs".into(), json!(needs));
                }
                if let Some(c) = &condition {
                    ordered.insert("if".into(), json!(c));
                }
            }
        }
        if !ordered.contains_key("uses") {
            if let Some(shared) = callee_env.as_ref().filter(|e| !e.is_empty()) {
                let mut merged = shared.clone();
                merged.extend(ordered.get("env").and_then(Value::as_object).cloned().unwrap_or_default());
                ordered.insert("env".into(), Value::Object(merged));
            }
        }
        if let (Some(perms), false) = (&callee_permissions, ordered.contains_key("permissions")) {
            ordered.insert("permissions".into(), perms.clone());
        }
        if let (Some(c), false) = (&callee_concurrency, ordered.contains_key("concurrency")) {
            ordered.insert("concurrency".into(), c.clone());
        }
        emitted.push(id.clone());
        out.insert(id.clone(), Value::Object(ordered));
    }
    carried.insert((*call_id).clone(), Carried { ids: emitted, ran: call_if.clone(), waited: names(&call["needs"]) });
    if callee.get("defaults").is_some() {
        return Err(format!("{callee_path}: top-level `defaults` is not carried over"));
    }
    }
    let mut doc = Map::new();
    for key in ["name", "on", "concurrency"] {
        if let Some(v) = caller_doc.get(key) {
            doc.insert(key.into(), v.clone());
        }
    }
    for key in ["permissions", "env"] {
        if let Some(v) = caller_doc.get(key) {
            doc.insert(key.into(), v.clone());
        }
    }
    prune_static(&mut out);
    doc.insert("jobs".into(), Value::Object(out));
    Ok(Value::Object(doc))
}

fn needs_of(job: &Value) -> Vec<String> {
    names(&job.get("needs").cloned().unwrap_or(Value::Null))
}

/// Drops the jobs whose `if:` is false for the inputs alone (a `stages: core` area carries no deploy job) and the jobs that would be skipped with them,
/// a job that waits on a dropped one without a status function (`always()`, `failure()`, `cancelled()`). A job with one stops waiting on it and reads it as skipped. The file shrinks to what its area can run (GitHub refuses one over about 512 KB).
fn prune_static(jobs: &mut Map<String, Value>) {
    let none = BTreeMap::new();
    let mut dropped: BTreeSet<String> = jobs.iter().filter(|(_, j)| j.get("if").and_then(Value::as_str).is_some_and(|c| condition(c, &none) == Tri::No)).map(|(id, _)| id.clone()).collect();
    loop {
        let before = dropped.len();
        for (id, job) in jobs.iter() {
            let waits = needs_of(job).iter().any(|n| dropped.contains(n));
            let text = job.get("if").and_then(Value::as_str).unwrap_or_default();
            if waits && !["always()", "failure()", "cancelled()"].iter().any(|f| text.contains(f)) {
                dropped.insert(id.clone());
            }
        }
        if dropped.len() == before {
            break;
        }
    }
    jobs.retain(|id, _| !dropped.contains(id));
    // a job that runs regardless of a dropped one reads it as the skipped job it would have been
    for job in jobs.values_mut() {
        let mut text = job.to_string();
        let named: Vec<&String> = dropped.iter().filter(|g| text.contains(&format!("needs.{g}."))).collect();
        for gone in named {
            let reads = regex::Regex::new(&format!(r"needs\.{}\.(result|outputs\.[A-Za-z0-9_-]+)", regex::escape(gone))).expect("valid regex");
            text = reads.replace_all(&text, |c: &regex::Captures| if &c[1] == "result" { "'skipped'" } else { "''" }.to_string()).into_owned();
        }
        if let Ok(replaced) = serde_json::from_str::<Value>(&text) {
            *job = replaced;
        }
        if let Some(list) = job.get("needs").and_then(Value::as_array).cloned() {
            let left: Vec<Value> = list.into_iter().filter(|n| n.as_str().is_none_or(|n| !dropped.contains(n))).collect();
            if left.is_empty() {
                job.as_object_mut().map(|m| m.remove("needs"));
            } else {
                job["needs"] = Value::Array(left);
            }
        }
    }
}

/// The jobs every area shares in a combined workflow: one `trigger`, one `wf-build`.
const SHARED: [&str; 2] = ["trigger", "wf-build"];
/// Run artifacts that every area reads from the one shared build.
const SHARED_ARTIFACTS: [&str; 2] = ["clis", "clis-arm"];

/// `needs.<job>` of an expression with the job renamed by `rename`.
fn rename_needs(text: &str, rename: &BTreeMap<String, String>) -> String {
    let re = regex::Regex::new(r"needs\.([A-Za-z0-9_-]+)").expect("valid regex");
    re.replace_all(text, |c: &regex::Captures| match rename.get(&c[1]) {
        Some(new) => format!("needs.{new}"),
        None => c[0].to_string(),
    })
    .into_owned()
}

fn rename_in(v: &mut Value, rename: &BTreeMap<String, String>, area: &str) {
    match v {
        Value::String(s) => *s = rename_needs(s, rename),
        Value::Array(a) => a.iter_mut().for_each(|x| rename_in(x, rename, area)),
        Value::Object(m) => {
            let artifact = m.get("uses").and_then(Value::as_str).is_some_and(|u| u.starts_with("actions/upload-artifact@") || u.starts_with("actions/download-artifact@"));
            if artifact {
                if let Some(with) = m.get_mut("with").and_then(Value::as_object_mut) {
                    for key in ["name", "pattern"] {
                        if let Some(Value::String(n)) = with.get_mut(key) {
                            if !SHARED_ARTIFACTS.iter().any(|shared| n.starts_with(shared)) {
                                n.push_str(&format!("-{area}"));
                            }
                        }
                    }
                }
            }
            if m.get("uses").and_then(Value::as_str).is_some_and(|u| u.starts_with("./.github/workflows/")) {
                let with = m.entry("with").or_insert_with(|| json!({}));
                if let Some(with) = with.as_object_mut() {
                    with.insert("artifact_suffix".into(), json!(format!("-{area}")));
                }
            }
            m.values_mut().for_each(|x| rename_in(x, rename, area));
        }
        _ => {}
    }
}

/// How a combined run tells an area's jobs apart: every job is named `<area> / <name>` (the shared ones `ci / <name>`) and carries `WF_CI_AREA`,
/// so the run's report, comment and timings list only the jobs of their own area.
fn name_for_report(job: &mut Value, id: &str, area: &str, _call: &str) {
    let shared = SHARED.contains(&id);
    let prefix = if shared { "ci".to_string() } else { area.to_string() };
    let Some(m) = job.as_object_mut() else { return };
    let name = m.get("name").and_then(Value::as_str).unwrap_or(id).to_string();
    let bare = name.split_once(" / ").map_or(name.as_str(), |(_, rest)| rest);
    let own = name.strip_prefix(&format!("{area} / ")).is_some();
    let rest = if own || name.split_once(" / ").is_some_and(|(head, _)| head == area) { bare.to_string() } else { name.clone() };
    m.insert("name".into(), json!(format!("{prefix} / {rest}")));
    if !shared && !m.contains_key("uses") {
        let mut env = m.get("env").and_then(Value::as_object).cloned().unwrap_or_default();
        env.insert("WF_CI_AREA".into(), json!(area));
        m.insert("env".into(), Value::Object(env));
    }
}

/// Several areas as one workflow: the first caller's trigger and `wf-build` serve every area, every other job is prefixed by its area
/// (`cli_core-plan`), the `needs` of each follow, and the run artifacts of an area carry its name. The workflow is the first caller's.
pub fn combine(root: &Path, callers: &[&str]) -> Result<Value, String> {
    let mut out: Map<String, Value> = Map::new();
    let mut doc = Map::new();
    let mut call_names: Vec<String> = Vec::new();
    for (n, caller) in callers.iter().enumerate() {
        let flat = inline(root, caller)?;
        let area = Path::new(caller).file_stem().and_then(|s| s.to_str()).unwrap_or(caller).to_string();
        call_names.push(area.clone());
        let jobs = flat["jobs"].as_object().ok_or_else(|| format!("{caller}: no jobs"))?;
        let rename: BTreeMap<String, String> = jobs.keys().filter(|id| !SHARED.contains(&id.as_str())).map(|id| (id.clone(), format!("{area}-{id}"))).collect();
        for (id, job) in jobs {
            if n > 0 && SHARED.contains(&id.as_str()) {
                // the one build serves every area: the arm64 leg exists when any area runs the deploy stage
                let arm = |j: &Value| j["strategy"]["matrix"]["arch"].as_str().is_some_and(|a| a.contains("'deploy' == 'deploy'"));
                if arm(job) && !out.get(id).is_some_and(arm) {
                    if let Some(shared) = out.get_mut(id) {
                        shared["strategy"] = job["strategy"].clone();
                    }
                }
                continue;
            }
            let mut job = job.clone();
            rename_in(&mut job, &rename, &area);
            name_for_report(&mut job, id, &area, call_names.get(n).map_or(area.as_str(), String::as_str));
            if let Some(needs) = job.get_mut("needs").and_then(Value::as_array_mut) {
                for need in needs.iter_mut() {
                    if let Some(new) = need.as_str().and_then(|x| rename.get(x)) {
                        *need = json!(new);
                    }
                }
            }
            let new_id = rename.get(id).cloned().unwrap_or_else(|| id.clone());
            if out.insert(new_id.clone(), job).is_some() {
                return Err(format!("{caller}: job `{new_id}` is also a job of an earlier area"));
            }
        }
        if n == 0 {
            doc = flat.as_object().cloned().unwrap_or_default();
        }
    }
    one_dashboard(&mut out, &call_names);
    doc.insert("jobs".into(), Value::Object(out));
    Ok(Value::Object(doc))
}

/// The dashboard deploys to one Pages environment, so a run of several areas has one: the last area's, which then waits on every area's report.
fn one_dashboard(jobs: &mut Map<String, Value>, areas: &[String]) {
    let is_dashboard = |j: &Value| j["name"].as_str().is_some_and(|n| n.contains(" / dashboard / "));
    let owners: Vec<&String> = areas.iter().filter(|a| jobs.iter().any(|(id, j)| id.starts_with(&format!("{a}-")) && is_dashboard(j))).collect();
    let Some(last) = owners.last().map(|a| (*a).clone()) else { return };
    jobs.retain(|id, j| !is_dashboard(j) || id.starts_with(&format!("{last}-")));
    let reports: Vec<String> = areas.iter().map(|a| format!("{a}-report")).filter(|r| jobs.contains_key(r)).collect();
    for (id, job) in jobs.iter_mut() {
        if id.starts_with(&format!("{last}-")) && is_dashboard(job) && job["name"].as_str().is_some_and(|n| n.ends_with("/ dispatch")) {
            let mut needs = needs_of(job);
            for r in &reports {
                if !needs.contains(r) {
                    needs.push(r.clone());
                }
            }
            job["needs"] = json!(needs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in files {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    const CALLER: &str = "name: area\non:\n  push:\n    branches: [dev]\njobs:\n  trigger:\n    runs-on: ubuntu-latest\n    outputs:\n      go: ${{ steps.g.outputs.go }}\n    steps:\n      - id: g\n        run: echo go=true >> \"$GITHUB_OUTPUT\"\n  run:\n    name: backend\n    needs: trigger\n    if: ${{ needs.trigger.outputs.go == 'true' }}\n    uses: ./.github/workflows/p.yml\n    with:\n      shards: 6\n      stages: core\n";
    const CALLEE: &str = "name: P\non:\n  workflow_call:\n    inputs:\n      shards:\n        type: number\n        default: 1\n      stages:\n        type: string\n        default: all\npermissions:\n  contents: read\nenv:\n  STAGES: ${{ inputs.stages }}\njobs:\n  plan:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ${{ inputs.shards }}\n  tests:\n    name: tests\n    needs: plan\n    if: inputs.stages == 'core' || inputs.stages == 'all'\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n";

    #[test]
    fn the_called_jobs_join_the_callers_with_the_inputs_put_in() {
        // Given a caller with a trigger and a call of a pipeline with stages core, and the pipeline
        let dir = tree(&[(".github/workflows/area.yml", CALLER), (".github/workflows/p.yml", CALLEE)]);

        // When the caller is inlined
        let flat = inline(dir.path(), ".github/workflows/area.yml").unwrap();

        // Then the workflow holds trigger, plan and tests, each called job waits for the trigger and carries its condition,
        // names itself after the call, and the inputs are literals
        let jobs = &flat["jobs"];
        assert_eq!(jobs.as_object().unwrap().keys().collect::<Vec<_>>(), ["trigger", "plan", "tests"]);
        assert_eq!(jobs["plan"]["name"], "backend / plan");
        assert_eq!(jobs["plan"]["needs"], json!(["trigger"]));
        assert_eq!(jobs["plan"]["if"], "needs.trigger.outputs.go == 'true'");
        assert_eq!(jobs["plan"]["steps"][0]["run"], "echo ${{ 6 }}");
        assert_eq!(jobs["tests"]["needs"], json!(["trigger", "plan"]));
        assert_eq!(jobs["tests"]["if"], "needs.trigger.outputs.go == 'true' && ('core' == 'core' || 'core' == 'all')");
        assert_eq!(jobs["plan"]["env"]["STAGES"], "${{ 'core' }}");
        assert_eq!(jobs["plan"]["permissions"]["contents"], "read");
        assert!(jobs["trigger"].get("env").is_none() && flat.get("env").is_none());
    }

    #[test]
    fn a_property_of_a_json_literal_is_read_when_the_workflow_is_generated() {
        // Given an expression reading properties of a JSON input, one it has and one it has not
        let text = "fromJSON('{\"nx\":{\"driver\":\"azure\"}}').nx.driver == 'blob' && fromJSON('{\"nx\":1}').other || fromJSON('\"x\"')";

        // When it is folded
        let folded = fold_json(text);

        // Then the properties are literals and a fromJSON without a property stays
        assert_eq!(folded, "'azure' == 'blob' && null || fromJSON('\"x\"')");
    }

    #[test]
    fn an_input_given_as_one_expression_is_put_in_as_that_expression() {
        // Given a caller passing a repository variable test as an input, and one passing a job output
        let caller = CALLER.replace("      shards: 6\n", "      shards: ${{ vars.SHARDS == 'x' }}\n");
        let dir = tree(&[(".github/workflows/area.yml", &caller), (".github/workflows/p.yml", CALLEE)]);
        let refused = CALLER.replace("      shards: 6\n", "      shards: ${{ needs.trigger.outputs.go }}\n");
        let other = tree(&[(".github/workflows/area.yml", &refused), (".github/workflows/p.yml", CALLEE)]);

        // When both are inlined
        let flat = inline(dir.path(), ".github/workflows/area.yml").unwrap();
        let err = inline(other.path(), ".github/workflows/area.yml").unwrap_err();

        // Then the first reads the variable where the input was, and the second is refused
        assert_eq!(flat["jobs"]["plan"]["steps"][0]["run"], "echo ${{ (vars.SHARDS == 'x') }}");
        assert!(err.contains("reads no job output"), "{err}");
    }

    #[test]
    fn a_second_call_waits_for_the_first_and_runs_when_the_first_did() {
        // Given a caller whose second call needs the first and runs unless the first was skipped
        let caller = format!("{CALLER}  after:\n    needs: run\n    if: ${{{{ !cancelled() && needs.run.result != 'skipped' }}}}\n    uses: ./.github/workflows/q.yml\n");
        let q = "name: Q\non:\n  workflow_call:\nconcurrency:\n  group: pages\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo\n";
        let dir = tree(&[(".github/workflows/area.yml", &caller), (".github/workflows/p.yml", CALLEE), (".github/workflows/q.yml", q)]);

        // When it is inlined
        let flat = inline(dir.path(), ".github/workflows/area.yml").unwrap();

        // Then the second call's job waits for every job of the first and the trigger, runs on the first's condition, and keeps its concurrency
        let publish = &flat["jobs"]["publish"];
        assert_eq!(publish["needs"], json!(["plan", "tests", "trigger"]));
        assert_eq!(publish["if"], "!cancelled() && (needs.trigger.outputs.go == 'true')");
        assert_eq!(publish["concurrency"]["group"], "pages");
    }

    #[test]
    fn a_job_that_needs_the_call_is_refused() {
        // Given a caller whose report job needs the call
        let caller = format!("{CALLER}  report:\n    needs: run\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo\n");
        let dir = tree(&[(".github/workflows/area.yml", &caller), (".github/workflows/p.yml", CALLEE)]);

        // When it is inlined, then it says so
        let why = inline(dir.path(), ".github/workflows/area.yml").unwrap_err();
        assert!(why.contains("needs `run`"), "{why}");
    }

    #[test]
    fn the_six_areas_of_the_repository_combine_into_one_workflow_without_a_collision() {
        // Given the repository's six area callers
        let root = wf_kit::root::repo_root();
        let callers: Vec<String> = ["backend_core", "cli_core", "cli_build", "backend_build", "mobile_core", "mobile_build"].iter().map(|a| format!(".github/ci/areas/{a}.yml")).collect();
        let refs: Vec<&str> = callers.iter().map(String::as_str).collect();

        // When they are combined
        let doc = combine(&root, &refs).unwrap();

        // Then every job is there once, with the area in its id but for the shared trigger and build
        let jobs = doc["jobs"].as_object().unwrap();
        assert!(jobs.contains_key("trigger") && jobs.contains_key("wf-build") && jobs.contains_key("cli_core-plan"));
        assert_eq!(jobs.keys().filter(|k| k.ends_with("-wf-build")).count(), 0);
        if let Ok(out) = std::env::var("WF_COMBINE_OUT") {
            std::fs::write(out, crate::infrastructure::ci_emit::yaml(&doc)).unwrap();
        }
    }

    #[test]
    fn given_a_statically_false_job_when_pruned_then_it_goes_with_its_waiters_and_an_always_job_reads_it_as_skipped() {
        // Given a deploy job that is false for the area, a job waiting on it, and a report that runs always and reads both
        let mut jobs = match json!({
            "core": { "if": "true" },
            "deploy": { "needs": ["core"], "if": "'core' == 'deploy'" },
            "verify": { "needs": ["deploy"], "if": "needs.deploy.result == 'success'" },
            "report": { "needs": ["core", "deploy", "verify"], "if": "always() && needs.deploy.result != 'failure' && needs.verify.outputs.x == ''" }
        }) {
            Value::Object(m) => m,
            _ => unreachable!(),
        };

        // When it is pruned
        prune_static(&mut jobs);

        // Then only core and report stay, report waits on core and reads the others as skipped
        assert_eq!(jobs.keys().cloned().collect::<Vec<_>>(), vec!["core", "report"]);
        assert_eq!(jobs["report"]["needs"], json!(["core"]));
        assert_eq!(jobs["report"]["if"], json!("always() && 'skipped' != 'failure' && '' == ''"));
    }
}
