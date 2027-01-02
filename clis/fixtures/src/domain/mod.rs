use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Microphone,
    Camera,
    Video,
    Photos,
    Clipboard,
    Screenshot,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileInput {
    pub mime: String,
    pub data: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    #[serde(default)]
    pub files: Vec<FileInput>,
    pub text: Option<String>,
    pub error: Option<String>,
    #[serde(default)]
    pub delay_ms: u32,
    #[serde(default = "normal")]
    pub speed: f32,
}
fn normal() -> f32 {
    1.0
}

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

impl Input {
    fn validate(&self, source: Source) -> Result<Vec<String>, String> {
        if self.delay_ms > 120_000 || !(0.1..=64.).contains(&self.speed) {
            return Err("invalid delayMs or speed".into());
        }
        let n = self.files.len();
        if let Some(reason) = &self.error {
            if n > 0
                || self.text.is_some()
                || !matches!(
                    reason.as_str(),
                    "denied" | "cancelled" | "unavailable" | "empty" | "corrupt"
                )
            {
                return Err("select one failure without media".into());
            }
            return Ok(vec![]);
        }
        if let Some(text) = &self.text {
            if source != Source::Clipboard || n > 0 {
                return Err("only a clipboard item accepts text without files".into());
            }
            return Ok(vec![digest(text.as_bytes())]);
        }
        if n == 0 || (n > 1 && source != Source::Photos) {
            return Err("expected one file or an ordered photo selection".into());
        }
        self.files
            .iter()
            .map(|file| {
                let valid = match source {
                    Source::Microphone => matches!(
                        file.mime.as_str(),
                        "audio/mp4" | "audio/wav" | "audio/webm" | "audio/mpeg"
                    ),
                    Source::Video => matches!(file.mime.as_str(), "video/mp4" | "video/webm"),
                    _ => matches!(
                        file.mime.as_str(),
                        "image/png" | "image/jpeg" | "image/webp"
                    ),
                };
                if !valid {
                    return Err("media type does not match source".into());
                }
                let bytes = STANDARD
                    .decode(&file.data)
                    .map_err(|_| "invalid base64 media")?;
                Ok(digest(&bytes))
            })
            .collect()
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Identity {
    id: String,
    source: Source,
    hashes: Vec<String>,
    queued_at: u64,
}
struct Pending {
    item: Identity,
    input: Input,
    size: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(flatten)]
    item: Identity,
    consumed_at: Option<u64>,
    outcome: String,
    ended_at: Option<u64>,
    error: Option<String>,
}

#[derive(Default)]
pub struct Queue {
    pending: BTreeMap<Source, VecDeque<Pending>>,
    history: Vec<Record>,
    size: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub source: Source,
    pub items: Vec<Input>,
    #[serde(default)]
    pub replace: bool,
}

impl Queue {
    pub fn enqueue(
        &mut self,
        batch: Batch,
        now: u64,
        next_id: impl Fn() -> String,
    ) -> Result<Value, String> {
        let Batch {
            source,
            items,
            replace,
        } = batch;
        if items.is_empty() || items.len() > 128 {
            return Err("provide 1 to 128 inputs".into());
        }
        let mut prepared = Vec::new();
        for input in items {
            let item = Identity {
                id: next_id(),
                source,
                hashes: input.validate(source)?,
                queued_at: now,
            };
            let size = input.files.iter().map(|f| f.data.len()).sum::<usize>()
                + input.text.as_ref().map_or(0, String::len);
            prepared.push(Pending { item, input, size });
        }
        let queue = self.pending.entry(source).or_default();
        let size = self.size + prepared.iter().map(|x| x.size).sum::<usize>()
            - if replace {
                queue.iter().map(|x| x.size).sum()
            } else {
                0
            };
        if size > 128 * 1024 * 1024 {
            return Err("session input limit exceeded".into());
        }
        self.size = size;
        if replace {
            for old in queue.drain(..) {
                self.history.push(Record {
                    item: old.item,
                    consumed_at: None,
                    outcome: "replaced".into(),
                    ended_at: Some(now),
                    error: None,
                });
            }
        }
        let ids = prepared.iter().map(|p| &p.item).collect::<Vec<_>>();
        let result = json!({"items":ids});
        queue.extend(prepared);
        Ok(result)
    }

    pub fn take(&mut self, source: Source, now: u64) -> Result<Value, String> {
        let Pending { item, input, size } = self
            .pending
            .entry(source)
            .or_default()
            .pop_front()
            .ok_or_else(|| format!("missing fixture for {source:?}"))?;
        self.size -= size;
        let result = json!({"item":item,"input":input});
        self.history.push(Record {
            item,
            consumed_at: Some(now),
            outcome: "consumed".into(),
            ended_at: None,
            error: input.error,
        });
        Ok(result)
    }

    pub fn finish(&mut self, id: &str, outcome: &str, now: u64) -> Result<Value, String> {
        if !matches!(outcome, "finished" | "cancelled" | "failed") {
            return Err("invalid outcome".into());
        }
        let record = self
            .history
            .iter_mut()
            .find(|r| r.item.id == id && r.consumed_at.is_some())
            .ok_or("unknown capture")?;
        if record.ended_at.is_some() && record.outcome != outcome {
            return Err("capture already ended".into());
        }
        record.outcome = outcome.into();
        record.ended_at.get_or_insert(now);
        Ok(json!({"item":record}))
    }

    pub fn report(&self) -> Value {
        let pending = self
            .pending
            .values()
            .flatten()
            .map(|p| &p.item)
            .collect::<Vec<_>>();
        json!({"pending":pending,"history":self.history})
    }
}
