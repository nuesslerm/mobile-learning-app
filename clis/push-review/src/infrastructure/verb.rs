use super::{git, judge::Judge};
use crate::domain::{diff, finding, finding::Finding, prompt};
use ci_host::{job, Host};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};

const PLAN: Spec = Spec { values: &["base", "head"], flags: &["step-outputs"], positional: Positional::None, ..Spec::NONE };
const ASK: Spec = Spec { values: &["base", "head", "backends", "out", "deadline"], required: &["base", "backends", "out"], positional: Positional::None, ..Spec::NONE };
const POST: Spec = Spec { values: &["findings"], flags: &["dry-run"], required: &["findings"], positional: Positional::None, ..Spec::NONE };

/// A question of 32 KB takes the first model of the ladder about two minutes.
const PART: usize = 40_000;
/// The questions of one push, and how many run at once: a larger push is read in part and the answer says so.
const PARTS: usize = 6;
const AT_ONCE: usize = 3;
const DEADLINE: Duration = Duration::from_secs(8 * 60);

/// The code of a push, cut into questions.
struct Push {
    base: String,
    head: String,
    files: Vec<diff::File>,
    parts: Vec<String>,
    dropped: usize,
}

impl Push {
    fn read(repo: &Path, base: &str, head: &str) -> Result<Push, String> {
        let files = diff::files(&git::diff(repo, base, head)?);
        let mut parts = diff::parts(&files, PART);
        let dropped = parts.len().saturating_sub(PARTS);
        parts.truncate(PARTS);
        Ok(Push { base: base.to_string(), head: head.to_string(), files, parts, dropped })
    }

    fn shown(&self) -> Value {
        json!({ "base": self.base, "head": self.head, "files": self.files.len(), "parts": self.parts.len(), "partsDropped": self.dropped })
    }
}

fn merged(mut into: Value, more: Value) -> Value {
    if let (Some(into), Value::Object(more)) = (into.as_object_mut(), more) {
        into.extend(more);
    }
    into
}

/// Where the last finished run stopped, so the pushes a waiting run replaced are read too; the parent commit when there was none.
fn base_of(repo: &Path, head: &str) -> Result<String, String> {
    let last = match (job::run(), job::branch()) {
        (Some(run), Some(branch)) => Host::of_job()?.commit_before(&run, &branch)?,
        _ => None,
    };
    match last.filter(|base| git::is_ancestor(repo, base, head)) {
        Some(base) => Ok(base),
        None => git::commit(repo, &format!("{head}~1")),
    }
}

fn head_or_job(head: Option<&str>) -> String {
    head.map(str::to_string).or_else(job::commit).unwrap_or_else(|| "HEAD".to_string())
}

pub fn plan(repo: &Path, base: Option<&str>, head: Option<&str>) -> Result<Value, String> {
    let head = git::commit(repo, &head_or_job(head))?;
    let base = match base {
        Some(base) => git::commit(repo, base)?,
        None => base_of(repo, &head)?,
    };
    Ok(merged(json!({ "ok": true }), Push::read(repo, &base, &head)?.shown()))
}

/// Asks about every part. What one part's model failed to say leaves `ok` false and the other parts' findings in place.
pub fn ask(repo: &Path, base: &str, head: &str, backends: &Path, deadline: Duration) -> Result<Value, String> {
    let push = Push::read(repo, &git::commit(repo, base)?, &git::commit(repo, head)?)?;
    let mut answers: Vec<Result<Vec<Finding>, String>> = Vec::new();
    if !push.parts.is_empty() {
        let judge = Judge::open(backends, deadline)?;
        for batch in push.parts.chunks(AT_ONCE) {
            let once = |part: &str| judge.ask(prompt::for_part(part)).map(|answer| finding::read(&answer, &push.files));
            // a model now and then answers in prose: asked again it mostly keeps to the form
            let one = |part: &String| once(part)?.or_else(|_| once(part)?);
            answers.extend(std::thread::scope(|scope| {
                let asked: Vec<_> = batch.iter().map(|part| scope.spawn(|| one(part))).collect();
                asked.into_iter().map(|part| part.join().unwrap_or_else(|_| Err("the question panicked".to_string()))).collect::<Vec<_>>()
            }));
        }
    }
    let (found, failed): (Vec<_>, Vec<_>) = answers.into_iter().partition(Result::is_ok);
    let findings: Vec<Finding> = found.into_iter().flatten().flatten().collect();
    let errors: Vec<String> = failed.into_iter().filter_map(Result::err).collect();
    Ok(merged(json!({ "ok": errors.is_empty() }), merged(push.shown(), json!({ "errors": errors, "findings": findings }))))
}

/// Posts the findings of `ask` that no earlier review holds, as one review. Nothing is edited or deleted, and no finding means no review.
pub fn post(review: &Value, dry_run: bool) -> Result<Value, String> {
    let commit = |key: &str| review[key].as_str().ok_or_else(|| format!("the findings name no `{key}`"));
    let (base, head) = (commit("base")?, commit("head")?);
    let found: Vec<Finding> = serde_json::from_value(review["findings"].clone()).map_err(|error| format!("the findings: {error}"))?;
    let total = found.len();
    let answer = |posted: usize, change: Option<u64>, url: Option<String>| json!({ "ok": true, "findings": total, "posted": posted, "change": change, "review": url });
    if found.is_empty() {
        return Ok(answer(0, None, None));
    }
    let host = Host::of_job()?;
    let branch = job::branch().ok_or("the job names no branch")?;
    let Some((change, _)) = host.open_change(&branch)? else { return Ok(answer(0, None, None)) };
    let new = finding::unseen(found, &host.own_reviews(change)?);
    if new.is_empty() || dry_run {
        return Ok(merged(answer(0, Some(change), None), json!({ "new": new })));
    }
    let short = |sha: &str| sha.chars().take(9).collect::<String>();
    let range = format!("{}..{}", short(base), short(head));
    let (on_lines, off_line): (Vec<&Finding>, Vec<&Finding>) = new.iter().partition(|finding| finding.added);
    let comments: Vec<(&str, u32, String)> = on_lines.iter().map(|finding| (finding.path.as_str(), finding.line, finding::comment(finding))).collect();
    let url = match host.review(change, head, &finding::summary(&range, new.len(), &off_line), &comments)? {
        Some(url) => Some(url),
        // the host takes a review whole or not at all, so a line it does not show moves every finding into the text
        None => host.review(change, head, &finding::summary(&range, new.len(), &new.iter().collect::<Vec<_>>()), &[])?,
    };
    Ok(answer(new.len(), Some(change), url))
}

fn plan_verb(parsed: &Parsed) -> Result<Value, String> {
    let planned = plan(&wf_kit::root::repo_root(), parsed.val("base"), parsed.val("head"))?;
    if parsed.flag("step-outputs") {
        job::set_outputs(&[("base", planned["base"].as_str().unwrap_or_default().to_string()), ("parts", planned["parts"].to_string())])?;
    }
    Ok(planned)
}

fn ask_verb(parsed: &Parsed) -> Result<Value, String> {
    let of = |name: &str| parsed.val(name).unwrap_or_default();
    let deadline = match parsed.val("deadline") {
        Some(text) => waits::parse_duration(text).ok_or_else(|| format!("--deadline: {text:?} is not a duration (30s, 2m)"))?,
        None => DEADLINE,
    };
    let review = ask(&wf_kit::root::repo_root(), of("base"), &head_or_job(parsed.val("head")), Path::new(of("backends")), deadline)?;
    let out = PathBuf::from(of("out"));
    std::fs::write(&out, format!("{review}\n")).map_err(|error| format!("{}: {error}", out.display()))?;
    Ok(review)
}

fn post_verb(parsed: &Parsed) -> Result<Value, String> {
    let file = parsed.val("findings").unwrap_or_default();
    let read = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    post(&serde_json::from_str(&read).map_err(|error| format!("{file}: {error}"))?, parsed.flag("dry-run"))
}

/// `wf ci review plan|ask|post`: one JSON line; exit 1 when it is not `ok`.
pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    let answer = match verb.as_str() {
        "plan" => plan_verb(&parse_spec(rest, &PLAN)?),
        "ask" => ask_verb(&parse_spec(rest, &ASK)?),
        "post" => post_verb(&parse_spec(rest, &POST)?),
        _ => return None,
    };
    let answer = answer.unwrap_or_else(|reason| {
        wf_kit::logfmt::mcp("error", "ci-review", "review.failed", &[("step", verb.clone()), ("error", reason.clone())]);
        json!({ "ok": false, "error": reason })
    });
    println!("{answer}");
    Some(i32::from(answer["ok"] != true))
}
