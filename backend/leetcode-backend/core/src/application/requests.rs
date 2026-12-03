//! What the use cases are asked to do. They derive `Deserialize` so the api layer can read them straight from a request body;
//! a field that must not be empty is a `NonEmpty`, so that rule fails at parse time like any other shape error.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

/// A string that is never empty.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct NonEmpty(String);

impl TryFrom<String> for NonEmpty {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.is_empty() {
            Err("must not be empty")
        } else {
            Ok(Self(value))
        }
    }
}

impl NonEmpty {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRequest {
    pub slug: NonEmpty,
    pub lang: NonEmpty,
    pub question_id: Number,
    pub code: String,
    pub data_input: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitRequest {
    pub slug: NonEmpty,
    pub lang: NonEmpty,
    pub question_id: Number,
    pub code: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CompareMode {
    Exact,
    Sorted,
    SetOfSorted,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestCase {
    pub inputs: Map<String, Value>,
    pub expected: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compare_mode: Option<CompareMode>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    pub lang: NonEmpty,
    pub code: String,
    pub method_name: NonEmpty,
    pub test_cases: Vec<TestCase>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FormatRequest {
    pub lang: NonEmpty,
    pub code: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionRequest {
    pub cookie: NonEmpty,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_an_empty_slug_when_a_test_request_is_read_then_the_shape_error_names_the_rule() {
        let body = json!({ "slug": "", "lang": "rust", "questionId": 1, "code": "", "dataInput": "" });
        let error = serde_json::from_value::<TestRequest>(body).unwrap_err().to_string();
        assert!(error.contains("must not be empty"), "{error}");
    }

    #[test]
    fn given_a_full_body_when_a_submit_request_is_read_then_its_fields_are_camel_cased_on_the_wire() {
        let body = json!({ "slug": "two-sum", "lang": "rust", "questionId": 1, "code": "fn main() {}" });
        let request = serde_json::from_value::<SubmitRequest>(body).unwrap();
        assert_eq!((request.slug.as_str(), request.question_id.as_u64()), ("two-sum", Some(1)));
    }

    #[test]
    fn given_a_case_without_a_compare_mode_when_it_is_serialized_then_the_mode_is_left_out() {
        let case: TestCase = serde_json::from_value(json!({ "inputs": {}, "expected": [1] })).unwrap();
        assert_eq!(serde_json::to_value(&case).unwrap(), json!({ "inputs": {}, "expected": [1] }));
    }

    #[test]
    fn given_the_set_of_sorted_mode_when_a_case_is_read_then_the_mode_is_taken_from_its_camel_case_name() {
        let case: TestCase = serde_json::from_value(json!({ "inputs": {}, "expected": [], "compareMode": "setOfSorted" })).unwrap();
        assert_eq!(case.compare_mode, Some(CompareMode::SetOfSorted));
    }
}
