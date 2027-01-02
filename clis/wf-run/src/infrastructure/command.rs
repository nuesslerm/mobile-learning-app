use crate::domain::{self, Engine, Kind, Outcome, Saved, Selected};
use crate::infrastructure::engine;
use serde_json::{json, Value};
use std::path::Path;
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};
use wf_kit::proc::git_out;

const SPEC: Spec = Spec { values: &["parallel"], flags: &["changed", "plan", "fresh"], positional: Positional::Any, ..Spec::NONE };
/// How many changed files a planned target names.
const NAMED: usize = 3;
const NEXT: &str = "wf run <package> [test|build|check], wf run <package>:<target>..., or wf run --changed";

/// The JSON to print and the exit code.
type Answer = (Value, i32);

fn refusal(error: impl std::fmt::Display, next: &str) -> Answer {
    (json!({"ok": false, "error": error.to_string(), "next": next}), 2)
}

/// What differs from where this branch left `origin/dev`, uncommitted and new files included.
fn changed_files(root: &Path) -> Result<Vec<String>, String> {
    let base = git_out(root, &["merge-base", "HEAD", "origin/dev"]).ok_or("no common commit with origin/dev: git fetch origin dev")?;
    let differ = git_out(root, &["diff", "--name-only", "--no-renames", base.trim()]).ok_or("git diff failed")?;
    let new = git_out(root, &["ls-files", "--others", "--exclude-standard"]).ok_or("git ls-files failed")?;
    Ok(differ.lines().chain(new.lines()).map(str::to_string).collect())
}

enum Asked {
    Changed(Option<Kind>),
    Package(String, Option<Kind>),
    /// Single targets by their ids.
    Targets(Vec<String>),
}

struct Request {
    asked: Asked,
    parallel: usize,
    plan: bool,
    fresh: bool,
}

fn request(p: &Parsed) -> Result<Request, String> {
    let kind = |word: &str| Kind::parse(word).ok_or(format!("{word} is not test, build or check"));
    let words: Vec<&str> = p.positional.iter().map(String::as_str).collect();
    let asked = match (p.flag("changed"), words.as_slice()) {
        (true, []) => Asked::Changed(None),
        (true, [word]) => Asked::Changed(Some(kind(word)?)),
        (false, [_, ..]) if words.iter().all(|word| word.contains(':')) => Asked::Targets(p.positional.clone()),
        (false, [package]) => Asked::Package(package.to_string(), None),
        (false, [package, word]) => Asked::Package(package.to_string(), Some(kind(word)?)),
        _ => return Err("name one package, or use --changed".into()),
    };
    let parallel: usize = p.val("parallel").unwrap_or("4").parse().map_err(|_| "--parallel wants a number")?;
    Ok(Request { asked, parallel: parallel.max(1), plan: p.flag("plan"), fresh: p.flag("fresh") })
}

pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let (answer, code) = answer(&p).unwrap_or_else(|refused| refused);
    println!("{answer}");
    Some(code)
}

fn answer(p: &Parsed) -> Result<Answer, Answer> {
    let request = request(p).map_err(|why| refusal(why, NEXT))?;
    let root = wf_kit::root::repo_root();
    let engine = engine::open(&root, request.parallel);
    // named targets need no list of them all, which takes seconds to make
    if let (Asked::Targets(ids), false) = (&request.asked, request.plan) {
        return run_targets(&engine, ids, request.fresh);
    }
    let graph = engine.targets().map_err(|why| refusal(why, "pnpm install --frozen-lockfile"))?;
    domain::declared(&graph).map_err(|why| refusal(why, "add what is missing to the target's metadata"))?;
    let files = if let Asked::Changed(_) = request.asked { changed_files(&root).map_err(|why| refusal(why, NEXT))? } else { Vec::new() };
    let selected = match &request.asked {
        Asked::Changed(kind) => Ok(domain::changed(&graph, &files, *kind)),
        Asked::Package(name, kind) => domain::of_package(&graph, name, *kind),
        Asked::Targets(ids) => domain::by_id(&graph, ids),
    }
    .map_err(|why| refusal(why, NEXT))?;
    if request.plan {
        return plan(&engine, &selected, request.fresh);
    }
    if selected.is_empty() {
        return Ok((json!({"ok": true, "ran": [], "replayed": [], "failed": [], "note": "no target to run"}), 0));
    }
    let ids: Vec<String> = selected.iter().map(|s| s.target.id.clone()).collect();
    run_targets(&engine, &ids, request.fresh)
}

fn run_targets(engine: &impl Engine, ids: &[String], fresh: bool) -> Result<Answer, Answer> {
    let outcomes = engine.run(domain::Request { ids, fresh, ..Default::default() }).map_err(|why| (json!({"ok": false, "error": why}), 1))?;
    Ok(report(&outcomes))
}

fn plan(engine: &impl Engine, selected: &[Selected<'_>], fresh: bool) -> Result<Answer, Answer> {
    let targets: Vec<_> = selected.iter().map(|s| s.target).collect();
    let saved = if fresh { Ok(Saved::Off("--fresh ignores saved passes".into())) } else { engine.passed(&targets) };
    let (passed, reason) = match saved.map_err(|why| refusal(why, "try again, or --plan --fresh to list every target"))? {
        Saved::Known(ids) => (ids, "no saved pass of these inputs".to_string()),
        Saved::Off(why) => (Default::default(), why),
    };
    let (saved, run): (Vec<_>, Vec<_>) = selected.iter().partition(|s| passed.contains(&s.target.id));
    let run: Vec<Value> = run.into_iter().map(|s| planned(s, &reason)).collect();
    Ok((json!({"ok": true, "run": run, "saved": saved.iter().map(|s| &s.target.id).collect::<Vec<_>>()}), 0))
}

fn planned(selected: &Selected<'_>, reason: &str) -> Value {
    let mut row = json!({"target": selected.target.id, "why": reason});
    if !selected.reads.is_empty() {
        row["changed"] = json!(selected.reads.iter().take(NAMED).collect::<Vec<_>>());
    }
    if selected.reads.len() > NAMED {
        row["changedMore"] = json!(selected.reads.len() - NAMED);
    }
    row
}

fn report(outcomes: &[Outcome]) -> Answer {
    let named = |wanted: &dyn Fn(&Outcome) -> bool| outcomes.iter().filter(|o| wanted(o)).map(|o| json!({"target": o.id, "ms": o.ms})).collect::<Vec<_>>();
    let failed = named(&|o| !o.passed);
    let ok = failed.is_empty();
    (json!({"ok": ok, "ran": named(&|o| o.outcome == "ran" && o.passed), "replayed": named(&|o| o.outcome == "replayed"), "failed": failed}), i32::from(!ok))
}
