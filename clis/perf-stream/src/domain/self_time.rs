use super::sample::FunctionTime;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CallFrame {
    #[serde(default)]
    function_name: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    line_number: i64,
}

#[derive(Deserialize)]
struct Node {
    id: u64,
    #[serde(rename = "callFrame")]
    call_frame: CallFrame,
}

/// A Chrome CPU profile as Hermes returns it from `Profiler.stop`: which node ran at each sample, and the microseconds since the one before.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuProfile {
    nodes: Vec<Node>,
    #[serde(default)]
    samples: Vec<u64>,
    #[serde(default)]
    time_deltas: Vec<i64>,
}

/// Hermes reports the thread waiting for work as these; they are not work, and would top every list.
const IDLE: [&str; 3] = ["[root]", "(idle)", "(program)"];

fn label(frame: &CallFrame) -> String {
    if !frame.function_name.is_empty() {
        return frame.function_name.clone();
    }
    let file = frame.url.rsplit('/').next().unwrap_or("");
    format!("(anonymous) {file}:{}", frame.line_number + 1)
}

/// Self time per function: each sample's time delta goes to the function running at that sample; the longest `top_n`, in milliseconds.
pub fn top_functions(profile: &CpuProfile, top_n: usize) -> Vec<FunctionTime> {
    let names: BTreeMap<u64, String> = profile.nodes.iter().map(|n| (n.id, label(&n.call_frame))).collect();
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    for (index, node) in profile.samples.iter().enumerate() {
        let name = names.get(node).cloned().unwrap_or_else(|| "(unknown)".into());
        if IDLE.contains(&name.as_str()) {
            continue;
        }
        *totals.entry(name).or_default() += profile.time_deltas.get(index).copied().unwrap_or(0).max(0) as f64 / 1000.0;
    }
    let mut ranked: Vec<FunctionTime> = totals.into_iter().map(|(name, self_ms)| FunctionTime { name, self_ms: (self_ms * 100.0).round() / 100.0 }).collect();
    ranked.sort_by(|a, b| b.self_ms.total_cmp(&a.self_ms));
    ranked.truncate(top_n);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> CpuProfile {
        serde_json::from_str(r#"{"nodes":[{"id":1,"callFrame":{"functionName":"renderRow","url":"a.js","lineNumber":3}},{"id":2,"callFrame":{"functionName":"","url":"http://h/b.bundle","lineNumber":9}}],
            "samples":[1,1,2,1],"timeDeltas":[1000,2000,500,1500]}"#).unwrap()
    }

    #[test]
    fn given_a_profile_when_totalled_then_each_function_gets_the_time_of_its_samples_ranked() {
        let top = top_functions(&profile(), 5);
        assert_eq!(top, vec![FunctionTime { name: "renderRow".into(), self_ms: 4.5 }, FunctionTime { name: "(anonymous) b.bundle:10".into(), self_ms: 0.5 }]);
    }

    #[test]
    fn given_idle_samples_when_totalled_then_the_idle_node_is_not_a_function() {
        let idle: CpuProfile = serde_json::from_str(r#"{"nodes":[{"id":1,"callFrame":{"functionName":"[root]"}},{"id":2,"callFrame":{"functionName":"work"}}],"samples":[1,2],"timeDeltas":[9000,1000]}"#).unwrap();
        assert_eq!(top_functions(&idle, 5), vec![FunctionTime { name: "work".into(), self_ms: 1.0 }]);
    }

    #[test]
    fn given_more_functions_than_asked_when_totalled_then_only_the_top_ones_return() {
        assert_eq!(top_functions(&profile(), 1).len(), 1);
    }
}
