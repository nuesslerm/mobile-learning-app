//! The showcase's files: what a capture left on disk, the sources it is rendered from, the skin contract its items
//! show, and the app's tokens.
use crate::application::ports::Sources;
use crate::application::{failed, Failure};
use crate::domain::library::tree::State;
use crate::domain::tokens::Tokens;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const CONTRACT: &str = "frontend/libraries/skin/src/ports/Skin.ts";
const SHOWCASE: &str = "frontend/libraries/skin/src/core/showcase/items";
/// The one file the app's spacing, radii and font sizes are declared in.
const TOKENS: &str = "frontend/libraries/tamagui-design-system/src/core/theme/tokens.ts";

fn given_or(given: &Option<String>, own: &str) -> PathBuf {
    given.as_ref().map(PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(own))
}

/// `compact-icon-button.default.json` as its item and state.
pub(crate) fn captured(dir: &Path) -> Result<Vec<State>, Failure> {
    let listing = std::fs::read_dir(dir).map_err(|e| failed(format!("cannot read {}: {e}", dir.display()), "give --layers the directory wf browser layers --out wrote to"))?;
    let mut files: Vec<_> = listing.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let Some((item, state)) = stem.split_once('.') else {
            return Err(failed(format!("{} is not named <item>.<state>.json", file.display()), "name each capture after its showcase item and state"));
        };
        let text = std::fs::read_to_string(&file).map_err(|e| failed(format!("cannot read {}: {e}", file.display()), "capture it again with wf browser layers --out"))?;
        let capture: Value = serde_json::from_str(&text).map_err(|e| failed(format!("{} is not JSON: {e}", file.display()), "capture it again with wf browser layers --out"))?;
        if !capture["root"].is_object() {
            return Err(failed(format!("{} has no root layer", file.display()), "capture it again with wf browser layers --out"));
        }
        out.push(State { item: item.into(), state: state.into(), capture });
    }
    if out.is_empty() {
        return Err(failed(format!("no <item>.<state>.json in {}", dir.display()), "capture the showcase states first: wf browser layers --id ShowcaseSpecimen --out <dir>/<item>.<state>.json"));
    }
    Ok(out)
}

/// Folders under a source root that hold no source of the render.
const NOT_SOURCES: [&str; 4] = ["__tests__", "testing", "node_modules", "dist"];

/// One hash over every source file under the roots, tests and build output aside, and how many files that is. A file counts
/// by its path under its root, so the hash is the same on every machine.
pub(crate) fn source_hash(roots: &[PathBuf]) -> Result<(String, usize), Failure> {
    let mut files = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        let mut open = vec![root.clone()];
        while let Some(dir) = open.pop() {
            let listing = std::fs::read_dir(&dir).map_err(|e| failed(format!("cannot read {}: {e}", dir.display()), "name folders that exist in the record's sources.roots"))?;
            for path in listing.filter_map(Result::ok).map(|entry| entry.path()) {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if path.is_dir() {
                    if !NOT_SOURCES.contains(&name) {
                        open.push(path);
                    }
                } else if !name.contains(".test.") {
                    let under = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                    let bytes = std::fs::read(&path).map_err(|e| failed(format!("cannot read {}: {e}", path.display()), "wf design stale --sources"))?;
                    files.push((format!("{index}/{under}"), bytes));
                }
            }
        }
    }
    files.sort();
    let mut hash = Sha256::new();
    for (name, bytes) in &files {
        hash.update(name.as_bytes());
        hash.update([0]);
        hash.update(Sha256::digest(bytes));
    }
    Ok((hash.finalize().iter().take(8).map(|byte| format!("{byte:02x}")).collect(), files.len()))
}

/// A member is shown when a showcase item's source names it as `skin.<Member>`, the one way the items reach the skin.
pub(crate) fn members(at: &Sources) -> Result<(Vec<String>, BTreeSet<String>), Failure> {
    let usage = "wf design coverage";
    let (contract, showcase) = (given_or(&at.contract, CONTRACT), given_or(&at.items, SHOWCASE));
    let text = std::fs::read_to_string(&contract).map_err(|e| failed(format!("cannot read {}: {e}", contract.display()), usage))?;
    let body = text.split_once("export interface Skin {").and_then(|(_, rest)| rest.split_once("\n}")).map(|(body, _)| body);
    let body = body.ok_or_else(|| failed(format!("{} declares no `export interface Skin`", contract.display()), usage))?;
    let member = regex::Regex::new(r"(?m)^\s+([A-Z]\w*)\??:").expect("a fixed pattern");
    let members: Vec<String> = member.captures_iter(body).map(|found| found.get(1).map_or("", |name| name.as_str()).to_string()).collect();
    let used = regex::Regex::new(r"\bskin\.([A-Z]\w*)").expect("a fixed pattern");
    let listing = std::fs::read_dir(&showcase).map_err(|e| failed(format!("cannot read {}: {e}", showcase.display()), usage))?;
    let mut shown = BTreeSet::new();
    for file in listing.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|x| x == "tsx")) {
        let source = std::fs::read_to_string(&file).map_err(|e| failed(format!("cannot read {}: {e}", file.display()), usage))?;
        shown.extend(used.captures_iter(&source).filter_map(|found| found.get(1)).map(|name| name.as_str().to_string()));
    }
    Ok((members, shown))
}

/// The tokens of the file given, or of the app's token source.
pub(crate) fn tokens(at: &Sources) -> Result<Tokens, Failure> {
    let file = given_or(&at.tokens, TOKENS);
    let next = "give --tokens the file that declares space, size and radius as `<key>: <number>` literals";
    let text = std::fs::read_to_string(&file).map_err(|e| failed(format!("cannot read {}: {e}", file.display()), next))?;
    Tokens::read(&text).map_err(|e| failed(format!("{}: {e}", file.display()), next))
}

/// The commit the repository is at, as git abbreviates it.
pub(crate) fn revision() -> Result<String, Failure> {
    let next = "run it inside the repository, with git on the PATH";
    let asked = waits::output(std::process::Command::new("git").args(["rev-parse", "--short=9", "HEAD"]).current_dir(wf_kit::root::repo_root()), std::time::Duration::from_secs(30));
    let ran = asked.map_err(|e| failed(format!("cannot ask git for the commit: {e}"), next))?;
    let commit = String::from_utf8_lossy(&ran.stdout).trim().to_string();
    if !ran.status.success() || commit.is_empty() {
        return Err(failed(format!("git names no commit: {}", String::from_utf8_lossy(&ran.stderr).trim()), next));
    }
    Ok(commit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_source_roots_when_a_source_changes_then_their_hash_changes_and_a_test_or_a_build_output_changes_nothing() {
        // Given a root with one source, a test beside it and a build output under it
        let dir = std::env::temp_dir().join(format!("wf-design-sources-{}", std::process::id()));
        let root = dir.join("src");
        std::fs::create_dir_all(root.join("__tests__")).unwrap();
        std::fs::create_dir_all(root.join("dist")).unwrap();
        std::fs::write(root.join("Button.tsx"), "export const Button = 1;").unwrap();
        std::fs::write(root.join("Button.test.tsx"), "test 1").unwrap();
        std::fs::write(root.join("__tests__/row.flow.test.tsx"), "test 2").unwrap();
        std::fs::write(root.join("dist/Button.js"), "built 1").unwrap();
        let hashed = || source_hash(std::slice::from_ref(&root)).map_err(|f| f.error).unwrap();
        let before = hashed();

        // When the tests and the build output change, and then the source
        std::fs::write(root.join("Button.test.tsx"), "test 3").unwrap();
        std::fs::write(root.join("__tests__/row.flow.test.tsx"), "test 4").unwrap();
        std::fs::write(root.join("dist/Button.js"), "built 2").unwrap();
        let after_tests = hashed();
        std::fs::write(root.join("Button.tsx"), "export const Button = 2;").unwrap();
        let after_source = hashed();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then only the source is counted, and only its change moves the hash
        assert_eq!((before.1, &after_tests), (1, &before));
        assert_ne!(after_source.0, before.0);
    }
}
