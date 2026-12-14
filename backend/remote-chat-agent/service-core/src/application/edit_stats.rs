//! The edit-latency record (the leetcode feature's `domain/voice/editStats` contract): the client's turn read as the
//! contract describes it, table rows with every column, and and the writer that emits each as a trace event.

use crate::domain::schema::parse;
use serde::de::{self, Deserialize, Deserializer};
use serde::Deserialize as DeserializeDerive;
use super::log;
use serde_json::{json, Map, Value};

pub const COLUMNS: [&str; 38] = [
    "edit_id", "side", "route", "source", "ok", "status", "error_code", "ms", "ffmpeg_ms", "whisper_ms", "whisper_model", "whisper_threads", "audio_bytes",
    "transcript_chars", "planner_model", "planner_ms", "session_reused", "prompt_tokens", "cache_read", "cache_write", "alternatives", "invalid_count",
    "retried", "code_chars", "language", "host", "problem_id", "platform", "transcribe_wall_ms", "plan_wall_ms", "post_confirm_wait_ms", "speculative_hit",
    "local_fast_path", "outcome", "picked_index", "code_chars_after", "chunk_index", "error_text",
];

/// A fully-null row with the required fields set; callers fill in what they know.
pub fn empty_row(edit_id: &str, side: &str, route: &str) -> Map<String, Value> {
    let mut row = Map::new();
    for c in COLUMNS {
        row.insert(c.into(), Value::Null);
    }
    row.insert("edit_id".into(), json!(edit_id));
    row.insert("side".into(), json!(side));
    row.insert("route".into(), json!(route));
    row.insert("ok".into(), json!(1));
    row
}

/// A string of `MIN` to `MAX` characters.
#[allow(dead_code)]
struct Text<const MIN: usize, const MAX: usize>(String);

impl<'de, const MIN: usize, const MAX: usize> Deserialize<'de> for Text<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let length = text.chars().count();
        if length < MIN || length > MAX {
            return Err(de::Error::invalid_length(length, &format!("a string of {MIN} to {MAX} characters").as_str()));
        }
        Ok(Self(text))
    }
}

/// A whole number from `MIN` to `MAX`.
#[allow(dead_code)]
struct Ranged<const MIN: i64, const MAX: i64>(i64);

impl<'de, const MIN: i64, const MAX: i64> Deserialize<'de> for Ranged<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let number = i64::deserialize(deserializer)?;
        if number < MIN || number > MAX {
            return Err(de::Error::invalid_value(de::Unexpected::Signed(number), &format!("an integer from {MIN} to {MAX}").as_str()));
        }
        Ok(Self(number))
    }
}

#[derive(DeserializeDerive)]
#[serde(rename_all = "kebab-case")]
enum Source {
    Voice,
    Text,
    PlanVoice,
    PlanText,
}

#[derive(DeserializeDerive)]
#[serde(rename_all = "kebab-case")]
enum Route {
    Turn,
    TranscribeChunk,
}

#[derive(DeserializeDerive)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Auto,
    Picked,
    Dismissed,
    Error,
    Cancelled,
}

const MS: i64 = 3_600_000;

/// `clientEditStatSchema`; the values are read back from the JSON when the row is built, so only the rules are used here.
#[derive(DeserializeDerive)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct ClientStat {
    edit_id: Text<1, 64>,
    source: Source,
    route: Option<Route>,
    chunk_index: Option<Ranged<0, 10_000>>,
    problem_id: Option<Text<0, 128>>,
    platform: Text<0, 16>,
    transcribe_wall_ms: Option<Ranged<0, MS>>,
    plan_wall_ms: Option<Ranged<0, MS>>,
    post_confirm_wait_ms: Option<Ranged<0, MS>>,
    speculative_hit: bool,
    local_fast_path: bool,
    outcome: Outcome,
    picked_index: Option<Ranged<0, 99>>,
    alternatives: Ranged<0, 99>,
    transcript_chars: Option<Ranged<0, 100_000>>,
    code_chars_before: Ranged<0, 10_000_000>,
    code_chars_after: Option<Ranged<0, 10_000_000>>,
    error: Option<Text<0, 1000>>,
}

/// The client's turn as a table row, or the first thing wrong with it. Unknown fields are dropped.
pub fn client_stat_to_row(body: &Value, host: &str) -> Result<Map<String, Value>, String> {
    let fields = parse::<Map<String, Value>>(body)?;
    parse::<ClientStat>(body)?;
    let fields = &fields;
    let get = |k: &str| fields.get(k).cloned().unwrap_or(Value::Null);
    let flag = |k: &str| json!(i64::from(fields.get(k).and_then(Value::as_bool).unwrap_or(false)));
    let route = fields.get("route").and_then(Value::as_str).unwrap_or("turn");
    let mut row = empty_row(fields.get("editId").and_then(Value::as_str).unwrap_or_default(), "client", route);
    let set = |row: &mut Map<String, Value>, k: &str, v: Value| {
        row.insert(k.into(), v);
    };
    set(&mut row, "source", get("source"));
    set(&mut row, "chunk_index", get("chunkIndex"));
    set(&mut row, "ok", json!(i64::from(fields.get("outcome").and_then(Value::as_str) != Some("error"))));
    set(&mut row, "problem_id", get("problemId"));
    set(&mut row, "platform", get("platform"));
    set(&mut row, "transcribe_wall_ms", get("transcribeWallMs"));
    set(&mut row, "plan_wall_ms", get("planWallMs"));
    set(&mut row, "post_confirm_wait_ms", get("postConfirmWaitMs"));
    set(&mut row, "speculative_hit", flag("speculativeHit"));
    set(&mut row, "local_fast_path", flag("localFastPath"));
    set(&mut row, "outcome", get("outcome"));
    set(&mut row, "picked_index", get("pickedIndex"));
    set(&mut row, "alternatives", get("alternatives"));
    set(&mut row, "transcript_chars", get("transcriptChars"));
    set(&mut row, "code_chars", get("codeCharsBefore"));
    set(&mut row, "code_chars_after", get("codeCharsAfter"));
    set(&mut row, "error_text", get("error"));
    set(&mut row, "host", json!(host));
    Ok(row)
}

/// The kernel's host name, `unknown` when it cannot be read.
pub fn host_name(files: &dyn remote_chat_agent_core::application::ports::WorkspaceFiles) -> String {
    files.read(std::path::Path::new("/proc/sys/kernel/hostname")).and_then(|b| String::from_utf8(b).ok()).map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).unwrap_or_else(|| "unknown".into())
}

pub use crate::domain::util::iso_now;

/// Each row is one `edit_stats.row` event whose fields are the row's columns, so it reaches the trace export and the local store like any
/// other event; a column the row does not know is left out.
pub struct EditStats {
    pub host: String,
}

impl EditStats {
    pub fn new(host: String) -> Self {
        Self { host }
    }

    pub fn record(&self, mut row: Map<String, Value>) {
        if row.get("host").is_none_or(Value::is_null) {
            row.insert("host".into(), json!(self.host));
        }
        let fields: Vec<(&str, Value)> = COLUMNS.iter().filter_map(|c| row.remove(*c).filter(|v| !v.is_null()).map(|v| (*c, v))).collect();
        log::info("edit_stats.row", &fields);
    }
}
