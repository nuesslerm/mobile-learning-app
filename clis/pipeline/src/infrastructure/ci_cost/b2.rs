use super::store;
use cli_http::Request;
use serde_json::Value;
use std::time::{Duration, Instant};

const AUTH_URL: &str = "https://api.backblazeb2.com/b2api/v4/b2_authorize_account";
const SCAN_BUDGET: Duration = Duration::from_secs(20);
const MAX_PAGES: usize = 64;
const PAGE_SIZE: usize = 10_000;
const MAX_PAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_AUTH_BYTES: usize = 64 * 1024;

struct StorageApi<'a> {
    origin: &'a str,
    token: &'a str,
    bucket: &'a str,
}

fn storage_api(auth: &Value) -> Result<StorageApi<'_>, String> {
    let storage = &auth["apiInfo"]["storageApi"];
    let origin = storage["apiUrl"].as_str().filter(|url| {
        url.strip_prefix("https://api")
            .and_then(|rest| rest.strip_suffix(".backblazeb2.com"))
            .is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
    }).ok_or("B2 returned an unexpected storage API origin")?;
    let allowed = &storage["allowed"];
    let can_list = allowed["capabilities"].as_array().is_some_and(|caps| caps.iter().any(|cap| cap == "listFiles"));
    let unrestricted_prefix = matches!(allowed.get("namePrefix"), None | Some(Value::Null))
        || allowed["namePrefix"].as_str() == Some("");
    if !can_list || !unrestricted_prefix {
        return Err("B2 key cannot list the whole cache bucket".into());
    }
    let scope = allowed["buckets"].as_array().ok_or("B2 key has no cache bucket restriction")?;
    let [bucket] = scope.as_slice() else {
        return Err("B2 key must be restricted to the cache bucket".into());
    };
    if bucket["name"] != store("b2").container.as_str() {
        return Err("B2 key is restricted to a different bucket".into());
    }
    let bucket = bucket["id"].as_str().filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .ok_or("B2 did not return a valid cache bucket ID")?;
    let token = auth["authorizationToken"].as_str().filter(|token| !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_graphic()))
        .ok_or("B2 did not return a usable authorization token")?;
    Ok(StorageApi { origin, token, bucket })
}

fn remaining(deadline: Instant) -> Result<Duration, String> {
    deadline.checked_duration_since(Instant::now()).filter(|time| !time.is_zero())
        .ok_or_else(|| "B2 listing exceeded its time budget; snapshot incomplete".into())
}

fn read_json(request: Request, deadline: Instant, max_bytes: usize, operation: &str) -> Result<Value, String> {
    let response = request.timeout(remaining(deadline)?).send().map_err(|_| format!("B2 {operation} request failed or timed out"))?;
    if !response.ok() {
        return Err(format!("B2 {operation} returned HTTP {}", response.status));
    }
    if response.body.len() > max_bytes {
        return Err(format!("B2 {operation} response exceeded its size limit"));
    }
    serde_json::from_slice(&response.body).map_err(|_| format!("B2 {operation} returned invalid JSON"))
}

fn sum_listing(bucket: &str, page_limit: usize, mut fetch: impl FnMut(Option<&str>) -> Result<Value, String>) -> Result<u64, String> {
    let mut total = 0u64;
    let mut cursor = None::<String>;
    for _ in 0..page_limit {
        let page = fetch(cursor.as_deref())?;
        let files = page["files"].as_array().filter(|files| files.len() <= PAGE_SIZE)
            .ok_or("B2 did not return a bounded file list")?;
        let mut last = None::<&str>;
        for file in files {
            let name = file["fileName"].as_str().filter(|name| !name.is_empty()).ok_or("B2 returned a file without a name")?;
            if file["bucketId"] != bucket || file["action"] != "upload" {
                return Err("B2 returned an unexpected file entry".into());
            }
            if cursor.as_deref().is_some_and(|start| name < start) || last.is_some_and(|prior| name <= prior) {
                return Err("B2 returned an out-of-order file list".into());
            }
            let bytes = file["contentLength"].as_u64().ok_or("B2 returned an invalid object size")?;
            total = total.checked_add(bytes).ok_or("B2 object sizes overflowed the snapshot total")?;
            last = Some(name);
        }
        match page.get("nextFileName") {
            Some(Value::Null) => return Ok(total),
            Some(Value::String(next)) if !next.is_empty()
                && cursor.as_ref().is_none_or(|start| next > start)
                && last.is_none_or(|prior| next.as_str() > prior) => cursor = Some(next.clone()),
            _ => return Err("B2 returned an invalid continuation; snapshot incomplete".into()),
        }
    }
    Err("B2 listing exceeded its page budget; snapshot incomplete".into())
}

pub(super) fn live_bytes(credential: &str) -> Result<u64, String> {
    let (key, secret) = credential.split_once(':').filter(|(key, secret)| !key.is_empty() && !secret.is_empty())
        .ok_or("B2 credential does not contain an application key pair")?;
    let deadline = Instant::now() + SCAN_BUDGET;
    let auth = read_json(Request::get(AUTH_URL).basic_auth(key, secret), deadline, MAX_AUTH_BYTES, "authorization")?;
    let api = storage_api(&auth)?;
    let base = format!("{}/b2api/v4/b2_list_file_names?bucketId={}&maxFileCount={PAGE_SIZE}", api.origin, api.bucket);
    let total = sum_listing(api.bucket, MAX_PAGES, |cursor| {
        let url = match cursor {
            Some(name) => format!("{base}&startFileName={}", cli_http::encode_uri_component(name)),
            None => base.clone(),
        };
        read_json(Request::get(&url).header("Authorization", api.token), deadline, MAX_PAGE_BYTES, "listing")
    })?;
    remaining(deadline)?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn auth() -> Value {
        json!({
            "authorizationToken": "fixture",
            "apiInfo": {"storageApi": {
                "apiUrl": "https://api123.backblazeb2.com",
                "allowed": {"buckets": [{"id":"bucket1","name":store("b2").container}], "namePrefix":null,"capabilities":["listFiles"]}
            }}
        })
    }

    fn file(name: &str, size: u64) -> Value {
        json!({"fileName":name,"contentLength":size,"bucketId":"bucket1","action":"upload"})
    }

    #[test]
    fn given_a_bucket_scoped_key_when_authorized_then_only_a_backblaze_origin_can_receive_its_token() {
        let data = auth();
        let api = storage_api(&data).unwrap();
        assert_eq!((api.origin, api.bucket), ("https://api123.backblazeb2.com", "bucket1"));
        for origin in ["http://api123.backblazeb2.com", "https://api123.backblazeb2.com.evil.example", "https://api123.backblazeb2.com@evil.example"] {
            let mut data = auth();
            data["apiInfo"]["storageApi"]["apiUrl"] = json!(origin);
            assert!(storage_api(&data).is_err());
        }
        for (field, value) in [("namePrefix", json!("compiles/")), ("buckets", Value::Null), ("capabilities", json!(["readFiles"])), ("buckets", json!([{"id":"other","name":"wrong"}]))] {
            let mut data = auth();
            data["apiInfo"]["storageApi"]["allowed"][field] = value;
            assert!(storage_api(&data).is_err());
        }
    }

    #[test]
    fn given_two_pages_when_the_native_cursor_is_exhausted_then_all_live_bytes_are_counted_once() {
        let total = sum_listing("bucket1", 2, |cursor| match cursor {
            None => Ok(json!({"files":[file("a",4),file("b",2)], "nextFileName":"c?+"})),
            Some("c?+") => Ok(json!({"files":[file("c?+",34)], "nextFileName":null})),
            _ => panic!("unexpected listing cursor"),
        });
        assert_eq!(total, Ok(40));
        assert_eq!(sum_listing("bucket1", 1, |_| Ok(json!({"files":[], "nextFileName":null}))), Ok(0));
    }

    #[test]
    fn given_a_failed_or_malformed_page_when_reporting_cost_then_no_partial_bytes_are_published() {
        let corrupt_pages = [
            json!({"files":[file("b", 20)]}),
            json!({"files":[file("b", 20)],"nextFileName":"b"}),
            json!({"files":[file("a", 20)],"nextFileName":null}),
            json!({"files":[{"fileName":"b","contentLength":-1,"bucketId":"bucket1","action":"upload"}],"nextFileName":null}),
            json!({"files":[{"fileName":"b","contentLength":1,"bucketId":"other","action":"upload"}],"nextFileName":null}),
        ];
        let failed_pages = corrupt_pages.into_iter().map(Ok).chain(std::iter::once(Err("B2 listing timed out".into())));
        for failed in failed_pages {
            let total = sum_listing("bucket1", 2, |cursor| match cursor {
                None => Ok(json!({"files":[file("a", 5)],"nextFileName":"b"})),
                Some("b") => failed.clone(),
                _ => panic!("unexpected cursor"),
            });
            let row = super::super::b2_report(total, "2026-12-17T00:00:00Z");
            assert_eq!(row["ok"], false);
            assert_eq!(row["storedBytes"], Value::Null);
            assert_eq!(row["components"][0]["usage"], Value::Null);
        }
        let cap = sum_listing("bucket1", 1, |_| Ok(json!({"files":[file("a", 5)], "nextFileName":"b"})));
        assert!(cap.is_err());
    }
}
