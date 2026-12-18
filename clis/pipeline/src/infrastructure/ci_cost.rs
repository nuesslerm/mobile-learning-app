//! Provider billing and usage evidence, with partial coverage and estimates kept separate.
use cli_http::Request;
use crate::domain::costs::{component, measured, estimate, report, azure_total, graphql_account};
use blob_cache::placement::Prices;
use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::time::Duration;

mod b2;
mod r2_billing;

const GB: f64 = 1e9;
const CLOUDFLARE_ACCOUNT: &str = "93139439d2cb4fccc37162d404fd4160";
const AZURE_ACCOUNT: &str = "mybuildcache2026";
const AZURE_GROUP: &str = "rg-build-cache";
const BUCKET: &str = "mla-sccache";
const TIMEOUT: Duration = Duration::from_secs(30);

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = waits::output(Command::new(program).args(args).stdin(Stdio::null()), TIMEOUT).map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let error = String::from_utf8_lossy(&out.stderr);
        let reason = if ["429", "TooManyRequests", "Too Many Requests"].iter().any(|marker| error.contains(marker)) { "provider rate limit (HTTP 429)" }
            else if ["403", "AuthorizationFailed", "Forbidden"].iter().any(|marker| error.contains(marker)) { "billing or metrics permission denied (HTTP 403)" }
            else if ["401", "Unauthorized", "az login", "AADSTS"].iter().any(|marker| error.contains(marker)) { "sign-in missing or expired" }
            else if ["400", "BadRequest", "InvalidQueryDefinition"].iter().any(|marker| error.contains(marker)) { "provider rejected the query" }
            else { "command failed" };
        Err(format!("{program}: {reason} (exit {})", out.status))
    }
}

fn month_start() -> Result<String, String> {
    run("date", &["-u", "+%Y-%m-01"])
}

fn unavailable(provider: &str, scope: &str, reason: &str, now: &str) -> Value {
    let categories = if matches!(provider, "supabase" | "neon") { ["compute", "storage", "egress"] } else { ["storage", "requests", "egress"] };
    let mut row = report(provider, scope, &format!("{}-01T00:00:00Z", &now[..7]), now, categories.iter().map(|category| component(category, "unavailable", reason)).collect());
    row["reason"] = json!(reason);
    row
}

fn attach_rates(row: &mut Value, provider: &str) {
    let prices = Prices::committed();
    let Some(price) = prices.providers.get(provider) else { return };
    for item in row["components"].as_array_mut().into_iter().flatten() {
        let rates = match item["category"].as_str() {
            Some("storage") => vec![format!("{} {} / GB-month", prices.currency, price.storage_gb_month)],
            Some("requests") => vec![format!("{} {} / million Class A; {} / million Class B", prices.currency, price.class_a_per_million, price.class_b_per_million)],
            Some("class-a") => vec![format!("{} {} / million Class A", prices.currency, price.class_a_per_million)],
            Some("class-b") => vec![format!("{} {} / million Class B", prices.currency, price.class_b_per_million)],
            Some("egress") => vec![format!("{} {} / GB; account allowances apply", prices.currency, price.egress_gb)],
            _ => Vec::new(),
        };
        item["rates"] = json!(rates);
        item["priceCheckedAt"] = json!(price.checked);
        item["priceSource"] = json!(price.source);
    }
}

fn azure(now: &str) -> Value {
    let attempt = || -> Result<Value, String> {
        let from = month_start()?;
        let sub = run("az", &["account", "show", "--query", "id", "-o", "tsv"])?;
        let account = format!("/subscriptions/{sub}/resourceGroups/{AZURE_GROUP}/providers/Microsoft.Storage/storageAccounts/{AZURE_ACCOUNT}");
        let url = format!("https://management.azure.com/subscriptions/{sub}/providers/Microsoft.CostManagement/query?api-version=2023-11-01");
        let body = json!({"type":"ActualCost", "timeframe":"MonthToDate", "dataset":{"granularity":"None", "aggregation":{"cost":{"name":"Cost","function":"Sum"}}, "filter":{"dimensions":{"name":"ResourceId","operator":"In","values":[account]}}}});
        let policy = waits::Backoff { first: Duration::from_secs(20), longest: Duration::from_secs(60), attempts: 4 };
        let billed = waits::retry("the Azure cost query", policy, || {
                let result = run("az", &["rest", "--method", "post", "--url", &url, "--body", &body.to_string(), "-o", "json"]);
                match result { Err(why) if !why.contains("HTTP 429") => Ok(Err(why)), other => other.map(Ok) }
            }).map_err(|spent| spent.last).and_then(|settled| settled)
            .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())).and_then(|data| azure_total(&data));
        let resource = format!("{account}/blobServices/default");
        let metric = |name: &str, aggregation: &str| -> Result<(f64, String), String> {
            let text = run("az", &["monitor", "metrics", "list", "--resource", &resource, "--metric", name, "--interval", "P1D", "--start-time", &format!("{from}T00:00:00Z"), "--end-time", now, "--aggregation", aggregation, "-o", "json"])?;
            let data: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let points: Vec<(f64, &str)> = data["value"][0]["timeseries"].as_array().into_iter().flatten().flat_map(|series| series["data"].as_array().into_iter().flatten()).filter_map(|row| Some((row[aggregation.to_lowercase()].as_f64()?, row["timeStamp"].as_str()?))).collect();
            let latest = points.iter().max_by_key(|(_, time)| time).ok_or("Azure returned no timestamped metric samples")?;
            Ok((if aggregation == "Average" { latest.0 } else { points.iter().map(|(value, _)| value).sum() }, latest.1.to_string()))
        };
        let mut components = Vec::new();
        let mut usage = Vec::new();
        for (category, metric_name, aggregation, unit) in [("storage", "BlobCapacity", "Average", "bytes"), ("requests", "Transactions", "Total", "requests"), ("egress", "Egress", "Total", "bytes")] {
            let mut item = component(category, "Azure Monitor", "Cost Management total is authoritative; component billing split unavailable");
            match metric(metric_name, aggregation) {
                Ok((value, observed)) => { item = measured(item, value, unit, &observed); usage.push((category, value)); }
                Err(why) => item["reason"] = json!(why),
            }
            item["basis"] = json!(if category == "storage" { "latest-daily-average" } else { "month-to-date" });
            components.push(item);
        }
        let mut row = report("azure", AZURE_ACCOUNT, &format!("{from}T00:00:00Z"), now, components);
        for (category, value) in usage { if category != "requests" { row[if category == "storage" { "storedBytes" } else { "egressBytes" }] = json!(value); } }
        match billed {
            Ok((spend, currency)) => { row["ok"] = json!(true); row["source"] = json!("billed"); row["spend"] = json!(spend); row["currency"] = json!(currency); row["totalSource"] = json!("Azure Cost Management ActualCost, exact storage account"); row["reason"] = json!("Provider month-to-date billing may lag; collected timestamp is not an invoice finalization time"); }
            Err(why) => row["reason"] = json!(format!("Billing unavailable: {why}; metrics are independent usage observations")),
        }
        Ok(row)
    };
    attempt().unwrap_or_else(|why| unavailable("azure", AZURE_ACCOUNT, &why, now))
}

fn graphql(token: &str, query: &str) -> Result<Value, String> {
    let response = Request::post("https://api.cloudflare.com/client/v4/graphql").header("Authorization", &format!("Bearer {token}")).json(&json!({ "query": query })).timeout(TIMEOUT).send()?;
    if !response.ok() {
        return Err(format!("Cloudflare answered HTTP {}", response.status));
    }
    let data: Value = serde_json::from_str(&response.text()).map_err(|e| e.to_string())?;
    graphql_account(data)
}

fn r2_usage(token: &str, now: &str) -> Value {
    let attempt = || -> Result<Value, String> {
        let from = month_start()?;
        let query = format!("{{viewer{{accounts(filter:{{accountTag:\"{CLOUDFLARE_ACCOUNT}\"}}){{storage:r2StorageAdaptiveGroups(limit:10000,filter:{{date_geq:\"{}\"}},orderBy:[datetime_DESC]){{dimensions{{datetime bucketName}} max{{payloadSize metadataSize}}}} ops:r2OperationsAdaptiveGroups(limit:100,filter:{{date_geq:\"{from}\"}}){{dimensions{{actionType}} sum{{requests}}}} bandwidth:r2BandwidthUsageAdaptiveGroups(limit:1,filter:{{date_geq:\"{from}\"}}){{sum{{bytesDownload}}}}}}}}}}", &now[..10]);
        let account = graphql(token, &query)?;
        let storage = account["storage"].as_array().ok_or("Cloudflare omitted storage")?;
        if storage.is_empty() || storage.len() >= 10000 { return Err("Cloudflare storage samples absent or truncated".into()); }
        let mut buckets = std::collections::BTreeMap::new();
        for sample in storage {
            let bucket = sample["dimensions"]["bucketName"].as_str().ok_or("storage bucket dimension absent")?;
            let bytes = sample["max"]["payloadSize"].as_u64().ok_or("storage bytes absent")? + sample["max"]["metadataSize"].as_u64().ok_or("storage metadata absent")?;
            let observed = sample["dimensions"]["datetime"].as_str().ok_or("storage sample timestamp absent")?;
            buckets.entry(bucket).or_insert((bytes, observed));
        }
        let stored: u64 = buckets.values().map(|(bytes, _)| bytes).sum();
        let observed = buckets.values().map(|(_, time)| *time).min().ok_or("storage sample timestamp absent")?;
        let ops = account["ops"].as_array().ok_or("Cloudflare omitted operations")?;
        if ops.len() >= 100 { return Err("Cloudflare operation groups truncated".into()); }
        let (mut a, mut b) = (0u64, 0u64);
        let mut unknown = false;
        for row in ops {
            let count = row["sum"]["requests"].as_u64().ok_or("operation count absent")?;
            match row["dimensions"]["actionType"].as_str().ok_or("operation type absent")? {
                "PutObject" | "CopyObject" | "ListObjects" | "ListObjectsV2" | "ListBuckets" | "PutBucket" | "CreateBucket" | "CreateMultipartUpload" | "UploadPart" | "UploadPartCopy" | "CompleteMultipartUpload" | "PutBucketLifecycleConfiguration" | "ListMultipartUploads" | "ListParts" => a += count,
                "GetObject" | "HeadObject" | "HeadBucket" | "GetBucketLocation" | "GetBucketLifecycleConfiguration" => b += count,
                "DeleteObject" | "DeleteObjects" | "DeleteBucket" | "AbortMultipartUpload" => {},
                _ => unknown = true,
            }
        }
        let prices = Prices::committed();
        let price = &prices.providers["r2"];
        let storage_cost = prices.storage_list_cost("r2", (stored as f64 / GB - price.free.storage_gb).max(0.0).ceil()).ok_or("R2 price unavailable")?;
        let storage_item = estimate(measured(component("storage", "Cloudflare R2 GraphQL + shared price catalog", "Latest bucket snapshots projected for a full month; not elapsed GB-months"), stored as f64, "bytes", observed), storage_cost, "monthly-run-rate");
        let mut requests = measured(component("requests", "Cloudflare R2 GraphQL + shared price catalog", "Standard-class estimate; excludes contract rates and other storage classes"), (a + b) as f64, "classified-requests", now);
        if !unknown { requests = estimate(requests, ((a as f64 - price.free.class_a).max(0.0) / 1e6).ceil() * price.class_a_per_million + ((b as f64 - price.free.class_b).max(0.0) / 1e6).ceil() * price.class_b_per_million, "month-to-date"); }
        else { requests["reason"] = json!("Unclassified operation types prevent a complete request cost estimate"); }
        let mut egress = estimate(component("egress", "Cloudflare R2 pricing", "Egress is free; bandwidth analytics exclude transfers smaller than 100 KiB"), 0.0, "month-to-date");
        let downloaded = account["bandwidth"][0]["sum"]["bytesDownload"].as_u64();
        if let Some(bytes) = downloaded { egress = measured(egress, bytes as f64, "bytes-lower-bound", now); }
        let mut row = report("r2", "Cloudflare account, Standard estimates", &format!("{from}T00:00:00Z"), now, vec![storage_item, requests, egress]);
        row["storedBytes"] = json!(stored); row["egressBytes"] = json!(downloaded); row["classA"] = json!(a); row["classB"] = json!(b);
        row["freeTier"] = json!({"storageUsed": stored as f64 / GB / price.free.storage_gb, "classAUsed": a as f64 / price.free.class_a, "classBUsed": b as f64 / price.free.class_b});
        if !unknown { row["placementUsage"] = json!({"storedBytes":stored,"classA":a,"classB":b,"egressBytes":downloaded.unwrap_or(0)}); }
        Ok(row)
    };
    attempt().unwrap_or_else(|why| unavailable("r2", "Cloudflare account", &why, now))
}

fn r2(token: Option<String>, now: &str) -> Value {
    let Some(token) = token else { return unavailable("r2", "Cloudflare account", "CLOUDFLARE_COST_READ_TOKEN does not resolve", now) };
    std::thread::scope(|scope| {
        let billing = scope.spawn(|| r2_billing::collect(&token));
        let mut row = r2_usage(&token, now);
        match billing.join().expect("R2 billing collector") {
            Ok(bill) => r2_billing::record(&mut row, bill),
            Err(error) => row["reason"] = json!(format!("Rated R2 usage unavailable: {error}. {}", row["reason"].as_str().unwrap_or_default())),
        }
        row
    })
}

fn b2(credential: Option<String>, now: &str) -> Value {
    let Some(credential) = credential else { return unavailable("b2", BUCKET, "BLOB_S3_READ_CREDENTIAL_B2 does not resolve", now) };
    b2_report(b2::live_bytes(&credential), now)
}

fn b2_report(total: Result<u64, String>, now: &str) -> Value {
    let total = match total {
        Ok(bytes) => bytes,
        Err(reason) => return unavailable("b2", BUCKET, &reason, now),
    };
    let Some(cost) = Prices::committed().storage_list_cost("b2", total as f64 / GB) else {
        return unavailable("b2", BUCKET, "B2 price unavailable", now);
    };
    let storage = estimate(measured(component("storage", "B2 Native b2_list_file_names + shared price catalog", "Live-object snapshot only; excludes versions/multipart uploads and account-wide allowances"), total as f64, "bytes", now), cost, "monthly-run-rate");
    let requests = estimate(component("requests", "Backblaze B2 pricing", "Transactions are free; request counts unavailable without usage reports"), 0.0, "month-to-date");
    let egress = component("egress", "Backblaze usage reports", "Bucket-scoped object key does not supply billing-account usage reports; egress and 3x allowance consumption unknown");
    let mut row = report("b2", BUCKET, &format!("{}-01T00:00:00Z", &now[..7]), now, vec![storage, requests, egress]);
    row["storedBytes"] = json!(total);
    row
}

fn postgres(provider: &str, uri: Option<String>, now: &str) -> Value {
    let reason = if provider == "supabase" { "Database credential cannot read compute/egress billing; Supabase management PAT is intentionally excluded from CI" } else { "Database credential cannot read compute/egress billing; no CI Neon management credential (Free plans also exclude consumption API)" };
    let mut row = unavailable(provider, "CI database only", reason, now);
    let Some(uri) = uri else { row["reason"] = json!("Database credential does not resolve"); return row };
    let output = waits::output(Command::new("psql").args(["--no-psqlrc", "-qAt", "-v", "ON_ERROR_STOP=1", "--dbname", &uri, "-c", "BEGIN READ ONLY", "-c", "SET LOCAL statement_timeout='8s'", "-c", "SELECT pg_database_size(current_database())", "-c", "COMMIT"])
        .env("PGCONNECT_TIMEOUT", "8").env_remove("PGOPTIONS").stdin(Stdio::null()), Duration::from_secs(12));
    match output {
        Ok(out) if out.status.success() => match String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
            Ok(bytes) => {
                row["ok"] = json!(true); row["storedBytes"] = json!(bytes);
                row["components"][1] = measured(component("storage", "Postgres pg_database_size(current_database())", "Current database bytes only; not provisioned disk, backups, history storage, or a monthly bill"), bytes as f64, "bytes", now);
                row["components"][1]["basis"] = json!("snapshot");
            }
            Err(_) => row["reason"] = json!("Postgres returned no valid database size"),
        },
        _ => row["reason"] = json!("Postgres size query unavailable (connection, permission, or 12-second deadline)"),
    }
    row
}

/// `wf ci cost`: prints `{ok, schemaVersion, generatedAt, providers: [...]}`. Exit 0 whatever a provider said.
pub fn run_verb(args: &[String]) -> Option<i32> {
    let publish = match args {
        [] => None,
        [flag, secret] if flag == "--publish" => Some(secret.as_str()),
        _ => {
            wf_kit::wf_err!("wf ci cost takes no arguments, or --publish <SECRET>");
            return Some(2);
        }
    };
    let now = match run("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]) { Ok(now) => now, Err(why) => { wf_kit::wf_err!("wf ci cost: {why}"); return Some(1); } };
    let vault = secrets::load_values(&["CLOUDFLARE_COST_READ_TOKEN", "BLOB_S3_READ_CREDENTIAL_B2", "SUPABASE_DB_URL", "NEON_DATABASE_URL"]);
    let value = |key| vault.get(key).cloned().flatten();
    let providers = std::thread::scope(|scope| {
        let azure = scope.spawn(|| azure(&now));
        let r2 = scope.spawn(|| r2(value("CLOUDFLARE_COST_READ_TOKEN"), &now));
        let b2 = scope.spawn(|| b2(value("BLOB_S3_READ_CREDENTIAL_B2"), &now));
        let supabase = scope.spawn(|| postgres("supabase", value("SUPABASE_DB_URL"), &now));
        let neon = scope.spawn(|| postgres("neon", value("NEON_DATABASE_URL"), &now));
        [azure, r2, b2, supabase, neon].into_iter().map(|job| job.join().expect("cost collector thread")).collect::<Vec<_>>()
    });
    let providers: Vec<Value> = providers.into_iter().map(|mut row| {
        let provider = row["provider"].as_str().unwrap_or_default().to_string();
        attach_rates(&mut row, &provider);
        row
    }).collect();
    let mut snapshot = json!({"ok": true, "schemaVersion": 1, "generatedAt": now, "providers": providers});
    snapshot["placement"] = blob_cache::placement::placement_snapshot(&snapshot);
    if let Some(secret) = publish {
        let over = blob_cache::placement::over_budget(&snapshot);
        // only a provider whose billing was read gets a verdict: an unreadable one keeps the last published row (and goes stale after three days)
        let verdicts: Vec<(String, bool)> = snapshot["providers"].as_array().into_iter().flatten()
            .filter(|p| p["source"] == "billed" && p["spend"].is_number())
            .filter_map(|p| p["provider"].as_str()).map(|p| (p.to_string(), over.iter().any(|o| o == p))).collect();
        match wf_bucket::ci_pg::publish_budget(secret, &now, &verdicts) {
            Ok(()) => snapshot["budget"] = json!({"published": secret, "over": over}),
            Err(why) => snapshot["budget"] = json!({"published": null, "error": why}),
        }
    }
    println!("{snapshot}");
    Some(0)
}
