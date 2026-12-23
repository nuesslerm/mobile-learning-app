use cli_http::Request;
use crate::domain::costs::{component, measured};
use crate::domain::r2_billing::{r2_rated_billing, R2RatedBilling, R2RatedComponent};
use blob_cache::placement::Prices;
use serde_json::{json, Value};
use super::{CLOUDFLARE_ACCOUNT, TIMEOUT};

const SOURCE: &str = "Cloudflare Billable Usage V1, rated R2 line items";
const BASIS: &str = "billing-cycle-to-date";

fn get(token: &str, suffix: &str) -> Result<Value, String> {
    let url = format!("https://api.cloudflare.com/client/v4/accounts/{CLOUDFLARE_ACCOUNT}/billable-usage{suffix}");
    let response = Request::get(&url).header("Authorization", &format!("Bearer {token}")).timeout(TIMEOUT).send()?;
    if !response.ok() {
        return Err(format!("Cloudflare billing answered HTTP {}", response.status));
    }
    serde_json::from_str(&response.text()).map_err(|_| "Cloudflare returned invalid billing JSON".into())
}

pub(super) fn collect(token: &str) -> Result<R2RatedBilling, String> {
    std::thread::scope(|scope| {
        let coverage = scope.spawn(|| get(token, "/info"));
        let usage = get(token, "");
        let info = coverage.join().map_err(|_| "Cloudflare billing coverage collector failed")?;
        r2_rated_billing(&usage?, &info?)
    })
}

fn rated_component(category: &str, currency: &str, rated: &R2RatedComponent, unit: &str) -> Value {
    let mut item = measured(component(category, SOURCE, ""), rated.usage, unit, &rated.rated_through);
    item["amount"] = json!(rated.spend);
    item["basis"] = json!(BASIS);
    item["currency"] = json!(currency);
    item["status"] = json!("actual");
    item
}

pub(super) fn record(row: &mut Value, bill: R2RatedBilling) {
    row["ok"] = json!(true);
    row["source"] = json!("billed");
    row["spend"] = json!(bill.spend);
    row["currency"] = json!(bill.currency);
    row["scope"] = json!("All Cloudflare R2 usage on the account");
    row["totalSource"] = json!(SOURCE);
    row["period"] = json!({"start": bill.period_start, "end": bill.period_end, "basis": BASIS});
    row["reason"] = json!(if bill.unclassified_rows > 0 {
        format!("Rated through {}. The total includes R2 line items outside the displayed components.", bill.rated_through)
    } else {
        format!("Rated through {}. Each component shows its latest covered time.", bill.rated_through)
    });
    let price = &Prices::committed().providers["r2"];
    let mut shares = serde_json::Map::new();
    let mut evidence = Vec::new();
    for (name, meter, value, unit, allowance) in [
        ("storage", "storageUsed", bill.storage, "GB-month", price.free.storage_gb),
        ("class-a", "classAUsed", bill.class_a, "requests", price.free.class_a),
        ("class-b", "classBUsed", bill.class_b, "requests", price.free.class_b),
    ] {
        if let Some(value) = value {
            shares.insert(meter.into(), json!(value.usage / allowance));
            evidence.push(rated_component(name, &bill.currency, &value, unit));
        } else {
            evidence.push(component(name, SOURCE, "No rated usage rows for this component"));
        }
    }
    if let Some(egress) = row["components"].as_array().into_iter().flatten().find(|item| item["category"] == "egress") {
        evidence.push(egress.clone());
    }
    row["freeTier"] = Value::Object(shares);
    row["components"] = Value::Array(evidence);
}
