use serde_json::{json, Value};

pub fn component(category: &str, source: &str, reason: &str) -> Value {
    json!({"category": category, "status": "unavailable", "amount": null, "currency": "USD", "source": source, "reason": reason, "usage": null})
}

pub fn measured(mut item: Value, value: f64, unit: &str, observed_at: &str) -> Value {
    item["usage"] = json!({"value": value, "unit": unit, "status": "actual", "observedAt": observed_at});
    item
}

pub fn estimate(mut item: Value, amount: f64, basis: &str) -> Value {
    item["status"] = json!("estimate");
    item["amount"] = json!(amount);
    item["basis"] = json!(basis);
    item
}

pub fn report(provider: &str, scope: &str, from: &str, to: &str, components: Vec<Value>) -> Value {
    let ok = components.iter().any(|c| c["amount"].is_number() || c["usage"].is_object());
    json!({"provider": provider, "ok": ok, "source": "estimate", "currency": "USD", "spend": null,
        "scope": scope, "period": {"start": from, "end": to, "basis": "month-to-date"}, "observedAt": to,
        "reason": "Total unavailable: components have incomplete coverage or different periods", "components": components,
        "storedBytes": null, "egressBytes": null, "placementUsage": null})
}

pub fn graphql_account(data: Value) -> Result<Value, String> {
    if data["errors"].as_array().is_some_and(|errors| !errors.is_empty()) {
        return Err("Cloudflare GraphQL returned errors; usage is unavailable".into());
    }
    data["data"]["viewer"]["accounts"].as_array().and_then(|accounts| accounts.first()).cloned().ok_or_else(|| "Cloudflare returned no account".into())
}

pub fn azure_total(data: &Value) -> Result<(f64, String), String> {
    let columns = data["properties"]["columns"].as_array().ok_or("Azure omitted cost columns")?;
    let index = |names: &[&str]| columns.iter().position(|c| names.iter().any(|name| c["name"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(name))));
    let amount = index(&["Cost", "PreTaxCost", "CostInBillingCurrency"]).ok_or("Azure omitted cost column")?;
    let currency = index(&["Currency", "BillingCurrency"]).ok_or("Azure omitted currency column")?;
    let rows = data["properties"]["rows"].as_array().ok_or("Azure omitted cost rows")?;
    let mut total = 0.0;
    let mut unit = None;
    for row in rows {
        total += row[amount].as_f64().filter(|v| v.is_finite()).ok_or("Azure returned invalid cost")?;
        let next = row[currency].as_str().ok_or("Azure returned no currency")?;
        if unit.is_some_and(|old| old != next) { return Err("Azure returned mixed currencies".into()); }
        unit = Some(next);
    }
    Ok((total, unit.ok_or("Azure returned no billing rows; zero spend is unconfirmed")?.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_snapshot_and_monthly_estimates_when_reported_then_they_are_not_a_month_to_date_bill() {
        // Given a current storage snapshot and a projected monthly storage cost
        let storage = estimate(measured(component("storage", "listing", "excludes shared allowances"), 42.0, "bytes", "now"), 0.01, "monthly-run-rate");
        // When joined with unknown egress
        let report = report("b2", "bucket", "start", "now", vec![storage, component("egress", "none", "no usage report access")]);
        // Then the partial measurements remain available without inventing a total
        assert_eq!(report["ok"], true);
        assert_eq!(report["spend"], Value::Null);
        assert_eq!(report["components"][0]["amount"], 0.01);
        assert_eq!(report["components"][1]["amount"], Value::Null);
    }

    #[test]
    fn given_reordered_actual_billing_columns_when_read_then_currency_is_preserved_and_missing_data_is_not_zero() {
        // Given Azure rows whose column order differs from the original collector's assumption
        let rows = json!({"properties":{"columns":[{"name":"Currency"},{"name":"Cost"}],"rows":[["EUR",2.5],["EUR",1.0]]}});
        // When interpreted, Then actual amounts are read by column name
        assert_eq!(azure_total(&rows), Ok((3.5, "EUR".into())));
        assert!(azure_total(&json!({"properties":{"columns":[],"rows":[]}})).is_err());
    }
    #[test]
    fn given_http_success_with_graphql_errors_when_read_then_usage_is_unavailable_not_zero() {
        // Given an HTTP 200 response carrying a query error
        let response = json!({"data":null,"errors":[{"message":"invalid dimension"}]});
        // When the collector reads it, Then it rejects the missing evidence
        assert!(graphql_account(response).is_err());
        assert!(graphql_account(json!({"data":{"viewer":{"accounts":[]}}})).is_err());
    }

    #[test]
    fn given_billing_rows_in_different_currencies_when_totalled_then_they_are_not_added() {
        // Given billing rows in two currencies
        let rows = json!({"properties":{"columns":[{"name":"Cost"},{"name":"Currency"}],"rows":[[2,"USD"],[1,"EUR"]]}});
        // When totalled, Then conversion cannot be silently assumed
        assert!(azure_total(&rows).is_err());
    }

}
