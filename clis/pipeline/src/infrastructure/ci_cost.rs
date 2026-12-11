//! `wf ci cost`: what the three build-cache providers cost this month, as one JSON line (`costs.v1.json` on the CI dashboard).
//! Azure is the billed amount of Cost Management. R2 is Cloudflare's own usage (GraphQL analytics) priced at list price above the free
//! tier. B2 has no billing API, so it is the bucket's size priced the same way and says `estimate`. A provider that cannot be read
//! reports its reason and never fails the run: the exit code is 0.
use cli_http::Request;
use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::time::Duration;

const GB: f64 = 1e9;
const R2_FREE_STORAGE_GB: f64 = 10.0;
const R2_FREE_CLASS_A: f64 = 1e6;
const R2_FREE_CLASS_B: f64 = 1e7;
const B2_FREE_STORAGE_GB: f64 = 10.0;
const CLOUDFLARE_ACCOUNT: &str = "93139439d2cb4fccc37162d404fd4160";
const AZURE_ACCOUNT: &str = "mybuildcache2026";
const AZURE_GROUP: &str = "rg-build-cache";
const B2_ENDPOINT: &str = "https://s3.eu-central-003.backblazeb2.com";
const B2_REGION: &str = "eu-central-003";
const BUCKET: &str = "mla-sccache";
const TIMEOUT: Duration = Duration::from_secs(30);

/// R2's standard-class usage in the month.
pub(crate) struct R2Usage {
    pub stored_bytes: u64,
    pub class_a: u64,
    pub class_b: u64,
}

/// List-price USD for the usage above the free tier: $0.015 per GB-month, $4.50 per million Class A, $0.36 per million Class B. Egress is free.
pub(crate) fn r2_cost_usd(usage: &R2Usage) -> f64 {
    let storage = (usage.stored_bytes as f64 / GB - R2_FREE_STORAGE_GB).max(0.0) * 0.015;
    let class_a = (usage.class_a as f64 - R2_FREE_CLASS_A).max(0.0) / 1e6 * 4.5;
    let class_b = (usage.class_b as f64 - R2_FREE_CLASS_B).max(0.0) / 1e6 * 0.36;
    storage + class_a + class_b
}

/// USD for B2's storage above the free 10 GB at $6 per TB-month; downloads up to three times the stored bytes are free.
pub(crate) fn b2_cost_usd(stored_bytes: u64) -> f64 {
    (stored_bytes as f64 / GB - B2_FREE_STORAGE_GB).max(0.0) * 0.006
}

/// Share of the free storage tier in use, 0.0 to beyond 1.0.
fn headroom(used_bytes: u64, free_gb: f64) -> f64 {
    used_bytes as f64 / GB / free_gb
}

fn unavailable(provider: &str, reason: impl Into<String>) -> Value {
    json!({ "provider": provider, "ok": false, "reason": reason.into() })
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("failed")))
    }
}

/// Cost Management answers 429 after a burst of queries; the second and third tries wait it out.
fn run_patient(program: &str, args: &[&str]) -> Result<String, String> {
    let policy = waits::Backoff { first: Duration::from_secs(20), longest: Duration::from_secs(40), attempts: 3 };
    let ran = waits::retry("Cost Management answers without a 429", policy, || match run(program, args) {
        Err(reason) if reason.contains("Too Many Requests") => Err(reason),
        other => Ok(other),
    });
    ran.unwrap_or_else(|spent| Err(spent.last))
}

fn month_start() -> Result<String, String> {
    run("date", &["-u", "+%Y-%m-01"])
}

fn azure() -> Value {
    let attempt = || -> Result<Value, String> {
        let from = month_start()?;
        let sub = run("az", &["account", "show", "--query", "id", "-o", "tsv"])?;
        let url = format!("https://management.azure.com/subscriptions/{sub}/providers/Microsoft.CostManagement/query?api-version=2023-11-01");
        let body = json!({ "type": "ActualCost", "timeframe": "MonthToDate", "dataset": { "granularity": "None",
            "aggregation": { "cost": { "name": "Cost", "function": "Sum" } },
            "filter": { "dimensions": { "name": "ResourceGroupName", "operator": "In", "values": [AZURE_GROUP] } },
            "grouping": [{ "type": "Dimension", "name": "MeterCategory" }] } });
        let text = run_patient("az", &["rest", "--method", "post", "--url", &url, "--body", &body.to_string(), "-o", "json"])?;
        let rows = serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())?["properties"]["rows"].as_array().cloned().unwrap_or_default();
        let spend: f64 = rows.iter().filter_map(|r| r[0].as_f64()).sum();
        let currency = rows.first().and_then(|r| r.get(2)).and_then(Value::as_str).unwrap_or("EUR").to_string();
        let resource = format!("/subscriptions/{sub}/resourceGroups/{AZURE_GROUP}/providers/Microsoft.Storage/storageAccounts/{AZURE_ACCOUNT}/blobServices/default");
        let now = run("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])?;
        let metric = |name: &str, aggregation: &str| -> Result<Vec<f64>, String> {
            let text = run("az", &["monitor", "metrics", "list", "--resource", &resource, "--metric", name, "--interval", "P1D", "--start-time", &format!("{from}T00:00:00Z"), "--end-time", &now, "--aggregation", aggregation, "-o", "json"])?;
            let key = aggregation.to_lowercase();
            let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            Ok(v["value"][0]["timeseries"][0]["data"].as_array().map(|d| d.iter().filter_map(|p| p[&key].as_f64()).collect()).unwrap_or_default())
        };
        let egress: f64 = metric("Egress", "Total")?.iter().sum();
        let stored = metric("BlobCapacity", "Average")?.last().copied().unwrap_or(0.0);
        Ok(json!({ "provider": "azure", "ok": true, "source": "billed", "currency": currency, "spend": spend, "storedBytes": stored as u64, "egressBytes": egress as u64, "since": from }))
    };
    attempt().unwrap_or_else(|reason| unavailable("azure", reason))
}

fn graphql(token: &str, query: &str) -> Result<Value, String> {
    let response = Request::post("https://api.cloudflare.com/client/v4/graphql").header("Authorization", &format!("Bearer {token}")).json(&json!({ "query": query })).timeout(TIMEOUT).send()?;
    if !response.ok() {
        return Err(format!("Cloudflare answered HTTP {}", response.status));
    }
    serde_json::from_str(&response.text()).map_err(|e| e.to_string())
}

fn r2(token: Option<String>) -> Value {
    let Some(token) = token else { return unavailable("r2", "CLOUDFLARE_COST_READ_TOKEN does not resolve") };
    let attempt = || -> Result<Value, String> {
        let from = month_start()?;
        let query = format!(
            "{{viewer{{accounts(filter:{{accountTag:\"{CLOUDFLARE_ACCOUNT}\"}}){{storage:r2StorageAdaptiveGroups(limit:1,filter:{{date_geq:\"{from}\"}},orderBy:[datetime_DESC]){{max{{payloadSize metadataSize}}}} ops:r2OperationsAdaptiveGroups(limit:100,filter:{{date_geq:\"{from}\"}}){{dimensions{{actionType}} sum{{requests}}}}}}}}}}"
        );
        let data = graphql(&token, &query)?;
        let account = &data["data"]["viewer"]["accounts"][0];
        let stored = account["storage"][0]["max"]["payloadSize"].as_u64().unwrap_or(0) + account["storage"][0]["max"]["metadataSize"].as_u64().unwrap_or(0);
        let class_a_actions = ["PutObject", "CopyObject", "ListObjects", "ListObjectsV2", "ListBuckets", "CreateMultipartUpload", "UploadPart", "CompleteMultipartUpload", "PutBucketLifecycleConfiguration"];
        let (mut a, mut b) = (0u64, 0u64);
        for row in account["ops"].as_array().cloned().unwrap_or_default() {
            let requests = row["sum"]["requests"].as_u64().unwrap_or(0);
            if class_a_actions.contains(&row["dimensions"]["actionType"].as_str().unwrap_or_default()) { a += requests } else { b += requests }
        }
        let usage = R2Usage { stored_bytes: stored, class_a: a, class_b: b };
        Ok(json!({ "provider": "r2", "ok": true, "source": "usage-at-list-price", "currency": "USD", "spend": r2_cost_usd(&usage), "storedBytes": stored,
            "classA": a, "classB": b, "egressBytes": 0, "freeTier": { "storageUsed": headroom(stored, R2_FREE_STORAGE_GB), "classAUsed": a as f64 / R2_FREE_CLASS_A, "classBUsed": b as f64 / R2_FREE_CLASS_B }, "since": from }))
    };
    attempt().unwrap_or_else(|reason| unavailable("r2", reason))
}

/// The bucket's byte size from the S3 listing: `curl --aws-sigv4` signs the request, the pairs are `ACCESS:SECRET`.
fn b2(credential: Option<String>) -> Value {
    let Some(credential) = credential else { return unavailable("b2", "BLOB_S3_READ_CREDENTIAL_B2 does not resolve") };
    let attempt = || -> Result<Value, String> {
        let (mut total, mut token) = (0u64, String::new());
        loop {
            let mut url = format!("{B2_ENDPOINT}/{BUCKET}?list-type=2");
            if !token.is_empty() {
                url.push_str(&format!("&continuation-token={}", cli_http::encode_uri_component(&token)));
            }
            let xml = run("curl", &["-sf", "--max-time", "30", "--aws-sigv4", &format!("aws:amz:{B2_REGION}:s3"), "--user", &credential, &url])?;
            total += xml.split("<Size>").skip(1).filter_map(|part| part.split('<').next()?.parse::<u64>().ok()).sum::<u64>();
            match xml.split("<NextContinuationToken>").nth(1).and_then(|part| part.split('<').next()) {
                Some(next) if xml.contains("<IsTruncated>true") => token = next.to_string(),
                _ => break,
            }
        }
        Ok(json!({ "provider": "b2", "ok": true, "source": "estimate", "currency": "USD", "spend": b2_cost_usd(total), "storedBytes": total, "egressBytes": null,
            "freeTier": { "storageUsed": headroom(total, B2_FREE_STORAGE_GB) } }))
    };
    attempt().unwrap_or_else(|reason| unavailable("b2", reason))
}

/// `wf ci cost`: prints `{ok, schemaVersion, generatedAt, providers: [...]}`. Exit 0 whatever a provider said.
pub fn run_verb(args: &[String]) -> Option<i32> {
    if !args.is_empty() {
        wf_kit::wf_err!("wf ci cost takes no arguments");
        return Some(2);
    }
    let vault = secrets::load_values(&["CLOUDFLARE_COST_READ_TOKEN", "BLOB_S3_READ_CREDENTIAL_B2"]);
    let (token, credential) = (vault.get("CLOUDFLARE_COST_READ_TOKEN").cloned().flatten(), vault.get("BLOB_S3_READ_CREDENTIAL_B2").cloned().flatten());
    let providers = vec![azure(), r2(token), b2(credential)];
    println!("{}", json!({ "ok": true, "schemaVersion": 1, "generatedAt": run("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]).unwrap_or_default(), "providers": providers }));
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_usage_inside_the_free_tier_when_priced_then_r2_costs_nothing() {
        let usage = R2Usage { stored_bytes: 9_000_000_000, class_a: 900_000, class_b: 9_000_000 };

        assert_eq!(r2_cost_usd(&usage), 0.0);
    }

    #[test]
    fn given_usage_past_every_free_limit_when_priced_then_each_part_bills_only_its_excess() {
        let usage = R2Usage { stored_bytes: 110_000_000_000, class_a: 2_000_000, class_b: 20_000_000 };

        let cost = r2_cost_usd(&usage);

        assert!((cost - (100.0 * 0.015 + 4.5 + 10.0 * 0.36)).abs() < 1e-9, "{cost}");
    }

    #[test]
    fn given_b2_storage_when_priced_then_ten_gb_are_free_and_the_rest_is_six_dollars_a_terabyte() {
        assert_eq!(b2_cost_usd(10_000_000_000), 0.0);
        assert!((b2_cost_usd(1_010_000_000_000) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn given_a_provider_that_cannot_be_read_when_reported_then_it_carries_its_reason_and_ok_false() {
        let v = unavailable("r2", "no token");

        assert_eq!((v["provider"].as_str(), v["ok"].as_bool(), v["reason"].as_str()), (Some("r2"), Some(false), Some("no token")));
    }
}
