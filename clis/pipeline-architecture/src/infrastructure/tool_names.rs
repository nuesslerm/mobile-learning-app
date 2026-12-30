//! `wf check --tool-names`: a build, test or CI tool is named only by its adapter and by what configures it (`tools.json`).
use crate::domain::tool_names::{code_lines, covers, roles, Role};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const TOOLS: &str = "clis/pipeline/data/tools.json";
const CODE: [&str; 13] = ["*.rs", "*.ts", "*.tsx", "*.mts", "*.cts", "*.js", "*.mjs", "*.cjs", "*.py", "*.sh", "*.lua", "*.jsx", "*.bash"];
/// No code the rule is about: what sets a machine up, what tests drive, and what a generator wrote.
const LEFT_OUT: [&str; 20] = [".github/", ".agents/", "infra/", "docs/", "references/", "e2e/", "tests/", "test/", "testing/", "__tests__/", "fixtures/", "cassettes/", "goldens/", "examples/", "benches/", "evidence/", "generated/", "migrations/", "node_modules/", "registry/"];

pub struct Report {
    pub json: Value,
    pub findings: Vec<String>,
}

fn is_ours(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    !LEFT_OUT.iter().any(|dir| file.starts_with(dir) || file.contains(&format!("/{dir}"))) && ![".test.", ".spec.", ".generated.", "_test.", "Bundle.ts"].iter().any(|part| name.contains(part)) && !name.starts_with("test_") && !["testing.rs", "tests.rs"].contains(&name)
}

/// The code files that hold one of the roles' names anywhere, tracked or new.
fn naming(root: &Path, roles: &[Role]) -> Result<Vec<String>, String> {
    let words = roles.iter().flat_map(|role| &role.words).flat_map(|word| ["-e", word.as_str()]);
    let listed = waits::output(Command::new("git").args(["grep", "-l", "-z", "-F", "--untracked"]).args(words).arg("--").args(CODE).current_dir(root), Duration::from_secs(300)).map_err(|error| format!("cannot run git: {error}"))?;
    // 1 is git's "no match"
    if !matches!(listed.status.code(), Some(0 | 1)) {
        return Err(format!("git grep failed: {}", String::from_utf8_lossy(&listed.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&listed.stdout).split_terminator('\0').filter(|file| is_ours(file)).map(str::to_string).collect())
}

fn unreadable(why: String) -> Report {
    Report { json: json!({ "error": why }), findings: vec![why] }
}

pub fn check(root: &Path) -> Report {
    let tools: Value = match std::fs::read_to_string(root.join(TOOLS)).map_err(|error| error.to_string()).and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string())) {
        Ok(tools) => tools,
        Err(why) => return unreadable(format!("{TOOLS} could not be read: {why}")),
    };
    let roles = roles(&tools);
    let files = match naming(root, &roles) {
        Ok(files) => files,
        Err(why) => return unreadable(why),
    };
    let mut used: BTreeMap<(&str, &str), bool> = roles.iter().flat_map(|role| role.adapters.iter().map(|place| ((role.name.as_str(), place.as_str()), false))).collect();
    let mut findings = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(root.join(file)) else { continue };
        let lines = code_lines(file, &text);
        for role in roles.iter().filter(|role| role.applies_to(file)) {
            let mut named = lines.iter().filter_map(|(number, line)| role.named_in(line).map(|word| (number, word))).peekable();
            if named.peek().is_none() {
                continue;
            }
            let mut adapters = role.adapters.iter().filter(|place| covers(place, file)).peekable();
            if adapters.peek().is_none() {
                findings.extend(named.map(|(number, word)| format!("{file}:{number}: names `{word}`, a tool of the role \"{}\"; ask its adapter, or say the role", role.name)));
            }
            for place in adapters {
                used.insert((&role.name, place), true);
            }
        }
    }
    findings.extend(used.iter().filter(|(_, used)| !**used).map(|((role, place), _)| format!("{TOOLS}: {place} names no tool of the role \"{role}\"; delete the entry")));
    Report { json: json!({ "roles": roles.len(), "filesRead": files.len(), "findingsTotal": findings.len(), "findings": findings }), findings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let git = waits::status(Command::new("git").args(["init", "-q"]).current_dir(dir.path()), Duration::from_secs(60)).unwrap();
        assert!(git.success());
        let tools = json!({ "roles": { "build engine": { "words": ["nx"], "adapters": ["engine/"] } } }).to_string();
        for (file, text) in files.iter().chain(&[(TOOLS, tools.as_str())]) {
            std::fs::create_dir_all(dir.path().join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.path().join(file), text).unwrap();
        }
        dir
    }

    #[test]
    fn given_a_tool_named_by_its_adapter_a_comment_and_a_test_when_checked_then_the_repository_passes() {
        let repo = repository(&[("engine/run.ts", "spawn('nx');\n"), ("app/a.rs", "// nx is behind the engine\nfn a() {}\n"), ("app/tests/a.rs", "fn nx() {}\n")]);
        assert_eq!(check(repo.path()).findings, Vec::<String>::new());
    }

    #[test]
    fn given_a_tool_named_outside_its_adapter_and_an_adapter_that_names_none_when_checked_then_both_are_findings() {
        let repo = repository(&[("engine/run.ts", "start();\n"), ("app/a.rs", "fn a() {\n    run(\"nx\");\n}\n")]);
        let findings = check(repo.path()).findings;
        assert!(findings.len() == 2 && findings[0].starts_with("app/a.rs:2: names `nx`") && findings[1].contains("engine/ names no tool"), "{findings:?}");
    }
}
