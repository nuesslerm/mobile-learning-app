//! A push's diff as the model reads it: only code people write, each line of the new side with its number.
use std::collections::BTreeMap;

const CODE: [&str; 15] = ["rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "sh", "lua", "swift", "kt", "sql", "yml", "yaml"];
/// Folders whose code nobody writes here, or whose content is a test's recorded data.
const NOT_WRITTEN_HERE: [&str; 6] = ["generated", "fixtures", "references", "registry", "vendor", "node_modules"];
const LOCK: &str = "-lock.yaml";
const LINE_CAP: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub path: String,
    /// The added lines by their number in the new file.
    pub added: BTreeMap<u32, String>,
    text: String,
}

pub fn is_reviewed(path: &str) -> bool {
    let mut folders: Vec<&str> = path.split('/').collect();
    let name = folders.pop().unwrap_or_default();
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    CODE.contains(&extension) && !name.ends_with(LOCK) && !name.contains(".generated.") && !folders.iter().any(|folder| NOT_WRITTEN_HERE.contains(folder))
}

/// The first line and the length of the two sides of `@@ -a,b +c,d @@`.
fn hunk(line: &str) -> Option<(u32, u32, u32)> {
    let mut sides = line.strip_prefix("@@ -")?.split(" @@").next()?.split(" +");
    let side = |text: &str| -> Option<(u32, u32)> {
        let (start, length) = text.split_once(',').unwrap_or((text, "1"));
        Some((start.parse().ok()?, length.parse().ok()?))
    };
    let (_, old) = side(sides.next()?)?;
    let (start, new) = side(sides.next()?)?;
    Some((start, old, new))
}

fn capped(line: &str) -> String {
    match line.char_indices().nth(LINE_CAP) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_string(),
    }
}

/// The reviewed files of a `git diff` that added a line. A hunk's lengths say where it ends, so a line of code that looks like a header is read as code.
pub fn files(diff: &str) -> Vec<File> {
    let mut files: Vec<File> = Vec::new();
    let (mut at, mut old, mut new) = (0, 0, 0);
    for line in diff.lines() {
        if old == 0 && new == 0 {
            if let Some(path) = line.strip_prefix("+++ ") {
                files.push(File { path: path.strip_prefix("b/").unwrap_or(path).to_string(), added: BTreeMap::new(), text: String::new() });
            } else if let (Some((start, olds, news)), Some(file)) = (hunk(line), files.last_mut()) {
                (at, old, new) = (start, olds, news);
                file.text.push_str("@@\n");
            }
            continue;
        }
        let Some(file) = files.last_mut() else { continue };
        let code = line.get(1..).unwrap_or_default();
        match line.as_bytes().first() {
            Some(b'+') => {
                file.added.insert(at, code.trim().to_string());
                file.text.push_str(&format!("{at} +{}\n", capped(code)));
                (at, new) = (at + 1, new.saturating_sub(1));
            }
            Some(b'-') => {
                file.text.push_str(&format!("  -{}\n", capped(code)));
                old = old.saturating_sub(1);
            }
            Some(b'\\') => {}
            _ => {
                file.text.push_str(&format!("{at}  {}\n", capped(code)));
                (at, old, new) = (at + 1, old.saturating_sub(1), new.saturating_sub(1));
            }
        }
    }
    files.retain(|file| !file.added.is_empty() && is_reviewed(&file.path));
    files
}

/// The files as texts of about `size` bytes, each for one question. A file that is larger by itself is split between lines, its name repeated.
pub fn parts(files: &[File], size: usize) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut part = String::new();
    for file in files {
        let heading = format!("\n## {}\n", file.path);
        if !part.is_empty() && part.len() + heading.len() + file.text.len() > size {
            parts.push(std::mem::take(&mut part));
        }
        part.push_str(&heading);
        for line in file.text.split_inclusive('\n') {
            if part.len() + line.len() > size && part.len() > heading.len() {
                parts.push(std::mem::replace(&mut part, heading.clone()));
            }
            part.push_str(line);
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIFF: &str = "diff --git a/src/a.rs b/src/a.rs
--- a/src/a.rs
+++ b/src/a.rs
@@ -3,2 +3,3 @@ fn main() {
 let a = 1;
-let b = 2;
+let b = 3;
+++ c;
@@ -20 +21 @@
-old
+new
diff --git a/README.md b/README.md
--- a/README.md
+++ b/README.md
@@ -1 +1 @@
-a
+b
diff --git a/gone.rs b/gone.rs
--- a/gone.rs
+++ /dev/null
@@ -1 +0,0 @@
-x
";

    #[test]
    fn given_a_push_when_its_diff_is_read_then_each_added_line_of_code_has_its_number_and_the_rest_is_left_out() {
        // Given a diff with an added line that looks like a file header, a document and a deleted file
        // When it is read
        let files = files(DIFF);
        // Then only the code file is there, its lines numbered as in the new file
        assert_eq!(files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["src/a.rs"]);
        assert_eq!(files[0].added, BTreeMap::from([(4, "let b = 3;".to_string()), (5, "++ c;".to_string()), (21, "new".to_string())]));
        assert_eq!(parts(&files, 1000), ["\n## src/a.rs\n@@\n3  let a = 1;\n  -let b = 2;\n4 +let b = 3;\n5 +++ c;\n@@\n  -old\n21 +new\n"]);
    }

    #[test]
    fn given_paths_when_asked_which_are_reviewed_then_locks_recordings_and_generated_code_are_not() {
        for path in ["clis/wf/src/main.rs", ".github/workflows/ci.yml", "frontend/a/ui/Button.tsx"] {
            assert!(is_reviewed(path), "{path}");
        }
        for path in ["packages-lock.yaml", "clis/a/tests/flow/fixtures/run.ts", "registry/x/lib.rs", "docs/a.md", "a/schema.generated.ts", "Dockerfile"] {
            assert!(!is_reviewed(path), "{path}");
        }
    }

    #[test]
    fn given_more_code_than_one_question_holds_when_split_then_no_line_is_lost_and_every_part_names_its_file() {
        // Given one small file and one that is larger than a part
        let file = |path: &str, lines: u32| File { path: path.into(), added: BTreeMap::from([(1, "x".into())]), text: (1..=lines).map(|n| format!("{n} +line\n")).collect() };
        let files = [file("a.rs", 2), file("b.rs", 30)];
        // When they are split at 100 bytes
        let parts = parts(&files, 100);
        // Then every part is within it, starts with a file name and together they hold every line
        assert!(parts.len() > 2 && parts.iter().all(|part| part.len() <= 100 && part.starts_with("\n## ")), "{parts:?}");
        assert_eq!(parts.concat().matches(" +line\n").count(), 32);
    }
}
