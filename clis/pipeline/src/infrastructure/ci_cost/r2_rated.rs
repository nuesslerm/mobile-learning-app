use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq)]
pub(crate) struct R2RatedBilling {
    pub(crate) currency: String,
    pub(crate) period_start: String,
    pub(crate) period_end: String,
    pub(crate) rated_through: String,
    pub(crate) spend: f64,
    pub(crate) storage: Option<R2RatedComponent>,
    pub(crate) class_a: Option<R2RatedComponent>,
    pub(crate) class_b: Option<R2RatedComponent>,
    pub(crate) unclassified_rows: usize,
}

#[derive(Debug, PartialEq)]
pub(crate) struct R2RatedComponent {
    pub(crate) usage: f64,
    pub(crate) spend: f64,
    pub(crate) first_day: String,
    pub(crate) rated_through: String,
}

pub(crate) fn graphql_account(data: Value) -> Result<Value, String> {
    if data["errors"].as_array().is_some_and(|errors| !errors.is_empty()) {
        return Err("Cloudflare GraphQL returned errors; usage is unavailable".into());
    }
    data["data"]["viewer"]["accounts"].as_array().and_then(|accounts| accounts.first()).cloned().ok_or_else(|| "Cloudflare returned no account".into())
}

fn result(envelope: &Value) -> Result<&Value, String> {
    let clear = match envelope.get("errors") {
        Some(Value::Null) => true,
        Some(Value::Array(rows)) => rows.is_empty(),
        _ => false,
    };
    if envelope["success"] != true || !clear {
        return Err("Cloudflare billing response is incomplete or reports errors".into());
    }
    envelope
        .get("result")
        .ok_or_else(|| "Cloudflare omitted the billing result".into())
}

fn text<'a>(row: &'a Value, field: &str) -> Result<&'a str, String> {
    row[field]
        .as_str()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("Cloudflare billing is missing {field}"))
}

fn timestamp<'a>(row: &'a Value, field: &str) -> Result<&'a str, String> {
    const UTC_SECONDS: &[u8] = b"0000-00-00T00:00:00Z";
    let value = text(row, field)?;
    if value.len() != UTC_SECONDS.len()
        || !value.bytes().zip(UTC_SECONDS).all(|(byte, expected)| {
            if *expected == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == *expected
            }
        })
    {
        return Err(format!(
            "Cloudflare billing returned an invalid UTC timestamp for {field}"
        ));
    }
    Ok(value)
}

fn number(row: &Value, field: &str) -> Result<f64, String> {
    row[field]
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("Cloudflare billing returned an invalid {field}"))
}

fn add(left: f64, right: f64) -> Result<f64, String> {
    let total = left + right;
    if total.is_finite() {
        Ok(total)
    } else {
        Err("Cloudflare billing total overflowed".into())
    }
}

fn charge_family(name: &str, family: &str, included: &str) -> bool {
    name == family || name.strip_prefix(family) == Some(included)
}

pub(crate) fn r2_rated_billing(usage: &Value, info: &Value) -> Result<R2RatedBilling, String> {
    let info = result(info)?;
    if info["covered"] != true {
        return Err("Cloudflare did not confirm billing data coverage".into());
    }
    let subscriptions = info["subscriptions"]
        .as_array()
        .ok_or("Cloudflare omitted billing subscriptions")?;
    let mut anchors = BTreeMap::new();
    for subscription in subscriptions {
        let id = text(subscription, "id")?;
        let anchor = timestamp(subscription, "billing_cycle_anchor_timestamp")?;
        if anchors.insert(id, anchor).is_some() {
            return Err("Cloudflare returned duplicate billing subscriptions".into());
        }
    }

    let rows = result(usage)?
        .as_array()
        .ok_or("Cloudflare omitted billed usage rows")?;
    let mut observations = BTreeSet::new();
    let mut billing: Option<R2RatedBilling> = None;
    for row in rows {
        if text(row, "ServiceFamilyName")? != "R2" {
            continue;
        }
        let name = text(row, "ServiceName")?;
        let subscription = text(row, "SubscriptionId")?;
        let end = *anchors
            .get(subscription)
            .ok_or("Cloudflare omitted the anchor for an R2 subscription")?;
        let currency = text(row, "BillingCurrency")?;
        if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err("Cloudflare returned an invalid R2 billing currency".into());
        }
        let category = text(row, "ChargeCategory")?;
        let class = match &row["ChargeClass"] {
            Value::Null => None,
            Value::String(class) => Some(class.as_str()),
            _ => return Err("Cloudflare returned an invalid charge class".into()),
        };
        let period = timestamp(row, "BillingPeriodStart")?;
        let start = timestamp(row, "ChargePeriodStart")?;
        let through = timestamp(row, "ChargePeriodEnd")?;
        if !(period <= start && start < through && through <= end) {
            return Err("Cloudflare returned an R2 charge outside its billing period".into());
        }
        if !observations.insert((subscription, name, category, class, start, through)) {
            return Err("Cloudflare returned duplicate R2 billing observations".into());
        }
        let spend = number(row, "BilledCost")?;
        let total = billing.get_or_insert_with(|| R2RatedBilling {
            currency: currency.into(),
            period_start: period.into(),
            period_end: end.into(),
            rated_through: through.into(),
            spend: 0.0,
            storage: None,
            class_a: None,
            class_b: None,
            unclassified_rows: 0,
        });
        if total.currency != currency || total.period_start != period || total.period_end != end {
            return Err("Cloudflare returned mixed R2 billing periods or currencies".into());
        }
        total.spend = add(total.spend, spend)?;
        if through > total.rated_through.as_str() {
            total.rated_through = through.into();
        }

        if category != "Usage" || class.is_some() {
            total.unclassified_rows += 1;
            continue;
        }
        let (component, unit) =
            if charge_family(name, "R2 Data Storage", " (First 10GB-Month included)") {
                (&mut total.storage, "GB-months")
            } else if charge_family(
                name,
                "R2 Storage Class A Operations",
                " (First 1M included)",
            ) {
                (&mut total.class_a, "Count")
            } else if charge_family(
                name,
                "R2 Storage Class B Operations",
                " (First 10M included)",
            ) {
                (&mut total.class_b, "Count")
            } else {
                total.unclassified_rows += 1;
                continue;
            };
        let consumed = number(row, "ConsumedQuantity")?;
        let consumed_unit = row["ConsumedUnit"].as_str();
        let units_match = if unit == "Count" {
            matches!(consumed_unit, Some("" | "Count"))
                && consumed.fract() == 0.0
                && consumed <= (1u64 << 53) as f64
        } else {
            consumed_unit == Some(unit)
        };
        if row["PricingUnit"] != unit || !units_match || consumed < 0.0 {
            return Err("Cloudflare returned unexpected R2 billing usage units".into());
        }
        let component = component.get_or_insert_with(|| R2RatedComponent {
            usage: 0.0,
            spend: 0.0,
            first_day: start.into(),
            rated_through: through.into(),
        });
        component.usage = add(component.usage, consumed)?;
        component.spend = add(component.spend, spend)?;
        if start < component.first_day.as_str() {
            component.first_day = start.into();
        }
        if through > component.rated_through.as_str() {
            component.rated_through = through.into();
        }
    }
    billing
        .ok_or_else(|| "Cloudflare returned no R2 billing rows; zero spend is unconfirmed".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const STORAGE: &str = "R2 Data Storage (First 10GB-Month included)";
    const A: &str = "R2 Storage Class A Operations (First 1M included)";
    const B: &str = "R2 Storage Class B Operations (First 10M included)";
    const START: &str = "2026-12-05T00:00:00Z";
    const SECOND: &str = "2026-12-06T00:00:00Z";
    const THIRD: &str = "2026-12-07T00:00:00Z";
    const END: &str = "2027-01-05T00:00:00Z";

    fn envelope(result: Value) -> Value {
        json!({"success": true, "errors": [], "result": result})
    }

    fn info() -> Value {
        envelope(
            json!({"covered": true, "subscriptions": [{"id": "test-subscription", "billing_cycle_anchor_timestamp": END}]}),
        )
    }

    fn row(service: &str, usage: f64, spend: f64, start: &str, through: &str) -> Value {
        let (consumed, pricing) = if service == STORAGE {
            ("GB-months", "GB-months")
        } else {
            ("", "Count")
        };
        json!({"ServiceFamilyName":"R2", "ServiceName":service, "ChargeCategory":"Usage", "ChargeClass":null,
            "SubscriptionId":"test-subscription", "BillingCurrency":"USD", "BillingPeriodStart":START,
            "ChargePeriodStart":start, "ChargePeriodEnd":through, "BilledCost":spend,
            "ConsumedUnit":consumed, "ConsumedQuantity":usage, "PricingUnit":pricing, "CumulatedContractedCost":900})
    }

    #[test]
    fn given_rated_rows_when_aggregated_then_sum_daily_amounts_and_preserve_units_and_boundaries() {
        let data = envelope(json!([
            row(STORAGE, 0.25, 0.5, SECOND, THIRD),
            row(A, 100.0, 0.0, START, SECOND),
            row(B, 200.0, 0.25, START, SECOND),
            row(STORAGE, 1.5, 0.25, START, SECOND)
        ]));
        let bill = r2_rated_billing(&data, &info()).unwrap();
        assert_eq!(
            (
                bill.spend,
                bill.currency.as_str(),
                bill.period_start.as_str(),
                bill.period_end.as_str(),
                bill.rated_through.as_str()
            ),
            (1.0, "USD", START, END, THIRD)
        );
        assert_eq!(
            bill.storage.unwrap(),
            R2RatedComponent {
                usage: 1.75,
                spend: 0.75,
                first_day: START.into(),
                rated_through: THIRD.into()
            }
        );
        assert_eq!(bill.class_a.unwrap().usage, 100.0);
        assert_eq!(bill.class_b.unwrap().rated_through, SECOND);
    }

    #[test]
    fn given_an_unknown_r2_charge_when_aggregated_then_total_includes_it_and_absent_components_stay_absent()
     {
        let mut unrelated = row(STORAGE, 1.0, 100.0, START, SECOND);
        unrelated["ServiceFamilyName"] = json!("Workers");
        let data = envelope(json!([
            row(A, 23.0, 0.0, START, SECOND),
            row("R2 new usage type", 5.0, 0.5, START, SECOND),
            unrelated
        ]));
        let bill = r2_rated_billing(&data, &info()).unwrap();
        assert_eq!((bill.spend, bill.unclassified_rows), (0.5, 1));
        assert_eq!(bill.class_a.unwrap().spend, 0.0);
        assert!(bill.storage.is_none() && bill.class_b.is_none());
    }

    #[test]
    fn given_empty_or_partial_evidence_when_aggregated_then_zero_spend_is_unconfirmed() {
        for data in [
            json!({"success":true,"result":[]}),
            envelope(json!([])),
            json!({"success":true,"errors":[]}),
            json!({"success": true,"errors":[{"code":1}],"result":[row(A, 10.0, 0.0, START, SECOND)]}),
        ] {
            assert!(r2_rated_billing(&data, &info()).is_err());
        }
        let mut incomplete = row(A, 10.0, 0.0, START, SECOND);
        incomplete["BilledCost"] = Value::Null;
        assert!(r2_rated_billing(&envelope(json!([incomplete])), &info()).is_err());
    }

    #[test]
    fn given_repeated_logical_rows_when_values_differ_then_reject_the_overlap() {
        let data = envelope(json!([
            row(A, 10.0, 0.0, START, SECOND),
            row(A, 20.0, 0.5, START, SECOND)
        ]));
        assert!(
            r2_rated_billing(&data, &info())
                .unwrap_err()
                .contains("duplicate")
        );
    }

    #[test]
    fn given_mixed_billing_periods_or_currencies_when_aggregated_then_reject_the_combination() {
        for (field, value) in [
            ("BillingCurrency", "EUR"),
            ("BillingPeriodStart", "2026-12-04T00:00:00Z"),
        ] {
            let mut other = row(B, 20.0, 0.5, START, SECOND);
            other[field] = json!(value);
            let data = envelope(json!([row(A, 10.0, 0.0, START, SECOND), other]));
            assert!(
                r2_rated_billing(&data, &info())
                    .unwrap_err()
                    .contains("mixed")
            );
        }
    }

    #[test]
    fn given_unrecognized_units_or_out_of_period_dates_when_aggregated_then_no_amount_is_reported()
    {
        let mut wrong_unit = row(STORAGE, 1.0, 0.0, START, SECOND);
        wrong_unit["ConsumedUnit"] = json!("bytes");
        for row in [
            wrong_unit,
            row(A, 1.5, 0.0, START, SECOND),
            row(A, 10.0, 0.0, START, "2027-01-06T00:00:00Z"),
        ] {
            assert!(r2_rated_billing(&envelope(json!([row])), &info()).is_err());
        }
    }

    #[test]
    fn given_http_success_with_graphql_errors_when_read_then_usage_is_unavailable_not_zero() {
        // Given an HTTP 200 response carrying a query error
        let response = json!({"data":null,"errors":[{"message":"invalid dimension"}]});
        // When the collector reads it, Then it rejects the missing evidence
        assert!(graphql_account(response).is_err());
        assert!(graphql_account(json!({"data":{"viewer":{"accounts":[]}}})).is_err());
    }
}
