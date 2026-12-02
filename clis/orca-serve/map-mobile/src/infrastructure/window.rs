//! One chunk or range window: the params as the pinned strict schema takes them and the reply's body.
use crate::domain::manifest::{self, MAX_ASSET_BYTES};
use flate2::write::GzEncoder;
use flate2::Compression;
use orca_core::wire::Failure;
use serde_json::Value;
use std::io::Write;

pub(crate) struct Params {
    pub build_id: String,
    pub path: String,
    pub offset: u64,
}

/// A string field as the schema reads it: a missing or other-typed value is the type error, a string is for the caller's own checks.
pub(crate) fn typed_string(v: Option<&Value>) -> Result<Option<&str>, Failure> {
    match v {
        Some(Value::String(s)) => Ok(Some(s)),
        other => Err(Failure::invalid(format!("Invalid input: expected string, received {}", other.map_or("undefined", orca_core::wire::received)))),
    }
}

pub(crate) fn params(v: &Value) -> Result<Params, Failure> {
    let invalid = |m: &str| Failure::invalid(m.to_string());
    let o = v.as_object().ok_or_else(|| invalid("Invalid input: expected object"))?;
    if o.keys().any(|k| !matches!(k.as_str(), "buildId" | "path" | "offset")) {
        return Err(invalid("Unrecognized key in bundle window params"));
    }
    let build_id = typed_string(o.get("buildId"))?.filter(|b| manifest::is_sha256(b)).ok_or_else(|| invalid("Invalid buildId: expected a sha-256 hex"))?;
    let path = typed_string(o.get("path"))?.filter(|p| manifest::is_asset_path(p)).ok_or_else(|| invalid("Invalid path: expected a portable asset path"))?;
    // JSON has one number type: 2.0 is the integer 2 to the phone
    let offset = o.get("offset").and_then(|n| n.as_u64().or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && *f >= 0.0).map(|f| f as u64))).filter(|n| *n <= MAX_ASSET_BYTES);
    Ok(Params { build_id: build_id.into(), path: path.into(), offset: offset.ok_or_else(|| invalid("Invalid offset: expected an integer from 0 to 10485760"))? })
}

/// gzip when it shrinks the window, else the bytes as they are: a reply never outgrows its frame bound.
pub(crate) fn encode_range(data: &[u8]) -> (&'static str, Vec<u8>) {
    if data.is_empty() {
        return ("identity", Vec::new());
    }
    let mut gz = GzEncoder::new(Vec::new(), Compression::new(6));
    match gz.write_all(data).and_then(|()| gz.finish()) {
        Ok(zipped) if zipped.len() < data.len() => ("gzip", zipped),
        _ => ("identity", data.to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn good() -> Value {
        json!({ "buildId": "a0".repeat(32), "path": "assets/app.js", "offset": 0 })
    }

    #[test]
    fn given_the_window_params_when_read_then_build_path_and_offset_are_checked_and_unknown_keys_refused() {
        let params = params(&good()).unwrap();
        assert_eq!((params.path.as_str(), params.offset), ("assets/app.js", 0));
        let mut extra = good();
        extra["extra"] = json!(1);
        assert!(params_err(&extra).contains("Unrecognized key"));
    }

    fn params_err(v: &Value) -> String {
        params(v).err().unwrap().message
    }

    #[test]
    fn given_an_offset_when_it_is_a_whole_float_or_out_of_range_then_the_float_is_an_integer_and_the_range_is_enforced() {
        let mut v = good();
        v["offset"] = json!(2.0);
        assert_eq!(params(&v).unwrap().offset, 2);
        v["offset"] = json!(10_485_761u64);
        assert!(params_err(&v).contains("Invalid offset"));
        v["offset"] = json!(-1);
        assert!(params_err(&v).contains("Invalid offset"));
    }

    #[test]
    fn given_a_build_id_or_path_that_is_not_portable_when_read_then_it_is_refused_naming_the_field() {
        let mut v = good();
        v["buildId"] = json!("nothex");
        assert!(params_err(&v).contains("Invalid buildId"));
        let mut v = good();
        v["path"] = json!("../etc/passwd");
        assert!(params_err(&v).contains("Invalid path"));
    }

    #[test]
    fn given_bytes_when_a_window_is_encoded_then_gzip_is_used_only_when_it_shrinks_them() {
        let (kind, zipped) = encode_range(&vec![b'a'; 4096]);
        assert_eq!(kind, "gzip");
        assert!(zipped.len() < 4096);
        assert_eq!(encode_range(&[1, 2, 3]).0, "identity");
        assert_eq!(encode_range(&[]), ("identity", Vec::new()));
    }
}
