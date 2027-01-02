//! Private inspection is opt-in per experiment. A release binary never includes this module.
use async_trait::async_trait;
use rca_cli_driver::application::ports::{Link, Linker, ReplaySink};
use rca_cli_driver::domain::Driver;
use serde_json::Value;
use std::{
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};
use telemetry::redact::{key_is_sensitive, Redactor, REDACTED};

fn scrub(value: &mut Value, redactor: &Redactor) {
    static INLINE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"(?i)\b(?:(?:bearer|basic)\s+|(?:password|passwd|secret|api[_-]?key|(?:access[_-]?)?token|cookie|authorization)["']?\s*[:=]\s*["']?(?:(?:bearer|basic)\s+)?)[^\s"',;}&]+"#,
        )
        .unwrap()
    });
    static IMAGE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^data:image/(?:png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$").unwrap()
    });
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| scrub(item, redactor)),
        Value::Object(object) => {
            for (name, value) in object {
                if key_is_sensitive(name) || name.eq_ignore_ascii_case("api-key") {
                    *value = Value::from(REDACTED);
                } else {
                    scrub(value, redactor);
                }
            }
        }
        Value::String(text) if !IMAGE.is_match(text) => {
            *text = INLINE
                .replace_all(&redactor.scrub(text), REDACTED)
                .into_owned();
        }
        _ => {}
    }
}

fn save(root: &Path, id: &str, mut body: Value) -> io::Result<()> {
    let id = uuid::Uuid::parse_str(id).map_err(|_| io::ErrorKind::InvalidInput)?;
    let info = root.symlink_metadata()?;
    if !root.is_absolute() || !info.is_dir() || info.permissions().mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // A numeric UUID prefix can look like a phone number. Only preserve the verified file ID.
    let verified = body["invocation"].as_str() == Some(id.to_string().as_str());
    scrub(&mut body, &Redactor::from_env([]));
    if verified {
        body["invocation"] = Value::String(id.to_string());
    }
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer(&mut file, &body)?;
    file.persist_noclobber(root.join(format!("{id}.json")))
        .map_err(|e| e.error)?;
    Ok(())
}

pub fn sink(root: PathBuf) -> ReplaySink {
    Arc::new(move |id, body| {
        let root = root.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(error) = save(&root, &id, body) {
                tracing::warn!(event="reader.private_request_failed",kind=?error.kind());
            }
        });
    })
}

pub struct RecordingLinker {
    pub inner: Arc<dyn Linker>,
    pub record: ReplaySink,
}

#[async_trait]
impl Linker for RecordingLinker {
    fn replay_sink(&self) -> Option<ReplaySink> {
        Some(self.record.clone())
    }

    async fn open(&self, driver: Driver, cwd: &Path, args: &[String]) -> Result<Link, String> {
        self.inner.open(driver, cwd, args).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn given_a_numeric_uuid_when_saving_then_only_the_matching_root_id_survives() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700)).unwrap();
        let id = "10034104-1631-4327-893f-111111111111";
        let other = uuid::Uuid::new_v4().to_string();
        for file in [id, &other] {
            save(
                root,
                file,
                serde_json::json!({"invocation":id,"data":{"invocation":id}}),
            )
            .unwrap();
            let saved: Value =
                serde_json::from_slice(&std::fs::read(root.join(format!("{file}.json"))).unwrap())
                    .unwrap();
            assert_eq!(saved["invocation"] == id, file == id);
            assert_ne!(saved["data"]["invocation"], id);
        }
    }

    #[test]
    fn given_nested_credentials_when_inspected_then_keep_only_the_attachment_and_safe_text() {
        let image = "data:image/png;base64,MTIzNDU2Nzg5";
        let mut payload = serde_json::json!({"parts":[image,"data:image/ Authorization: Bearer fixture",
            "authorization=Basic fixture", "token=fixture","secret in prose fixture-token",{"api-key":"fixture"}]});
        scrub(
            &mut payload,
            &Redactor::from_values(["fixture-token".into()]),
        );
        assert_eq!(payload["parts"][0], image);
        assert!(!payload.to_string().contains("fixture"));
    }

    #[test]
    fn given_a_private_replay_when_capturing_a_request_then_only_the_owner_can_read_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let id = uuid::Uuid::new_v4().to_string();
        let record = || {
            save(
                root,
                &id,
                serde_json::json!({"parts":[{"type":"text","text":"read me"}],"authorization":"fixture",
            "exchanges":[{"input":{"cookie":"fixture"},"output":"Bearer fixture"}],"response":"answer"}),
            )
        };
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            record().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700)).unwrap();
        record().unwrap();
        let path = root.join(format!("{id}.json"));
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        let text = std::fs::read_to_string(path).unwrap();
        assert!(!text.contains("fixture"));
        assert!(text.contains("answer") && text.contains("read me"));
        assert_eq!(record().unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert!(save(root, "../bad", Value::Null).is_err());
    }
}
#[cfg(test)]
mod flow {
    use super::{Arc, Linker, RecordingLinker, Value};
    use rca_cli_driver::{
        domain::{ExecEvent, TurnRequest},
        infrastructure::sessions::Sessions,
        testing::{app_server, claude_session, opencode_server},
    };
    use std::sync::Mutex;

    #[tokio::test]
    async fn given_recorded_turns_when_native_drivers_answer_then_only_the_private_consumer_gets_the_wire_request_and_reply(
    ) {
        for (provider, inner) in [
            ("claudeAgent", claude_session()),
            ("codex", app_server()),
            ("opencode", opencode_server()),
        ] {
            let sessions = Sessions::default();
            let saved = Arc::new(Mutex::new(Vec::new()));
            let target = saved.clone();
            let record =
                Arc::new(move |id: String, body: Value| target.lock().unwrap().push((id, body)));
            let request = TurnRequest {
                thread_id: "review".into(),
                run_id: "run-1".into(),
                instance_id: provider.into(),
                model: None,
                cwd: ".".into(),
                prompt: "hello".into(),
                runtime_mode: "full-access".into(),
                interaction_mode: "default".into(),
                provider_events: false,
                goal_objective: None,
                resume_goal: false,
                goal_control: None,
                reasoning_effort: None,
                fast_mode: None,
                resume: None,
                tools: None,
            };
            assert!(inner.replay_sink().is_none());
            let mut rx = sessions
                .turn(
                    "w",
                    Arc::new(RecordingLinker {
                        inner: inner.clone(),
                        record,
                    }),
                    request,
                )
                .await
                .unwrap();
            let mut reply = String::new();
            while let Some(e) = rx.recv().await {
                match e {
                    ExecEvent::Text(s) => reply.push_str(&s),
                    ExecEvent::Done => break,
                    ExecEvent::Error(s) => panic!("{s}"),
                    _ => {}
                }
            }
            let guard = saved.lock().unwrap();
            assert_eq!(guard.len(), 1);
            let (id, body) = &guard[0];
            assert_eq!(body["invocation"], *id);
            assert_eq!(body["response"], reply);
            assert_eq!(body["context"]["thread"], "review");
            assert!(body["wire"].to_string().contains("hello"));
            assert!(inner
                .received()
                .iter()
                .any(|(_, v)| v == &body["wire"] || v["body"] == body["wire"]));
            if provider != "codex" {
                assert_eq!(body["exchanges"].as_array().unwrap().len(), 2);
            }
        }
    }
}
