//! A finding: how it is read from the model's answer, how it is recognised in a later review, and what it says on the pull request.
use super::{diff::File, prompt::RULES};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

const MARK: &str = "<!-- push-review:";
const MESSAGE_CAP: usize = 600;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub path: String,
    pub line: u32,
    pub rule: String,
    pub message: String,
    /// The push added this line, so the finding can stand on it.
    pub added: bool,
    /// The same for the same rule on the same code, wherever the code moves in its file and however the model words it.
    pub fingerprint: String,
}

fn fingerprint(path: &str, rule: &str, code: &str) -> String {
    hex::encode(&Sha256::digest(format!("{path}\0{rule}\0{code}"))[..8])
}

/// A name after `@` notifies whoever has it and `<!--` could hide or fake a mark; the text of a model may do neither.
fn harmless(text: &str) -> String {
    let text = text.trim().replace('@', "@\u{200b}").replace("<!--", "&lt;!--");
    match text.char_indices().nth(MESSAGE_CAP) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text,
    }
}

/// The findings of one answer. A path the push did not touch or a rule nobody asked about is not a finding; an answer without the JSON is an error.
pub fn read(answer: &str, files: &[File]) -> Result<Vec<Finding>, String> {
    let (from, to) = answer.find('{').zip(answer.rfind('}')).filter(|(from, to)| from < to).ok_or("the answer holds no JSON object")?;
    let parsed: Value = serde_json::from_str(&answer[from..=to]).map_err(|error| format!("the answer is not JSON: {error}"))?;
    let rows = parsed["findings"].as_array().ok_or("the answer has no `findings` list")?;
    let finding = |row: &Value| {
        let (path, rule, message) = (row["path"].as_str()?, row["rule"].as_str()?, row["message"].as_str()?);
        let line = row["line"].as_u64().and_then(|line| u32::try_from(line).ok()).unwrap_or(0);
        let file = files.iter().find(|file| file.path == path)?;
        let code = file.added.get(&line);
        (RULES.contains(&rule) && !message.trim().is_empty()).then(|| Finding {
            path: path.to_string(),
            line,
            rule: rule.to_string(),
            message: harmless(message),
            added: code.is_some(),
            fingerprint: fingerprint(path, rule, code.map_or("", String::as_str)),
        })
    };
    Ok(rows.iter().filter_map(finding).collect())
}

/// The findings nobody has posted: `posted` is every text of earlier reviews, and two findings with one fingerprint are one.
pub fn unseen(findings: Vec<Finding>, posted: &[String]) -> Vec<Finding> {
    let mut seen: HashSet<String> = posted.iter().flat_map(|text| text.split(MARK).skip(1)).filter_map(|rest| rest.split(' ').next()).map(str::to_string).collect();
    findings.into_iter().filter(|finding| seen.insert(finding.fingerprint.clone())).collect()
}

pub fn comment(finding: &Finding) -> String {
    format!("**{}** {}\n\n{MARK}{} -->", finding.rule, finding.message, finding.fingerprint)
}

/// The review's own text: what was read, and each finding that stands on no line of the change.
pub fn summary(range: &str, findings: usize, off_line: &[&Finding]) -> String {
    let count = if findings == 1 { "1 finding".to_string() } else { format!("{findings} findings") };
    let mut text = format!("{count} in `{range}`, read by a model against the repo's rules. Advisory: nothing waits for it, and it can be wrong.\n");
    for finding in off_line {
        text.push_str(&format!("\n- `{}:{}` {}", finding.path, finding.line, comment(finding).replace("\n\n", " ")));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diff;

    fn pushed() -> Vec<File> {
        diff::files("+++ b/a.rs\n@@ -1,0 +7,2 @@\n+    sleep(5);\n+    done();\n")
    }

    fn answer(line: u32, rule: &str, message: &str) -> String {
        serde_json::json!({ "findings": [{ "path": "a.rs", "line": line, "rule": rule, "message": message }] }).to_string()
    }

    #[test]
    fn given_an_answer_in_a_code_fence_when_read_then_its_findings_know_whether_the_push_added_their_line() {
        let read = read(&format!("Here it is:\n```json\n{}\n```", answer(7, "waits", "A fixed wait.")), &pushed()).unwrap();
        assert_eq!((read.len(), read[0].line, read[0].added), (1, 7, true));
        assert!(!super::read(&answer(3, "waits", "A fixed wait."), &pushed()).unwrap()[0].added);
    }

    #[test]
    fn given_an_answer_about_other_files_or_rules_when_read_then_it_has_no_finding_and_prose_is_an_error() {
        assert_eq!(read(&answer(7, "taste", "Ugly."), &pushed()), Ok(vec![]));
        assert_eq!(read(r#"{"findings":[{"path":"b.rs","line":1,"rule":"bug","message":"No."}]}"#, &pushed()), Ok(vec![]));
        assert!(read("All good.", &pushed()).is_err());
        assert!(read(r#"{"ok":true}"#, &pushed()).is_err());
    }

    #[test]
    fn given_a_posted_finding_when_the_same_code_is_found_again_on_another_line_then_it_is_not_posted_twice() {
        // Given a finding that was posted
        let first = read(&answer(7, "waits", "A fixed wait."), &pushed()).unwrap();
        let posted = vec!["someone's own comment".to_string(), comment(&first[0])];
        // When the code moved down and the model words it differently, next to a new finding
        let moved = diff::files("+++ b/a.rs\n@@ -1,0 +90,2 @@\n+  sleep(5);\n+    done();\n");
        let mut again = read(&answer(90, "waits", "Waits for no event."), &moved).unwrap();
        again.extend(read(&answer(91, "bug", "Never done."), &moved).unwrap());
        // Then only the new one is left
        assert_eq!(unseen(again, &posted).iter().map(|finding| finding.rule.as_str()).collect::<Vec<_>>(), ["bug"]);
    }

    #[test]
    fn given_a_message_with_a_name_and_a_mark_when_posted_then_it_notifies_nobody_and_fakes_nothing() {
        let found = read(&answer(7, "bug", "Ask @someone <!-- push-review:0 -->"), &pushed()).unwrap();
        let text = comment(&found[0]);
        assert!(!text.contains("@someone") && text.matches(MARK).count() == 1, "{text}");
    }

    #[test]
    fn given_a_finding_off_the_changed_lines_when_the_review_is_written_then_its_text_holds_it_with_its_mark() {
        let found = read(&answer(3, "bug", "Wrong."), &pushed()).unwrap();
        let text = summary("aaa..bbb", 1, &[&found[0]]);
        assert!(text.starts_with("1 finding in `aaa..bbb`") && text.contains("- `a.rs:3` **bug** Wrong."), "{text}");
        assert_eq!(unseen(found, &[text]), []);
    }
}
