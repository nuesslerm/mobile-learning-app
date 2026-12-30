//! Which file may name a tool. Everything else says what it needs by the tool's role ("the build engine"), so another tool can take the role over.
use serde_json::Value;

/// A role and the tools that hold it today.
#[derive(Debug, PartialEq)]
pub struct Role {
    pub name: String,
    /// The tools' names, as whole words and in this case.
    pub words: Vec<String>,
    /// The files and folders that may use the names: the adapters and what configures the tool.
    pub adapters: Vec<String>,
    /// The only folders the rule covers, when a word means the role only there. Empty for the whole repository.
    pub within: Vec<String>,
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|item| item.as_str().map(str::to_string)).collect()
}

pub fn roles(tools: &Value) -> Vec<Role> {
    tools["roles"].as_object().into_iter().flatten().map(|(name, role)| Role { name: name.clone(), words: strings(&role["words"]), adapters: strings(&role["adapters"]), within: strings(&role["within"]) }).collect()
}

/// `place` is a file, a folder ending in `/`, or a file name after `**/` in which one `*` stands for anything.
pub fn covers(place: &str, file: &str) -> bool {
    if let Some(name) = place.strip_prefix("**/") {
        let own = file.rsplit('/').next().unwrap_or(file);
        return match name.split_once('*') {
            Some((start, end)) => own.len() >= start.len() + end.len() && own.starts_with(start) && own.ends_with(end),
            None => own == name,
        };
    }
    if place.ends_with('/') { file.starts_with(place) } else { file == place }
}

impl Role {
    pub fn applies_to(&self, file: &str) -> bool {
        self.within.is_empty() || self.within.iter().any(|place| covers(place, file))
    }

    /// The first of the role's names in `line`.
    pub fn named_in(&self, line: &str) -> Option<&str> {
        self.words.iter().map(String::as_str).find(|word| has_word(line, word))
    }
}

/// `word` with no letter or digit beside it; a letter after a backslash is an escape, not the end of a word.
fn has_word(line: &str, word: &str) -> bool {
    let bytes = line.as_bytes();
    line.match_indices(word).any(|(at, _)| {
        let end = at + word.len();
        let open = at == 0 || !bytes[at - 1].is_ascii_alphanumeric() && bytes[at - 1] != b'\\';
        let after_escape = at >= 2 && bytes[at - 2] == b'\\' && bytes[at - 1].is_ascii_alphabetic();
        (open || after_escape) && bytes.get(end).is_none_or(|next| !next.is_ascii_alphanumeric())
    })
}

/// The numbered lines of `text` that are code: no comment, no doc string, nothing of a Rust file's own tests.
pub fn code_lines<'a>(file: &str, text: &'a str) -> Vec<(usize, &'a str)> {
    let (rust, hashes, lua) = (file.ends_with(".rs"), file.ends_with(".py") || file.ends_with(".sh"), file.ends_with(".lua"));
    let text = if rust { text.split("\n#[cfg(test)]\n").next().unwrap_or_default() } else { text };
    let mark = if hashes { "#" } else if lua { "--" } else { "//" };
    let (mut doc, mut lines) = (false, Vec::new());
    for (at, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if file.ends_with(".py") {
            let quotes = line.matches("\"\"\"").count();
            if doc || trimmed.starts_with("\"\"\"") {
                doc ^= quotes % 2 == 1;
                continue;
            }
        } else if !hashes && !lua && (doc || trimmed.starts_with("/*") || trimmed.starts_with("{/*")) {
            doc = !line.contains("*/");
            continue;
        }
        if trimmed.starts_with(mark) {
            continue;
        }
        // a comment after code: the mark behind a space, outside a string that is still open there
        let end = line.match_indices(&format!(" {mark} ")).map(|(at, _)| at).find(|&at| line[..at].matches(['"', '\'', '`']).count() % 2 == 0);
        lines.push((at + 1, &line[..end.unwrap_or(line.len())]));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn engine() -> Role {
        roles(&json!({ "roles": { "build engine": { "words": ["nx", "NX"], "adapters": ["a/", "**/x.*.ts"] } } })).remove(0)
    }

    #[test]
    fn given_lines_that_hold_the_letters_of_a_tool_when_they_are_read_then_only_its_name_as_a_word_counts() {
        let role = engine();
        for line in ["nx run", "NX_SKIP", "a-nx.json", "(nx)", "\"\\tnx\""] {
            assert!(role.named_in(line).is_some(), "{line}");
        }
        for line in ["nxt", "sphinx", "\\nx", "Nx", "nx2"] {
            assert_eq!(role.named_in(line), None, "{line}");
        }
    }

    #[test]
    fn given_a_place_when_a_file_is_asked_for_then_a_folder_a_file_and_a_name_with_a_star_cover_it() {
        for (place, file, yes) in [("a/", "a/b/c.rs", true), ("a/", "ab/c.rs", false), ("a/b.rs", "a/b.rs", true), ("a/b.rs", "a/b.rs.txt", false), ("**/x.*.ts", "d/x.flow.ts", true), ("**/x.*.ts", "d/x.ts", false), ("**/.x.cts", "d/.x.cts", true)] {
            assert_eq!(covers(place, file), yes, "{place} {file}");
        }
    }

    #[test]
    fn given_comments_doc_strings_and_tests_when_the_code_is_read_then_they_are_left_out() {
        let numbers = |file, text| code_lines(file, text).into_iter().map(|(n, line)| (n, line.trim())).collect::<Vec<_>>();
        assert_eq!(numbers("a.rs", "//! nx\nlet a = \"x // nx\"; // nx\n#[cfg(test)]\nnx"), [(2, "let a = \"x // nx\";")]);
        assert_eq!(numbers("a.py", "\"\"\"nx\nnx\"\"\"\nrun() # nx\n"), [(3, "run()")]);
        assert_eq!(numbers("a.ts", "/** nx\n * nx */\nrun();\n"), [(3, "run();")]);
        assert_eq!(numbers("a.lua", "-- nx\nrun()"), [(2, "run()")]);
    }
}
