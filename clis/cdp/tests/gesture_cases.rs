//! The shared stroke cases (`libraries/gesture/cases.json`), run against the Rust sampler and transform.

use cdp::attached::{stroke_samples, transform_path, PathTransform};
use serde_json::Value;
use std::path::PathBuf;

fn points(v: &Value) -> Vec<(f64, f64)> {
    v.as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect()
}

fn transform(v: &Value) -> PathTransform {
    PathTransform {
        truncate: v["truncate"].as_f64(),
        reverse: v["reverse"].as_bool().unwrap_or(false),
        scale: v["scale"].as_f64(),
        offset: v["offset"].as_array().map(|o| (o[0].as_f64().unwrap(), o[1].as_f64().unwrap())),
        wobble: v["wobble"].as_f64(),
        wobble_seed: v["wobbleSeed"].as_u64().map(|s| s as u32),
    }
}

fn close(a: &[(f64, f64)], b: &[(f64, f64)], tolerance: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p.0 - q.0).abs() <= tolerance && (p.1 - q.1).abs() <= tolerance)
}

#[test]
fn given_the_shared_stroke_cases_when_the_rust_sampler_runs_them_then_every_one_holds() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../libraries/gesture/cases.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let tolerance = file["tolerance"].as_f64().unwrap();

    let mut failures = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let input = points(&case["points"]);
        let got = if case["op"] == "samples" {
            stroke_samples(&input, case["curve"].as_bool().unwrap(), case["perSegment"].as_u64().unwrap() as u32)
        } else {
            transform_path(input, &transform(&case["transform"]))
        };
        let ok = match (&got, case["error"].as_str()) {
            (Err(message), Some(want)) => message == want,
            (Ok(samples), None) => close(samples, &points(&case["expect"]), tolerance),
            _ => false,
        };
        if !ok {
            failures.push(format!("{}: got {got:?}", case["what"]));
        }
    }

    assert_eq!(failures, Vec::<String>::new());
}
