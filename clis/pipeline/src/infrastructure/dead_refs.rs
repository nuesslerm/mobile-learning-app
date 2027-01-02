//! `wf check --dead-refs` (and part of `--staged`): every repo path, markdown link, workspace package, `wf` command (with
//! the verb of `wf browser|android <verb>`), Lua `device:<method>` and `pnpm run` script named in the live instructions,
//! docs, help, scripts, workflows and manifests must exist. History (docs/archive, docs/audits, docs/benchmarks, plans, goals) and the
//! generated agent config are not read, except that a goal's verifier is checked for its device verbs and methods; a rename
//! that leaves a caller behind fails the commit instead of a CI run.
//! The pre-commit gate reads the index, so it judges the tree being committed, not what is left unstaged.
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};

const TOP: [&str; 9] = ["clis", "libraries", "backend", "tooling", "frontend", "infra", "e2e", "docs", "scripts"];
// a path through one of these is a build output: fine while what builds it exists
const OUTPUT_DIRS: [&str; 6] = ["target", "target-musl", "dist", "build", "node_modules", ".flow-report"];
const SKIP: [&str; 14] = [
    "docs/archive/", "docs/audits/", "docs/benchmarks/", "docs/plans/", "docs/goals/", "references/", ".claude/", ".codex/", ".opencode/", "node_modules/",
    toolchain::packages::LOCK_FILE, "docs/runbooks/.results/", "docs/gemini-context/", "clis/wf/tests/",
];
// prose that follows "wf" in a sentence, not a command
const NOT_COMMANDS: [&str; 24] = [
    "is", "can", "binary", "with", "the", "command", "commands", "itself", "and", "a", "an", "to", "that", "which", "it", "has", "does",
    "will", "on", "in", "of", "for", "as", "now",
];
const JS: [&str; 4] = [".mjs", ".js", ".ts", ".tsx"];
const TEXT: [&str; 14] = [".md", ".txt", ".sh", ".yml", ".yaml", ".lua", ".toml", ".mjs", ".js", ".ts", ".tsx", ".rs", "Dockerfile", ".json"];

pub struct Finding {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
    pub reference: String,
}

fn generated(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    matches!(name, "CLAUDE.md" | "AGENTS.md" | "opencode.json" | ".mcp.json")
}

fn tracked(root: &Path) -> Vec<String> {
    let out = waits::output(Command::new("git").args(["ls-files", "-z"]).current_dir(root).stdin(Stdio::null()), std::time::Duration::from_secs(300));
    out.map(|o| String::from_utf8_lossy(&o.stdout).split('\0').filter(|f| !f.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

fn scanned(file: &str) -> bool {
    !SKIP.iter().any(|s| file.starts_with(s) || file.contains(&format!("/{s}"))) && !generated(file) && TEXT.iter().any(|e| file.ends_with(e))
        && !["/__tests__/", "/tests/", "/fixtures/", "/evals/", "/dist/"].iter().any(|d| file.contains(d))
}

/// A goal, read for its device verbs and methods only: its verifiers run them, while its paths are history.
fn goal(file: &str) -> bool {
    file.starts_with("docs/goals/") && file.ends_with(".md")
}

/// Whether `wf <noun> <verb>` routes: one of the noun's own verbs or a device command of the table.
fn noun_verb(noun: &str, verb: &str) -> bool {
    let own = match noun {
        "browser" => device_api::BROWSER_VERBS,
        _ => device_api::ANDROID_VERBS,
    };
    own.contains(&verb) || device_api::by_verb(verb).is_some()
}

/// `device:<name>` when the binder does not serve it (it is no command of the table), else None.
fn device_method(name: &str) -> Option<String> {
    use device_api as api;
    (!api::COMMANDS.iter().any(|c| c.surface != api::Surface::CliOnly && c.name == name)).then(|| format!("device:{name}"))
}

/// The device findings of one line: `wf browser|android <verb>` at a command position (in prose: in backticks, or a Rust
/// string a message prints) and every `device:<method>`.
fn device_refs(line: &str, file: &str, fenced: bool, res: &DeviceRes) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if !code_comment(line, file, fenced) {
        let res_for: Vec<&Regex> = match (prose(file) && !fenced, file.ends_with(".rs")) {
            (true, true) => vec![&res.ticked, &res.quoted],
            (true, false) => vec![&res.ticked],
            _ => vec![&res.cmd],
        };
        for c in res_for.into_iter().flat_map(|re| re.captures_iter(line)) {
            if !noun_verb(&c[1], &c[2]) {
                out.push(("verb", format!("wf {} {}", &c[1], &c[2])));
            }
        }
    }
    for c in res.method.captures_iter(line) {
        if let Some(why) = device_method(&c[1]) {
            out.push(("method", why));
        }
    }
    out
}

struct DeviceRes {
    cmd: Regex,
    ticked: Regex,
    quoted: Regex,
    method: Regex,
}

/// Each package.json's directory ("" for the root) with its scripts, and each package name with its directory.
struct Scripts {
    by_dir: HashMap<String, HashSet<String>>,
    by_name: HashMap<String, String>,
}

impl Scripts {
    fn read(files: &[String], text: &dyn Fn(&str) -> Option<String>) -> Scripts {
        let mut s = Scripts { by_dir: HashMap::new(), by_name: HashMap::new() };
        for f in files.iter().filter(|f| (f.as_str() == "package.json" || f.ends_with("/package.json")) && !f.starts_with("references/")) {
            let Some(v) = text(f).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
            let dir = f.strip_suffix("package.json").unwrap_or("").trim_end_matches('/').to_string();
            let names = v["scripts"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
            if let Some(name) = v["name"].as_str() {
                s.by_name.insert(name.to_string(), dir.clone());
            }
            s.by_dir.insert(dir, names);
        }
        s
    }

    /// The package a `pnpm run` names through its flags, else the nearest package above the naming file; None when it cannot
    /// be told (a filter glob, a recursive run, a directory outside the tree).
    fn home(&self, flags: &str, file: &str) -> Option<&HashSet<String>> {
        let words: Vec<&str> = flags.split_whitespace().flat_map(|w| w.splitn(2, '=')).collect();
        if words.iter().any(|w| matches!(*w, "-r" | "--recursive" | "--if-present")) {
            return None;
        }
        if let Some(i) = words.iter().position(|w| matches!(*w, "--filter" | "-F")) {
            return self.by_name.get(*words.get(i + 1)?).and_then(|d| self.by_dir.get(d));
        }
        if let Some(i) = words.iter().position(|w| matches!(*w, "-C" | "--dir")) {
            return self.by_dir.get(words.get(i + 1)?.trim_start_matches("./").trim_end_matches('/'));
        }
        if words.iter().any(|w| matches!(*w, "-w" | "--workspace-root")) {
            return self.by_dir.get("");
        }
        let mut dir = file;
        while let Some((up, _)) = dir.rsplit_once('/') {
            if let Some(found) = self.by_dir.get(up) {
                return Some(found);
            }
            dir = up;
        }
        self.by_dir.get("")
    }
}

/// `pnpm [flags] run <script>`, or `pnpm [flags] <a:script>` (a builtin never has a colon), after the given prefix.
fn pnpm_re(prefix: &str) -> Regex {
    let flag = r"--filter[ =]\S+|-F\s*\S+|-C\s+\S+|--dir[ =]\S+|-[rws]|--recursive|--workspace-root|--if-present|--parallel|--silent|--stream|--aggregate-output|--reporter[ =]\S+|--config\.\S+";
    Regex::new(&format!(r"{prefix}pnpm((?:\s+(?:{flag}))*)\s+(run\s+)?([a-zA-Z][a-zA-Z0-9:_.-]*)")).unwrap()
}

/// A relative markdown link target from the naming file, normalised; None for a URL, an anchor or a template.
fn link_target(target: &str, file: &str) -> Option<String> {
    if target.contains(':') || target.starts_with('#') || target.contains(['$', '{', '%', '<']) || target.is_empty() {
        return None;
    }
    let (base, rest) = match target.strip_prefix('/') {
        Some(rest) => ("", rest),
        None => (file.rsplit_once('/').map_or("", |(d, _)| d), target),
    };
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for p in rest.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The names of every package.json and project.json in the tree.
fn workspace_packages(files: &[String], text: &dyn Fn(&str) -> Option<String>) -> HashSet<String> {
    files
        .iter()
        .filter(|f| (f.ends_with("package.json") || f.ends_with("project.json")) && !f.starts_with("references/"))
        .filter_map(|f| text(f))
        .filter_map(|t| serde_json::from_str::<Value>(&t).ok())
        .filter_map(|v| v["name"].as_str().map(str::to_string))
        .collect()
}

struct Tree {
    files: Vec<String>,
    dirs: HashSet<String>,
}

impl Tree {
    fn has(&self, path: &str) -> bool {
        self.dirs.contains(path) || self.files.binary_search_by(|f| f.as_str().cmp(path)).is_ok()
    }

    /// A tracked file or directory, from the repository root or from any directory above the naming file; a glob that matches
    /// one; or a build output below a directory that exists.
    fn resolves(&self, path: &str, file: &str) -> bool {
        let path = path.trim_end_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        if let Some(i) = parts.iter().position(|p| OUTPUT_DIRS.contains(p)) {
            return i == 0 || self.has(&parts[..i].join("/")) || self.resolves(&parts[..i].join("/"), file);
        }
        if let Some(star) = path.find('*') {
            let prefix = &path[..star];
            return self.files.iter().any(|f| f.starts_with(prefix));
        }
        let mut dir = file;
        while let Some((up, _)) = dir.rsplit_once('/') {
            if self.has(&format!("{up}/{path}")) {
                return true;
            }
            dir = up;
        }
        self.has(path)
    }

    /// Below a tracked directory deeper than the top level, so an ignored path there is a build output of live code.
    fn inside_live_dir(&self, path: &str) -> bool {
        let parts: Vec<&str> = path.split('/').collect();
        (2..parts.len()).rev().any(|n| self.dirs.contains(&parts[..n].join("/")))
    }
}

/// The paths git ignores, of those given (generated outputs such as dist/ or a report directory).
fn ignored(root: &Path, paths: &[String]) -> HashSet<String> {
    use std::io::Write;
    let Ok(mut child) = waits::spawn(Command::new("git").args(["check-ignore", "--stdin", "--no-index"]).current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped())) else {
        return HashSet::new();
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(paths.join("\n").as_bytes());
    }
    child.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect()).unwrap_or_default()
}

fn prose(file: &str) -> bool {
    file.ends_with(".md") || file.ends_with(".txt") || file.ends_with(".rs") || file.ends_with(".json")
}

/// A comment line of code (a fenced block counts as code); prose has no comment lines.
fn code_comment(line: &str, file: &str, fenced: bool) -> bool {
    let trimmed = line.trim_start();
    (fenced || !prose(file)) && (trimmed.starts_with('#') || trimmed.starts_with("//") || trimmed.starts_with("--"))
}

fn command_spans(line: &str, file: &str, fenced: bool, cmd: &Regex, ticked: &Regex) -> Vec<String> {
    if code_comment(line, file, fenced) {
        return vec![];
    }
    let re = if prose(file) && !fenced { ticked } else { cmd };
    re.captures_iter(line).filter_map(|c| c.get(1).map(|m| m.as_str().to_string())).collect()
}

/// Each file's text as the index holds it, through one `git cat-file --batch`.
fn index_texts(root: &Path, files: &[&String]) -> HashMap<String, String> {
    use std::io::{BufRead, Read, Write};
    let mut out = HashMap::new();
    let Ok(mut child) = waits::spawn(Command::new("git").args(["cat-file", "--batch"]).current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped())) else {
        return out;
    };
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return out };
    let names: Vec<String> = files.iter().map(|f| format!(":{f}\n")).collect();
    let writer = std::thread::spawn(move || {
        for n in names {
            if stdin.write_all(n.as_bytes()).is_err() {
                break;
            }
        }
    });
    let mut reader = std::io::BufReader::new(stdout);
    for f in files {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 {
            break;
        }
        let parts: Vec<&str> = header.split_whitespace().collect();
        let Some(size) = parts.get(2).and_then(|n| n.parse::<usize>().ok()).filter(|_| parts.len() == 3) else { continue };
        let mut body = vec![0; size + 1];
        if reader.read_exact(&mut body).is_err() {
            break;
        }
        body.pop();
        out.insert(f.to_string(), String::from_utf8_lossy(&body).into_owned());
    }
    let _ = writer.join();
    let _ = child.wait();
    out
}

/// Every folder that holds one of `files`.
fn folders(files: &[String]) -> HashSet<String> {
    let mut dirs = HashSet::new();
    for f in files {
        let mut at = 0;
        while let Some(i) = f[at..].find('/') {
            dirs.insert(f[..at + i].to_string());
            at += i + 1;
        }
    }
    dirs
}

/// The spellings of a reference that a line is searched for.
struct Patterns {
    path: Regex,
    package: Regex,
    /// A command position: line start, after a separator or quote, or after `run:`/`then`/`do`/`exec`; prose after a space is not one.
    command: Regex,
    /// An argument vector: `spawnSync('wf', ['secret', ...])`, `Command::new("wf").args(["secret", ...])`.
    arguments: Regex,
    ticked: Regex,
    pnpm_code: Regex,
    pnpm_ticked: Regex,
    link: Regex,
    device: DeviceRes,
}

impl Patterns {
    fn new() -> Patterns {
        Patterns {
            path: Regex::new(&format!(r"(?:^|[^A-Za-z0-9_./@-])((?:{})/[A-Za-z0-9_./@*+-]*[A-Za-z0-9_*/])([<{{$\\-]?)", TOP.join("|"))).unwrap(),
            package: Regex::new(r"(?:^|[^A-Za-z0-9_./-])(@(?:cli|lib|app|feature|tooling)/[a-z0-9][a-z0-9-]*)").unwrap(),
            command: Regex::new(r#"(?:^\s*|[;|&(`'"]\s*|\$\(\s*|\b(?:run:|then|do|exec)\s+)wf\s+([a-z][a-z0-9-]*)"#).unwrap(),
            arguments: Regex::new(r#"['"]wf['"]\s*(?:,\s*\[|\)\s*\.args?\(\s*&?\[?)\s*['"]([a-z][a-z0-9-]*)['"]"#).unwrap(),
            ticked: Regex::new(r"`wf\s+([a-z][a-z0-9-]*)").unwrap(),
            pnpm_code: pnpm_re(r#"(?:^\s*|[;|&(`'"]\s*|\$\(\s*|\b(?:run:|then|do|exec)\s+|"[a-z:-]+":\s*")"#),
            pnpm_ticked: pnpm_re("`"),
            link: Regex::new(r"\]\(\s*<?([^)\s>#?]*)").unwrap(),
            device: DeviceRes {
                cmd: Regex::new(r#"(?:^\s*|[;|&(`'"]\s*|\$\(\s*|\b(?:run:|then|do|exec)\s+)wf\s+(browser|android)\s+([a-z][a-z0-9-]*)"#).unwrap(),
                ticked: Regex::new(r"`wf\s+(browser|android)\s+([a-z][a-z0-9-]*)").unwrap(),
                quoted: Regex::new(r#""wf\s+(browser|android)\s+([a-z][a-z0-9-]*)"#).unwrap(),
                method: Regex::new(r"\bdevice:([a-z][a-z0-9_]*)").unwrap(),
            },
        }
    }
}

/// One line of a scanned file.
struct Line<'a> {
    file: &'a str,
    text: &'a str,
    number: usize,
    /// Inside a fenced block of a Markdown file.
    fenced: bool,
}

impl Line<'_> {
    fn finding(&self, kind: &'static str, reference: impl Into<String>) -> Finding {
        Finding { file: self.file.to_string(), line: self.number, kind, reference: reference.into() }
    }
}

/// What a line's references are checked against.
struct Scan {
    tree: Tree,
    packages: HashSet<String>,
    scripts: Scripts,
    patterns: Patterns,
}

impl Scan {
    fn links(&self, line: &Line, found: &mut Vec<Finding>) {
        if !line.file.ends_with(".md") || line.fenced {
            return;
        }
        for c in self.patterns.link.captures_iter(line.text) {
            if link_target(&c[1], line.file).is_some_and(|target| !self.tree.has(&target)) {
                found.push(line.finding("link", &c[1]));
            }
        }
    }

    fn paths(&self, line: &Line, unresolved: &mut Vec<Finding>) {
        for c in self.patterns.path.captures_iter(line.text) {
            let path = c[1].trim_end_matches('.');
            let second = path.split('/').nth(1).unwrap_or("");
            let placeholder = !c[2].is_empty() || path.contains("...") || path.ends_with('-') || path.contains("//") || TOP.contains(&second) || path.split('/').any(|p| p == "foo");
            if !placeholder && !self.tree.resolves(path, line.file) {
                unresolved.push(line.finding("path", path));
            }
        }
    }

    fn packages(&self, line: &Line, found: &mut Vec<Finding>) {
        for c in self.patterns.package.captures_iter(line.text) {
            let example = c[1].contains("/my-") || c[1].ends_with('-');
            if !example && !self.packages.contains(&c[1]) {
                found.push(line.finding("package", &c[1]));
            }
        }
    }

    fn commands(&self, line: &Line, found: &mut Vec<Finding>) {
        let arguments = self.patterns.arguments.captures_iter(line.text).filter_map(|c| c.get(1).map(|m| m.as_str().to_string()));
        for word in command_spans(line.text, line.file, line.fenced, &self.patterns.command, &self.patterns.ticked).into_iter().chain(arguments) {
            if word != "help" && !NOT_COMMANDS.contains(&word.as_str()) && !is_command(&word) {
                found.push(line.finding("command", format!("wf {word}")));
            }
        }
    }

    fn package_scripts(&self, line: &Line, found: &mut Vec<Finding>) {
        let file = line.file;
        if code_comment(line.text, file, line.fenced) {
            return;
        }
        let pnpm = if prose(file) && !line.fenced && !file.ends_with("package.json") { &self.patterns.pnpm_ticked } else { &self.patterns.pnpm_code };
        for c in pnpm.captures_iter(line.text) {
            let (script, explicit) = (&c[3], c.get(2).is_some());
            // in a JS/TS string a bare pnpm call of a colon script is usually fixture text; prose names no working directory, so the root counts
            let named = explicit || (script.contains(':') && !JS.iter().any(|e| file.ends_with(e)));
            let known = |set: &HashSet<String>| set.contains(script) || (prose(file) && self.scripts.by_dir.get("").is_some_and(|r| r.contains(script)));
            if named && script != "run" && self.scripts.home(&c[1], file).is_some_and(|set| !known(set)) {
                found.push(line.finding("script", format!("pnpm run {script}")));
            }
        }
    }

    /// Adds what `file` names that is gone to `found`, and the paths that may still be a build's output to `unresolved`.
    fn file(&self, file: &str, text: &str, found: &mut Vec<Finding>, unresolved: &mut Vec<Finding>) {
        let mut fenced = false;
        for (n, text) in text.lines().enumerate() {
            // a Rust file's own test module names made-up paths on purpose
            if file.ends_with(".rs") && text.trim_start().starts_with("#[cfg(test)]") {
                break;
            }
            if file.ends_with(".md") && text.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            let line = Line { file, text, number: n + 1, fenced };
            found.extend(device_refs(text, file, fenced, &self.patterns.device).into_iter().map(|(kind, reference)| line.finding(kind, reference)));
            if goal(file) {
                continue;
            }
            self.links(&line, found);
            self.paths(&line, unresolved);
            self.packages(&line, found);
            self.commands(&line, found);
            self.package_scripts(&line, found);
        }
    }
}

/// The findings in the working tree, or with `staged` in the index.
pub fn scan(root: &Path, staged: bool) -> Vec<Finding> {
    let mut files = tracked(root);
    files.sort();
    let dirs = folders(&files);
    let tree = Tree { files, dirs };
    let wanted: Vec<&String> = tree.files.iter().filter(|f| scanned(f) || goal(f) || f.ends_with("package.json") || f.ends_with("project.json")).collect();
    let index = if staged { index_texts(root, &wanted) } else { HashMap::new() };
    let text = |f: &str| if staged { index.get(f).cloned() } else { std::fs::read_to_string(root.join(f)).ok() };
    let packages = workspace_packages(&tree.files, &text);
    let scripts = Scripts::read(&tree.files, &text);
    let scan = Scan { packages, scripts, patterns: Patterns::new(), tree };
    let (mut findings, mut unresolved) = (Vec::new(), Vec::new());
    for file in scan.tree.files.iter().filter(|f| scanned(f) || goal(f)) {
        if let Some(text) = text(file) {
            scan.file(file, &text, &mut findings, &mut unresolved);
        }
    }
    let candidates: Vec<String> = unresolved.iter().filter(|f| scan.tree.inside_live_dir(&f.reference)).map(|f| f.reference.trim_end_matches('/').to_string()).collect();
    let outputs = ignored(root, &candidates);
    findings.extend(unresolved.into_iter().filter(|f| !outputs.contains(f.reference.trim_end_matches('/'))));
    let rank = |k: &str| ["path", "link", "package", "command", "verb", "method", "script"].iter().position(|r| *r == k);
    findings.sort_by(|a, b| (&a.file, a.line, rank(a.kind)).cmp(&(&b.file, b.line, rank(b.kind))));
    findings
}

pub fn report(findings: &[Finding]) -> Value {
    let list: Vec<Value> = findings.iter().map(|f| json!({ "file": f.file, "line": f.line, "kind": f.kind, "reference": f.reference })).collect();
    json!({
        "ok": findings.is_empty(),
        "findings": list,
        "next": if findings.is_empty() { Value::Null } else { json!("point each reference at what replaced it, or delete the text with the code it described") },
    })
}

static COMMANDS: std::sync::OnceLock<fn(&str) -> bool> = std::sync::OnceLock::new();

/// The router registers its command lookup here, so the scan can tell a gone command from a live one without depending on it.
pub fn set_commands(is_command: fn(&str) -> bool) {
    let _ = COMMANDS.set(is_command);
}

fn is_command(word: &str) -> bool {
    COMMANDS.get().is_some_and(|f| f(word))
}

/// The staged gate's scan: how many references are gone and the report of them, none when the tree is clean.
pub fn gate(root: &Path) -> Option<(usize, String)> {
    let findings = scan(root, true);
    (!findings.is_empty()).then(|| (findings.len(), report(&findings).to_string()))
}

/// `wf check --dead-refs`: the JSON report on stdout, exit 1 when anything named is gone.
pub fn run(root: &Path, staged: bool) -> i32 {
    let findings = scan(root, staged);
    println!("{}", report(&findings));
    i32::from(!findings.is_empty())
}
