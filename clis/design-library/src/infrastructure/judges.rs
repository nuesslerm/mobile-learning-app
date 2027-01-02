//! The adapter of the judges: `wf rca` says which vision models the subscriptions offer and puts a question to one of them on
//! the rca service, which the pictures are sent to. The record is a JSON file.
use crate::application::judge_app::SCHEMA;
use crate::application::ports::{Judge, Judges, Question};
use crate::application::{failed, Failure};
use crate::infrastructure::files;
use base64::Engine as _;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// The slowest of the models worth asking answered a pair in under two minutes.
const AN_ANSWER: Duration = Duration::from_secs(180);
const THE_SERVICE: &str = "the models are asked on the rca service: wf rca models --job judge:vision";
const A_RECORD: &str = "give --out a file this verb wrote, or a new one";

/// Models asked through `program`, which is `wf`.
pub struct LadderJudges {
    program: PathBuf,
    asked: AtomicUsize,
}

impl LadderJudges {
    pub fn new(program: PathBuf) -> Self {
        LadderJudges { program, asked: AtomicUsize::new(0) }
    }

    fn run(&self, args: &[&str], within: Duration) -> Result<String, String> {
        let out = waits::output(Command::new(&self.program).arg("rca").args(args).stdin(Stdio::null()), within).map_err(|e| e.to_string())?;
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
        if out.status.success() {
            return Ok(said(&out.stdout));
        }
        let why = said(&out.stderr);
        Err(why.lines().last().map_or_else(|| said(&out.stdout), str::to_string))
    }
}

impl Judges for LadderJudges {
    fn offered(&self) -> Result<Vec<Judge>, Failure> {
        let table = self.run(&["models", "--job", "judge:vision"], waits::TOOL_DEADLINE).map_err(|e| failed(e, THE_SERVICE))?;
        let table: Value = serde_json::from_str(&table).map_err(|e| failed(format!("wf rca models: {e}"), THE_SERVICE))?;
        let models = table["models"].as_array().into_iter().flatten().filter(|one| one["automatic"] == json!(true));
        Ok(models.filter_map(|one| Some(Judge { model: one["model"].as_str()?.into(), subscription: one["subscription"].as_str()?.into() })).collect())
    }

    fn ask(&self, judge: &Judge, question: &Question) -> Result<String, String> {
        // A folder of its own that holds the two pictures alone: the model works in a copy of it.
        let dir = std::env::temp_dir().join(format!("wf-design-judge-{}-{}", std::process::id(), self.asked.fetch_add(1, Ordering::Relaxed)));
        let put = |(name, picture): &(&str, String)| {
            let png = base64::engine::general_purpose::STANDARD.decode(picture).map_err(|e| e.to_string())?;
            files::write(&dir.join(name), &png).map_err(|e| e.to_string())
        };
        let names = question.pictures.each_ref().map(|(name, _)| *name).join(",");
        let answer = question.pictures.iter().try_for_each(put).and_then(|()| {
            self.run(&["ask", "--model", &judge.model, "--shape", "judge:vision", "--dir", &dir.display().to_string(), "--files", &names, "--prompt", &question.prompt], AN_ANSWER)
        });
        let _ = std::fs::remove_dir_all(&dir);
        answer
    }

    fn recorded(&self, file: &Path) -> Result<Option<Value>, Failure> {
        if !file.exists() {
            return Ok(None);
        }
        let record = files::json(file, A_RECORD, A_RECORD)?;
        if record["schema"] != SCHEMA {
            return Err(failed(format!("{} is no {SCHEMA}", file.display()), A_RECORD));
        }
        Ok(Some(record))
    }

    fn record(&self, file: &Path, verdicts: &Value) -> Result<(), Failure> {
        // Whole or not at all: a run may be stopped at any time.
        let half = file.with_extension("half");
        let text = serde_json::to_string_pretty(verdicts).map_err(|e| failed(e.to_string(), A_RECORD))? + "\n";
        files::write(&half, text.as_bytes()).and_then(|()| std::fs::rename(&half, file)).map_err(|e| failed(format!("cannot write {}: {e}", file.display()), A_RECORD))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn given_a_program_that_lists_models_and_answers_when_asked_then_only_automatic_models_are_offered_and_a_question_arrives_with_its_pictures() {
        // Given a `wf` that offers three models, one on request only, and answers with what it was sent
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("wf");
        let table = r#"{"ok":true,"models":[{"model":"a/one","subscription":"a","automatic":true},{"model":"b/two","subscription":"b","automatic":false},{"model":"c/three","subscription":"c","automatic":true}]}"#;
        let script = format!("#!/bin/sh\nif [ \"$2\" = models ]; then echo '{table}'; exit 0; fi\nif [ \"$4\" = c/three ]; then echo trace >&2; echo 'out of quota' >&2; exit 1; fi\nshift 6; cd \"$2\"; echo \"$(cat iphone.png) $(cat browser.png) $4 $6\"\n");
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let judges = LadderJudges::new(program);
        // When its models are listed and two are asked
        let offered = judges.offered().map_err(|f| f.error).unwrap();
        let coded = |text: &str| base64::engine::general_purpose::STANDARD.encode(text);
        let question = Question { prompt: "What differs?".into(), pictures: [("iphone.png", coded("phone")), ("browser.png", coded("page"))] };
        let answers: Vec<_> = offered.iter().map(|one| judges.ask(one, &question)).collect();
        // Then the one on request is left out, the first answers from both pictures and the other says why it does not
        assert_eq!(offered.iter().map(|one| one.subscription.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        assert_eq!(answers, [Ok("phone page iphone.png,browser.png What differs?".to_string()), Err("out of quota".to_string())]);
    }

    #[test]
    fn given_a_file_of_another_kind_when_the_record_is_read_then_it_is_refused_and_a_missing_one_is_an_empty_start() {
        // Given a JSON file that is no record
        let dir = tempfile::tempdir().unwrap();
        let (other, new) = (dir.path().join("other.json"), dir.path().join("new.json"));
        std::fs::write(&other, r#"{"schema":"ui-screens/1"}"#).unwrap();
        let judges = LadderJudges::new("wf".into());
        // When both are read, and the new one is written
        let refused = judges.recorded(&other).map_err(|f| f.error);
        let missing = judges.recorded(&new).map_err(|f| f.error);
        judges.record(&new, &json!({ "schema": SCHEMA, "pairs": [] })).map_err(|f| f.error).unwrap();
        // Then the one is refused, the other starts empty and is there afterwards
        assert!(refused.unwrap_err().contains("is no design-verdicts/1"));
        assert_eq!((missing.unwrap(), judges.recorded(&new).map_err(|f| f.error).unwrap().is_some()), (None, true));
    }
}
