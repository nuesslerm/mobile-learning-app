use serde_json::{json, Value};
use std::path::Path;

const IDENTITY: &str = include_str!("../../data/rca/identity.mts");
const PAGE: &str = include_str!("../../data/rca/replay.html");
const FONT: &str = include_str!("../../data/rca/inter.css");
const CSS: &str = include_str!("../../data/rca/replay.css");
const JS: &str = include_str!("../../data/rca/replay.mts");

fn page(runs: &[Value]) -> String {
    let data = json!(runs).to_string().replace('<', "\\u003c");
    PAGE.replace("/* FONT */", FONT).replace("/* CSS */", CSS)
        .replace("/* ANSWERS */", include_str!("../../data/rca/answers.mts"))
        .replace("/* IDENTITY */", IDENTITY)
        .replace("/* BENCHMARKS */", include_str!("../../data/rca/benchmarks.mts"))
        .replace("/* PAIRED */", include_str!("../../data/rca/paired.mts"))
        .replace("/* JS */", JS)
        .replace("/* RUNS */", &data)
}

fn write(path: &Path, body: &str) -> Result<(), String> {
    std::fs::write(path, body).map_err(|e| format!("{}: {e}", path.display()))
}

fn timing(report: &Value, trace: &Value) -> Result<Vec<Value>, String> {
    let mut spans = Vec::new();
    for span in trace["spans"].as_array().into_iter().flatten() {
        let start = span["startMs"].as_i64();
        let end = span["endMs"].as_i64();
        if start.is_none() || end.is_none() || end < start || !span["name"].is_string() {
            return Err(
                "rca.json requires a name and increasing integer startMs and endMs per span".into(),
            );
        }
        let request = span["requestId"].as_str().filter(|id| {
            trace["masked"] != true && id.len() == 36
                && id.bytes().enumerate().all(|(i, b)| match i {
                    8 | 13 | 18 | 23 => b == b'-',
                    _ => b.is_ascii_hexdigit(),
                })
        });
        spans.push(
            json!({"name":span["name"],"kind":span["kind"].as_str().unwrap_or("stream"),
            "requestId":request,"startMs":start,"endMs":end,"detail":span["detail"].as_str(),"failed":span["failed"]==true}),
        );
    }
    let mut waits = trace["waits"].as_array().into_iter().flatten();
    let timeline = report["timing"]["timeline"]
        .as_array()
        .into_iter()
        .flatten();
    let mut shots = report["screenshots"].as_array().into_iter().flatten();
    // Failed waits can add their own pictures. Only pair calls with an unambiguous gallery.
    let paired = timeline
        .clone()
        .filter(|e| e["kind"] == "call" && e["name"] == "take_screenshot")
        .count()
        == shots.clone().count();
    for entry in timeline {
        if entry["kind"] != "call" && entry["kind"] != "phase" {
            continue;
        }
        let (Some(t), Some(ms), Some(name)) = (
            entry["t0"].as_i64(),
            entry["ms"].as_i64(),
            entry["name"].as_str(),
        ) else {
            continue;
        };
        if name == "script" || ms < 0 {
            continue;
        }
        if paired && name == "take_screenshot" && entry["kind"] == "call" {
            let file = shots
                .next()
                .and_then(|s| s["href"].as_str())
                .unwrap_or_default();
            if file.starts_with("review-") && entry["outcome"] == "ok" {
                spans.push(json!({"name":"Read explanation","detail":file,"kind":"review","startMs":t,"endMs":t.saturating_add(ms),"failed":false}));
                continue;
            }
        }
        let wait = if name.starts_with("extended_wait_until") {
            waits.next().unwrap_or(&Value::Null)
        } else {
            &Value::Null
        };
        spans.push(json!({"name":wait["name"].as_str().unwrap_or(name),"detail":wait["detail"].as_str(),"kind":"device","startMs":t,"endMs":t.saturating_add(ms),"failed":entry["outcome"]=="error"}));
    }
    Ok(spans)
}

fn checks(value: &Value) -> Option<Value> {
    let passed = value["passed"].as_u64()?;
    let total = value["total"].as_u64()?;
    (total > 0 && passed <= total).then(|| json!({"passed":passed, "total":total}))
}

fn finding(value: &Value) -> Option<&'static str> {
    match value["outcome"].as_str()? {
        "deadline" => Some("RCA timed out before finishing the answer."),
        "invalid_code" => Some("The generated code could not run."),
        "wrong_output" => Some("The program returned the wrong result."),
        "limit" => Some("The program exceeded the execution limit."),
        "repeat" => Some("Reused the initial answer."),
        _ => None,
    }
}

fn settings(value: &Value) -> Value {
    let label = |key: &str| {
        value[key].as_str().filter(|s| {
            (1..=96).contains(&s.len())
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.@/".contains(&c))
        })
    };
    json!({
        "stage":label("stage"), "model":label("model"), "effort":label("effort"),
        "promptVersion":label("promptVersion"), "pipeline":label("pipeline"),
        "speed":label("speed"), "tokens":value["tokens"].as_u64()
    })
}

fn sample(value: &Value) -> Option<Value> {
    let missing: Vec<_> = value["missing"].as_array().into_iter().flatten()
        .filter_map(Value::as_str)
        .filter(|s| matches!(*s, "Question" | "Takeaway" | "Answer" | "Code" | "Example" | "Walkthrough" | "Cost"))
        .collect();
    let mut sample = settings(value);
    sample["stages"] = Value::Array(value["stages"].as_array().into_iter().flatten().map(settings).collect());
    let fields = json!({
        "missing":missing, "checks":checks(&value["checks"]), "finding":finding(value),
        "status":value["status"].as_str().filter(|s| matches!(*s, "complete" | "failed")),
        "experiment":value["experiment"].as_str()?, "task":value["task"].as_str()?,
        "revision":value["revision"].as_str().filter(|s| (7..=64).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_hexdigit())),
        "browser":value["browser"].as_str()?.to_ascii_lowercase(), "target":value["target"].as_str()?,
        "mode":value["mode"].as_str()?, "step":value["step"].as_u64()?,
        "passed":value["passed"].as_bool()
    });
    sample.as_object_mut()?.extend(fields.as_object()?.clone());
    Some(sample)
}

fn add_inspector(folder: &Path, run: &Value, bundle: &mut Value) -> Result<u64, String> {
    let Some(name) = run["report"]
        .as_str()
        .filter(|x| matches!(*x, "report.html" | "rec/report.html"))
    else {
        return Ok(0);
    };
    let path = folder.join(name);
    let html = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    if !html.contains("</main>") {
        return Ok(0);
    }
    let prefix = if name.starts_with("rec/") { "../" } else { "" };
    let inspect = format!(
        r#"<section><iframe title="RCA events and requests" loading="lazy" src="{prefix}rca.html?trace=1" style="border:0;width:100%;height:460px"></iframe></section></main>"#
    );
    let mut updated = html.replacen("</main>", &inspect, 1);
    let end = run["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| {
            matches!(
                e["kind"].as_str(),
                Some("settle" | "reader" | "paint" | "review")
            )
        })
        .filter_map(|e| e["endMs"].as_i64())
        .max();
    if let (Some(start), Some(end), Some(offset)) =
        (run["origin"].as_i64(), end, run["offset"].as_i64())
    {
        if start >= offset && end > start {
            let video = run["video"]
                .as_str()
                .unwrap_or_default()
                .trim_start_matches("rec/");
            let from = (start - offset) as f64 / 1000.;
            let to = (end - offset) as f64 / 1000. + 1.;
            updated = updated.replacen(
                &format!(r#"src="{video}""#),
                &format!(r#"src="{video}#t={from:.3},{to:.3}""#),
                1,
            );
        }
    }
    write(&path, &updated)?;
    if let Some(files) = bundle["files"].as_array_mut() {
        if let Some(file) = files.iter_mut().find(|f| f["path"] == name) {
            file["bytes"] = json!(updated.len());
        }
    }
    Ok(updated.len().saturating_sub(html.len()) as u64)
}

pub(super) fn attach(folder: &Path, report: &Value, bundle: &mut Value) -> Result<u64, String> {
    let Some(path) = bundle["recordings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find(|f| matches!(*f, "run.mp4" | "run.webm" | "rec/run.mp4" | "rec/run.webm"))
    else {
        return Ok(0);
    };
    let script = report["script"].as_str().unwrap_or_default();
    let name = script.rsplit('/').next().unwrap_or_default();
    let has_trace = bundle["files"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|f| f["path"] == "rca.json");
    let automatic = script
        .split(['/', '-', '_', '.'])
        .any(|s| matches!(s, "reader" | "rca" | "cmla"));
    if !automatic && !has_trace {
        return Ok(0);
    }
    let trace: Value = if has_trace {
        let data = std::fs::read(folder.join("rca.json")).map_err(|e| e.to_string())?;
        let data: Value = serde_json::from_slice(&data).map_err(|e| format!("rca.json: {e}"))?;
        if !data["spans"].is_array() {
            return Err("rca.json needs a spans array".into());
        }
        data
    } else {
        Value::Null
    };
    let origin = report["timing"]["timeline"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| e["name"] == "recordStart")
        .and_then(|e| e["t0"].as_i64());
    let run = json!({
        "id":bundle["runId"], "title":trace["title"].as_str().unwrap_or(name),
        "status":bundle["verdict"], "device":bundle["harness"], "sha":bundle["sha"],
        "video":path,"screen":report["screen"],"report":bundle["report"]["html"], "duration":report["durationS"],
        "offset":trace["videoStartMs"].as_i64().or(origin), "origin":trace["originMs"].as_i64(),
        "firstSample":sample(&trace["firstSample"]), "secondOriginMs":trace["secondOriginMs"].as_u64(),
        "sample":sample(&trace["sample"]), "masked":trace["masked"]==true, "spans":timing(report,&trace)?, "started": report["started"]
    });
    let mut size = add_inspector(folder, &run, bundle)?;
    for (file, body, kind) in [
        ("replay.json", run.to_string(), "application/json"),
        ("rca.html", page(&[run]), "text/html"),
    ] {
        write(&folder.join(file), &body)?;
        size += body.len() as u64;
        bundle["files"]
            .as_array_mut()
            .expect("bundle files")
            .push(json!({"path":file,"url":file,"bytes":body.len(),"type":kind}));
    }
    bundle["replay"] = json!("rca.html");
    Ok(size)
}

fn measurement(run: &Value) -> Value {
    let spans: Vec<_> = run["spans"].as_array().into_iter().flatten().map(|s| {
        json!({"kind":s["kind"], "name":s["name"], "startMs":s["startMs"], "endMs":s["endMs"],
            "failed":s["failed"], "route":s["kind"] == "model" && s["detail"].as_str().is_some_and(|d| d.contains(" · route · "))})
    }).collect();
    json!({"id":run["id"], "device":run["device"], "started":run["started"], "sample":run["sample"],
        "firstSample":run["firstSample"], "secondOriginMs":run["secondOriginMs"],
        "sha":run["sha"], "origin":run["origin"], "title":run["title"], "spans":spans})
}

fn performance(root: &Path, runs: &[Value]) -> Result<(), String> {
    let path = root.join("metrics-only.json");
    let mut history: Vec<Value> = match std::fs::read(&path) {
        Ok(data) => serde_json::from_slice(&data).map_err(|e| format!("metrics-only.json: {e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.to_string()),
    };
    let active: std::collections::HashSet<_> = runs.iter().filter_map(|r| r["id"].as_str()).collect();
    history.retain(|r| r["id"].as_str().is_some_and(|id| !active.contains(id)));
    history.extend(runs.iter().map(measurement));
    let tmp = root.join("metrics-only.json.tmp");
    write(&tmp, &json!(history).to_string())?;
    std::fs::rename(tmp, path).map_err(|e| e.to_string())?;
    for r in &mut history {
        r["available"] = json!(r["id"].as_str().is_some_and(|id| active.contains(id)));
    }
    dashboard(root, &history)
}

fn reader_lesson() -> Result<String, String> {
    let root = wf_kit::root::repo_root();
    let bundle = root.join("clis/pipeline/data/rca/readerBundle.mts");
    if !bundle.is_file() || !root.join("frontend/mla-tamagui/node_modules/react-native-web").exists() {
        return Ok(String::new());
    }
    let output = waits::output(
        std::process::Command::new("node").arg(bundle).current_dir(root),
        std::time::Duration::from_secs(30),
    ).map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("Reader explanation bundle failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    let code = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
    Ok(format!("<script>{}</script>", code.replace("</script", "<\\/script")))
}

pub(super) fn dashboard(root: &Path, history: &[Value]) -> Result<(), String> {
    let html = include_str!("../../data/rca/trends.html")
        .replace("<!-- READER_LESSON -->", &reader_lesson()?)
        .replace("/* DETAILS */", include_str!("../../data/rca/latestDetails.mts"))
        .replace("/* LATEST */", include_str!("../../data/rca/latest.mts"))
        .replace("/* LATEST_STYLE */", include_str!("../../data/rca/latest.css"))
        .replace("/* FONT */", FONT)
        .replace("/* DASHBOARD */", include_str!("../../data/rca/dashboard.css"))
        .replace("/* HISTORY_STYLE */", include_str!("../../data/rca/history.css"))
        .replace("/* HISTORY */", include_str!("../../data/rca/history.mts"))
        .replace("/* COMPARISON */", include_str!("../../data/rca/comparison.mts"))
        .replace("/* OUTCOMES */", include_str!("../../data/rca/outcomes.mts"))
        .replace("/* STUDY */", include_str!("../../data/rca/study.mts"))
        .replace("/* VIEWS */", include_str!("../../data/rca/dashboard.mts"))
        .replace("/* CSS */", include_str!("../../data/rca/trends.css"))
        .replace("/* CORE */", include_str!("../../data/rca/distribution.mts"))
        .replace("/* BENCHMARKS */", include_str!("../../data/rca/benchmarks.mts"))
        .replace("/* ANSWERS */", include_str!("../../data/rca/answers.mts"))
        .replace("/* IDENTITY */", IDENTITY)
        .replace("/* JS */", include_str!("../../data/rca/trends.mts"))
        .replace("/* RUNS */", &json!(history).to_string().replace('<', "\\u003c"));
    write(&root.join("trends.html"), &html)
}

pub(super) fn catalog(root: &Path, index: &Value) -> Result<(), String> {
    let mut runs = Vec::new();
    for row in index["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["replay"] == "rca.html")
    {
        let Some(id) = row["runId"].as_str().filter(|s| {
            s.starts_with("run-") && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        }) else {
            continue;
        };
        let Some(mut run) = std::fs::read(root.join(id).join("replay.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            continue;
        };
        if run["id"] != id {
            continue;
        }
        for key in ["video", "report"] {
            if let Some(path) = run[key].as_str() {
                run[key] = json!(format!("{id}/{path}"));
            }
        }
        runs.push(run);
    }
    if !runs.is_empty() {
        performance(root, &runs)?;
        let catalog = page(&runs).replacen("<!-- performance -->", r#"<a class="bench-home" href="trends.html">Benchmark history</a>"#, 1);
        write(&root.join("rca.html"), &catalog)?;
    }
    Ok(())
}
