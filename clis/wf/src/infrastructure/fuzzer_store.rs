use fuzzer_store::application::FuzzerStore;
use serde_json::{json, Value};
use std::io::{self, BufRead};
use std::path::Path;

pub(super) fn run(args: &[String]) -> i32 {
    let result = runtime(args);
    match result {
        Ok(()) => 0,
        Err(error) => {
            println!("{}", json!({"ok": false, "error": error}));
            1
        }
    }
}

fn runtime(args: &[String]) -> Result<(), String> {
    let [path] = args else {
        return Err("The fuzzer store requires one database path".into());
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(async {
        let store = fuzzer_store::open(Path::new(path)).await?;
        for line in io::stdin().lock().lines() {
            let line = line.map_err(|error| error.to_string())?;
            let reply = match serde_json::from_str(&line) {
                Ok(request) => execute(store.as_ref(), request).await,
                Err(error) => Err(error.to_string()),
            };
            println!(
                "{}",
                match reply {
                    Ok(result) => json!({ "ok": true, "result": result }),
                    Err(error) => json!({ "ok": false, "error": error }),
                }
            );
        }
        Ok(())
    })
}

async fn execute(store: &dyn FuzzerStore, request: Value) -> Result<Value, String> {
    let field = |key| {
        request[key]
            .as_str()
            .ok_or_else(|| format!("Missing {key}"))
    };
    match field("operation")? {
        "graph" => Ok(json!({ "graph": store.graph(field("crawl")?).await? })),
        "save-dispositions" => {
            let dispositions: Vec<fuzzer_store::domain::CrawlDisposition> =
                serde_json::from_value(request["dispositions"].clone())
                    .map_err(|error| error.to_string())?;
            store.save_dispositions(&dispositions).await?;
            Ok(json!({ "imported": dispositions.len() }))
        }
        "dispositions" => Ok(json!({ "dispositions": store.dispositions(field("crawl")?).await? })),
        "save" => {
            let document = serde_json::from_value(request["document"].clone())
                .map_err(|error| error.to_string())?;
            Ok(json!({ "saved": store.save(&document, request["import"].as_str()).await? }))
        }
        "run" => {
            let run = serde_json::from_value(request["run"].clone())
                .map_err(|error| error.to_string())?;
            store.run(field("crawl")?, &run).await?;
            Ok(json!({ "saved": true }))
        }
        "journey" => Ok(json!({ "paths": store.journey(field("crawl")?, field("name")?).await? })),
        "archive" => {
            let archive = serde_json::from_value(request["archive"].clone())
                .map_err(|error| error.to_string())?;
            store.archive(&archive).await?;
            Ok(json!({"saved": true}))
        }
        "image" => Ok(json!({
            "reference": store.image(field("crawl")?, field("fingerprint")?).await?
        })),
        _ => Err("Unknown fuzzer store operation".into()),
    }
}
