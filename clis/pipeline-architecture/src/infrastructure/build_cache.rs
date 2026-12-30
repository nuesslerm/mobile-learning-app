//! No Rust compile and no target runs without its cache, here or in CI (`wf check --build-cache`). The repo-root `.cargo/config.toml` names
//! sccache as the compiler wrapper, and cargo reads it for every workspace below the root, so a missing sccache fails the build instead of
//! compiling uncached. No tracked file may turn the wrapper, the target cache or a CI cache layer off: an override of the wrapper, a target cache
//! bypass, a `cache: false` target, a `compile-cache` switch or an `off` driver, a CI job that checks out without installing sccache, and a
//! Dockerfile stage that runs cargo without the wrapper are findings. So is a workflow, an action or a git hook that starts a build, test or
//! check tool itself instead of `wf run`, or a declared Node or pnpm that `mise.toml` does not pin. Read from the text, no toolchain; an exception is recorded with its
//! reason in the shrink-only `data/build-cache-known.json`.
use crate::infrastructure::known::{self, find, Finding};
use regex::Regex;
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

pub const KNOWN: &str = "clis/pipeline/data/build-cache-known.json";
const ROOT_CONFIG: &str = ".cargo/config.toml";
const SETUP_JOB: &str = ".github/actions/setup-job/action.yml";
const INSTALL_SCCACHE: &str = "./.github/actions/install-compiler-cache";
const BLOB_BUDGET: &str = "blob-cache/data/budget.json";
/// This check names every pattern it looks for.
const OWN: [&str; 2] = ["clis/pipeline-architecture/src/infrastructure/build_cache.rs", KNOWN];

const FIX_WRAPPER: &str = "remove it: the repo-root .cargo/config.toml makes every cargo compile go through sccache";
const FIX_BYPASS: &str = "remove it: a task that must run again hashes a nonce `env` input of its own, so its dependencies still replay from the cache";
const FIX_TARGET: &str = "remove `cache: false`: every target is cached by its inputs";
const FIX_COMPILE_CACHE: &str = "remove the switch: setup-job installs sccache in every job, so the compile cache is always on";
const FIX_OFF: &str = "remove the switch and keep the shared blob cache enabled";
const FIX_DIRECT: &str = "use `wf run <package>:<target>`, which replays what passed before and compiles through the shared cache";
const FIX_DOCKER: &str = "install sccache in the stage (`COPY --chmod=755 clis/deploy/docker/cargo-sccache.sh /usr/local/bin/cargo-sccache` and `RUN cargo-sccache --install`) and set `ENV RUSTC_WRAPPER=sccache` before it, or run it as `cargo-sccache <args>`";

pub struct Report {
    pub json: Json,
    pub findings: Vec<String>,
}

struct Hit {
    rule: &'static str,
    file: String,
    line: usize,
    what: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Syntax {
    Slashes,
    Hash,
    Json,
    Lua,
}

fn exempt(path: &str) -> bool {
    const DIRS: [&str; 7] = ["references/", "node_modules/", "target/", ".agents/tmp/", "tests/", "testing/", "__tests__/"];
    path.starts_with("docs/") || path.ends_with(".md") || OWN.contains(&path) || DIRS.iter().any(|d| path.starts_with(d) || path.contains(&format!("/{d}")))
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// How a file comments, by its name: `None` is a file this check does not read, `Some(None)` a file without an extension (a script when it
/// starts with `#!`).
fn syntax_of(path: &str) -> Option<Option<Syntax>> {
    let name = name_of(path);
    if name.starts_with("Dockerfile") || name.starts_with(".env") || is_cargo_config(path) {
        return Some(Some(Syntax::Hash));
    }
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("rs" | "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs") => Some(Some(Syntax::Slashes)),
        Some("sh" | "bash" | "zsh" | "yml" | "yaml" | "toml" | "py") => Some(Some(Syntax::Hash)),
        Some("json") => Some(Some(Syntax::Json)),
        Some("lua") => Some(Some(Syntax::Lua)),
        None => Some(None),
        _ => None,
    }
}

fn is_comment(line: &str, syntax: Syntax) -> bool {
    let t = line.trim_start();
    match syntax {
        Syntax::Slashes => t.starts_with("//") || t.starts_with("/*") || t.starts_with('*'),
        Syntax::Hash => t.starts_with('#'),
        Syntax::Lua => t.starts_with("--"),
        Syntax::Json => false,
    }
}

fn is_cargo_config(path: &str) -> bool {
    path.ends_with(".cargo/config.toml") || path.ends_with(".cargo/config")
}

fn is_engine_config(path: &str) -> bool {
    matches!(name_of(path), "nx.json" | "project.json" | "package.json") || path.starts_with("tooling/build-engine/")
}

fn is_sccache(value: &str) -> bool {
    let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
    value == "sccache" || value.ends_with("/sccache")
}

struct Patterns {
    assign: Regex,
    key: Regex,
    pair: Regex,
    remove: Regex,
    config_flag: Regex,
    engine_skip: Regex,
    target_off: Regex,
    compile_cache: Regex,
    driver_off: Regex,
    expression: Regex,
    off_branch: Regex,
    cache_word: Regex,
    blob_off: Regex,
    blob_off_bare: Regex,
    budget_off: Regex,
    direct_tool: Regex,
}

fn patterns() -> Patterns {
    let re = |p: &str| Regex::new(p).expect("build-cache pattern");
    let var = r"((?:CARGO_BUILD_)?RUSTC_WRAPPER)";
    Patterns {
        assign: re(r#"(?:^|[^A-Za-z0-9_])(?:CARGO_BUILD_)?RUSTC_WRAPPER=("[^"]*"|'[^']*'|[^\s;&|)"'`]*)"#),
        key: re(&format!(r#"(?:^|[^A-Za-z0-9_]){var}["']?\s*:\s*("[^"]*"|'[^']*'|[^\s,}}#]*)"#)),
        pair: re(&format!(r#"\(\s*"{var}"\s*,\s*([^,)]*)"#)),
        remove: re(&format!(r#"(?:env_remove|remove_var)\(\s*"{var}"|\bunset\s[^;&|\n]*\b{var}\b|\benv\s+(?:-\S+\s+)*-u\s*{var}\b|\bdelete\s+process\.env(?:\.|\[["']){var}"#)),
        config_flag: re(r"build\.rustc-wrapper"),
        engine_skip: re(r"NX_SKIP_NX_CACHE|NX_DISABLE_NX_CACHE|NX_SKIP_REMOTE_CACHE|--skip-nx-cache|--skipNxCache|\bskipNxCache\b|--skip-remote-cache|\bskipRemoteCache\b"),
        target_off: re(r#"(?:^|[^A-Za-z0-9_.])["']?cache["']?\s*:\s*false\b|\.cache\s*=\s*false\b"#),
        compile_cache: re(r"\bcompile-cache\b"),
        driver_off: re(r#"(?:^|[\s"'{,])(?:[a-z-]*driver|sccache|nx|pnpm)["']?\s*:\s*["']?off["']?(?:\s|,|\}|$)"#),
        expression: re(r"\$\{\{"),
        off_branch: re(r#"['"]off['"]"#),
        cache_word: re(r"(?i)cache|driver"),
        blob_off: re(r#"WF_BLOB_CACHE["']?\s*[:=]\s*["']off["']|\(\s*"WF_BLOB_CACHE"\s*,\s*"off""#),
        blob_off_bare: re(r"WF_BLOB_CACHE\s*[:=]\s*off\b"),
        budget_off: re(r#""enabled"\s*:\s*false"#),
        direct_tool: re(r"(?:^|[\s;&|(/])(nx\s+(?:run|run-many|affected)|cargo\s+(?:\+\S+\s+)?(?:build|check|clippy|test|run|bench|doc|nextest)|(?:vitest|jest|oxlint|eslint|tsc|depcruise)(?:\s|$)|playwright\s+test|expo\s+export)"),
    }
}

/// The text rules: an override of the compiler wrapper, a target cache bypass, and a CI cache switched off.
fn scan_text(path: &str, text: &str, syntax: Syntax, p: &Patterns, out: &mut Vec<Hit>) {
    let cargo_config = is_cargo_config(path);
    let engine_config = is_engine_config(path);
    for (n, line) in text.lines().enumerate() {
        if is_comment(line, syntax) {
            continue;
        }
        let mut hit = |rule: &'static str, what: String| out.push(Hit { rule, file: path.to_string(), line: n + 1, what });
        let overrides = p.assign.captures_iter(line).map(|c| c[1].to_string())
            .chain(p.key.captures_iter(line).map(|c| c[2].to_string()))
            .chain(p.pair.captures_iter(line).map(|c| c[2].trim().split('.').next().unwrap_or_default().to_string()));
        for value in overrides.filter(|v| !is_sccache(v)).collect::<Vec<_>>() {
            hit("wrapper-override", format!("sets the compiler wrapper to `{}`, not sccache; {FIX_WRAPPER}", value.trim()));
        }
        if p.remove.is_match(line) {
            hit("wrapper-override", format!("removes the compiler wrapper; {FIX_WRAPPER}"));
        }
        if !cargo_config && p.config_flag.is_match(line) {
            hit("wrapper-override", format!("overrides `build.rustc-wrapper`; {FIX_WRAPPER}"));
        }
        if let Some(m) = p.engine_skip.find(line) {
            hit("target-cache-bypass", format!("skips the target cache (`{}`); {FIX_BYPASS}", m.as_str()));
        }
        if engine_config && p.target_off.is_match(line) {
            hit("target-cache-off", format!("turns a target's target cache off; {FIX_TARGET}"));
        }
        if p.compile_cache.is_match(line) {
            hit("ci-compile-cache", format!("has a `compile-cache` switch; {FIX_COMPILE_CACHE}"));
        }
        let expression_off = p.expression.is_match(line) && p.off_branch.is_match(line) && p.cache_word.is_match(line);
        // in code a bare `WF_BLOB_CACHE=off` is prose about the switch; only a shell or YAML line sets it unquoted
        let blob_off = p.blob_off.is_match(line) || (syntax == Syntax::Hash && p.blob_off_bare.is_match(line));
        let budget_off = path.ends_with(BLOB_BUDGET) && p.budget_off.is_match(line);
        if p.driver_off.is_match(line) || blob_off || expression_off || budget_off {
            hit("ci-cache-off", format!("switches a cache off; {FIX_OFF}"));
        }
        if path.starts_with(".github/") && matches!(name_of(path).rsplit_once('.'), Some((_, "yml" | "yaml"))) {
            if let Some((rule, message)) = ci_cache_input(line) {
                hit(rule, message);
            }
        }
        if let Some(tool) = direct_tool(path, line, p) {
            hit("direct-tool", format!("runs `{tool}` itself; {FIX_DIRECT}"));
        }
    }
}

/// A workflow, an action or a git hook that builds, tests or checks without `wf run`. A step's name may say what it wants.
fn direct_tool<'a>(path: &str, line: &'a str, p: &Patterns) -> Option<&'a str> {
    let starts_ci_or_a_hook = path.starts_with(".github/") || path.starts_with(".lefthook/") || path == "lefthook.yml";
    let prose = ["name:", "description:"].iter().any(|key| line.trim_start().trim_start_matches("- ").starts_with(key));
    if !starts_ci_or_a_hook || prose {
        return None;
    }
    p.direct_tool.captures(line).map(|found| found.get(1).map_or("", |tool| tool.as_str().trim()))
}

fn ci_cache_input(line: &str) -> Option<(&'static str, String)> {
    let (key, value) = line.trim_start().trim_start_matches("- ").split_once(':')?;
    let key = key.trim().trim_matches(['"', '\'']);
    let value = value.trim().trim_matches(['"', '\'']);
    if matches!(key, "cache_drivers" | "cache-drivers" | "sccache-driver") {
        return Some(("ci-cache-driver-input", "lets a workflow select cache drivers; use the shared cache configuration".into()));
    }
    if (key == "key" && (value.starts_with("sccache-") || value.starts_with("wfbin-"))) || (key == "path" && value.ends_with("/.cache/sccache")) {
        return Some(("ci-compile-archive", "stores compiler outputs as a CI archive; use the shared sccache backend".into()));
    }
    None
}

/// The version `mise.toml` pins for a tool: a job on another one hashes every target anew and replays nothing.
fn pinned(root: &Path, tool: &str) -> Option<String> {
    let pins = std::fs::read_to_string(root.join("mise.toml")).ok()?.parse::<toml::Table>().ok()?;
    pins.get("tools")?.get(tool)?.as_str().map(str::to_string)
}

/// Every `node-version:` of a workflow or an action, and the `packageManager` of the root package.json, is the pinned version.
fn tool_versions(root: &Path, paths: &[String], out: &mut Vec<Hit>) {
    let mut check = |tool: &str, file: &str, declared: &dyn Fn(&str) -> Option<String>| {
        let (Some(pin), Ok(text)) = (pinned(root, tool), std::fs::read_to_string(root.join(file))) else { return };
        for (n, line) in text.lines().enumerate() {
            if let Some(version) = declared(line).filter(|version| *version != pin) {
                out.push(Hit { rule: "tool-version", file: file.to_string(), line: n + 1, what: format!("uses {tool} {version}, and mise.toml pins {pin}; set it to the pinned version, or no target replays") });
            }
        }
    };
    for path in paths.iter().filter(|p| p.starts_with(".github/")) {
        check("node", path, &|line| {
            let value = line.trim().trim_start_matches("- ").strip_prefix("node-version:")?;
            Some(value.split('#').next().unwrap_or_default().trim().trim_matches(['"', '\'']).to_string())
        });
    }
    check("pnpm", "package.json", &|line| {
        let value = line.trim().strip_prefix("\"packageManager\":")?.trim().trim_end_matches(',').trim_matches('"');
        value.strip_prefix("pnpm@").map(|version| version.split('+').next().unwrap_or_default().to_string())
    });
}

fn wrapper_line(text: &str) -> usize {
    text.lines().position(|l| l.trim_start().starts_with("rustc-wrapper")).or_else(|| text.lines().position(|l| l.trim() == "[build]")).map_or(1, |i| i + 1)
}

/// The repo-root config names sccache, and no other cargo config names another wrapper.
fn cargo_configs(root: &Path, paths: &[String], out: &mut Vec<Hit>) {
    let wrapper_of = |text: &str| text.parse::<toml::Table>().ok().and_then(|t| t.get("build")?.get("rustc-wrapper")?.as_str().map(str::to_string));
    if paths.iter().any(|p| name_of(p) == "Cargo.toml") {
        let text = std::fs::read_to_string(root.join(ROOT_CONFIG)).unwrap_or_default();
        let what = match wrapper_of(&text) {
            Some(w) if is_sccache(&w) => None,
            Some(w) => Some(format!("[build] rustc-wrapper is `{w}`, not \"sccache\"")),
            None => Some("has no [build] rustc-wrapper = \"sccache\"".to_string()),
        };
        if let Some(what) = what {
            out.push(Hit { rule: "root-wrapper", file: ROOT_CONFIG.to_string(), line: wrapper_line(&text), what: format!("{what}; set it: cargo reads this file for every workspace below the root, so a missing sccache fails the build instead of compiling uncached") });
        }
    }
    for path in paths.iter().filter(|p| is_cargo_config(p) && p.as_str() != ROOT_CONFIG) {
        let text = std::fs::read_to_string(root.join(path)).unwrap_or_default();
        if let Some(w) = wrapper_of(&text).filter(|w| !is_sccache(w)) {
            out.push(Hit { rule: "wrapper-override", file: path.clone(), line: wrapper_line(&text), what: format!("sets [build] rustc-wrapper to `{w}`; {FIX_WRAPPER}") });
        }
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn significant(line: &str) -> bool {
    !line.trim().is_empty() && !line.trim_start().starts_with('#')
}

struct WorkflowStep<'a> {
    at: usize,
    lines: &'a [&'a str],
}

impl WorkflowStep<'_> {
    fn field(&self, key: &str) -> Option<(usize, &str)> {
        let depth = indent(self.lines[0]) + 2;
        self.lines.iter().enumerate().filter(|(index, line)| *index == 0 || indent(line) == depth).find_map(|(index, line)| {
            let (field, value) = line.trim_start().trim_start_matches("- ").split_once(':')?;
            (field == key).then(|| (index, value.trim()))
        })
    }

    fn action(&self) -> &str {
        self.field("uses").map(|(_, action)| action.split_ascii_whitespace().next().unwrap_or_default().trim_matches(['"', '\''])).unwrap_or_default()
    }

    fn required(&self) -> bool {
        self.field("if").is_none() && self.field("continue-on-error").is_none_or(|(_, value)| value == "false")
    }

    fn compiles(&self, cargo: &Regex) -> bool {
        if matches!(self.action(), "./.github/actions/build-wf" | "./.github/actions/install-wf") {
            return true;
        }
        let Some((line, value)) = self.field("run") else { return false };
        let depth = indent(self.lines[0]) + 2;
        let builds = |line: &str| cargo.is_match(line) || line.contains("cargo-build-") || line.contains("wf ci run ")
            || line.contains("wf test backends up ") && !line.split_whitespace().any(|arg| arg.trim_end_matches(['"', '\'']) == "--no-build");
        builds(value) || self.lines[line + 1..].iter().take_while(|line| !significant(line) || indent(line) > depth)
            .any(|line| significant(line) && builds(line))
    }
}

fn workflow_steps<'a>(lines: &'a [&'a str]) -> Vec<WorkflowStep<'a>> {
    let Some(header) = lines.iter().position(|line| line.trim() == "steps:") else { return Vec::new() };
    let Some(first) = (header + 1..lines.len()).find(|&index| significant(lines[index])) else { return Vec::new() };
    if !lines[first].trim_start().starts_with("- ") { return Vec::new() }
    let depth = indent(lines[first]);
    let end = (first + 1..lines.len()).find(|&index| {
        let line = lines[index];
        significant(line) && (indent(line) < depth || indent(line) == depth && !line.trim_start().starts_with("- "))
    }).unwrap_or(lines.len());
    let boundaries: Vec<usize> = (first..end).filter(|&index| indent(lines[index]) == depth && lines[index].trim_start().starts_with("- "))
        .chain(std::iter::once(end)).collect();
    boundaries.windows(2).map(|pair| WorkflowStep { at: pair[0], lines: &lines[pair[0]..pair[1]] }).collect()
}

/// Every job of a workflow that checks the repository out installs sccache: through setup-job, or the install-compiler-cache action.
fn workflow_jobs(path: &str, text: &str, out: &mut Vec<Hit>) {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| l.trim_end() == "jobs:") else { return };
    let build = Regex::new(r"\bwf\s+run\b|\bcargo\s+(?:\+\S+\s+)?(?:rustc|install)\b").expect("build pattern");
    let mut i = start + 1;
    while i < lines.len() {
        let line = lines[i];
        if significant(line) && indent(line) == 0 {
            break;
        }
        if !(significant(line) && indent(line) == 2 && line.trim_end().ends_with(':')) {
            i += 1;
            continue;
        }
        let name = line.trim().trim_end_matches(':').to_string();
        let end = (i + 1..lines.len()).find(|&j| significant(lines[j]) && indent(lines[j]) <= 2).unwrap_or(lines.len());
        let steps = workflow_steps(&lines[i + 1..end]);
        if let Some(checkout) = steps.iter().position(|step| step.action().starts_with("actions/checkout@")) {
            let install = steps.iter().enumerate().skip(checkout + 1).find_map(|(index, step)| {
                (matches!(step.action(), "./.github/actions/setup-job" | INSTALL_SCCACHE) && step.required()).then_some(index)
            });
            match install {
                None => out.push(Hit { rule: "job-without-sccache", file: path.to_string(), line: i + 1,
                    what: format!("job {name} needs a required sccache installation through setup-job or {INSTALL_SCCACHE}") }),
                Some(at) => {
                    if let Some(build) = steps[..at].iter().find(|step| step.compiles(&build)) {
                        out.push(Hit { rule: "sccache-after-build", file: path.to_string(), line: i + build.at + 2,
                            what: format!("job {name} builds before installing sccache; install the compiler wrapper before the build step") });
                    }
                }
            }
        }
        i = end;
    }
}

/// setup-job installs sccache in every job: the step has no `if:` and no `continue-on-error:`.
fn setup_job(root: &Path, out: &mut Vec<Hit>) {
    let Ok(text) = std::fs::read_to_string(root.join(SETUP_JOB)) else { return };
    let lines: Vec<&str> = text.lines().collect();
    let mut hit = |line: usize, what: &str| out.push(Hit { rule: "setup-job-sccache", file: SETUP_JOB.to_string(), line, what: what.to_string() });
    let steps = workflow_steps(&lines);
    let Some(install) = steps.iter().find(|step| step.action() == INSTALL_SCCACHE) else {
        hit(1, &format!("does not install sccache; add a step `- uses: {INSTALL_SCCACHE}` with no `if:`, so every job's cargo finds the wrapper the root config names"));
        return;
    };
    if !install.required() {
        hit(install.at + 1, "installs sccache only under a condition; remove its `if:` and `continue-on-error:` so every job has it");
    }
}

/// Each stage of a Dockerfile that runs cargo has the wrapper: an `ENV RUSTC_WRAPPER=sccache` in it or a stage it is built from, or the
/// `cargo-sccache` helper, which sets it.
fn dockerfile(path: &str, text: &str, out: &mut Vec<Hit>) {
    let cargo = Regex::new(r"(?:^|[\s;&|(])cargo\s+[a-z]").expect("cargo command");
    let wrapper_env = Regex::new(r"\bRUSTC_WRAPPER[=\s]+sccache\b").expect("wrapper env");
    let mut stages: HashMap<String, bool> = HashMap::new();
    let (mut stage, mut wrapped) = (String::new(), false);
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let first = i;
        let mut instruction = lines[i].trim_end().to_string();
        while instruction.ends_with('\\') && i + 1 < lines.len() {
            instruction.pop();
            i += 1;
            instruction.push(' ');
            instruction.push_str(lines[i].trim());
        }
        i += 1;
        let words: Vec<&str> = instruction.split_whitespace().collect();
        match words.first().map(|w| w.to_ascii_uppercase()).as_deref() {
            Some("FROM") => {
                let image = words.iter().skip(1).find(|w| !w.starts_with("--")).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
                wrapped = stages.get(&image).copied().unwrap_or(false);
                stage = words.iter().position(|w| w.eq_ignore_ascii_case("AS")).and_then(|k| words.get(k + 1)).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
            }
            Some("ENV") if wrapper_env.is_match(&instruction) => wrapped = true,
            Some("RUN") => {
                let argv = instruction.find('[').and_then(|start| serde_json::from_str::<Vec<String>>(&instruction[start..]).ok());
                let (build, removed) = match argv.as_deref().and_then(|args| args.split_first()) {
                    Some((program, args)) => match name_of(program) {
                        "cargo" => (true, false),
                        "env" => (args.iter().any(|arg| name_of(arg) == "cargo"), args.windows(2).any(|pair| {
                            matches!(pair[0].as_str(), "-u" | "--unset") && matches!(pair[1].as_str(), "RUSTC_WRAPPER" | "CARGO_BUILD_RUSTC_WRAPPER")
                        }) || args.iter().any(|arg| matches!(arg.as_str(), "--unset=RUSTC_WRAPPER" | "--unset=CARGO_BUILD_RUSTC_WRAPPER"))),
                        "sh" | "bash" | "zsh" => (args.iter().any(|arg| cargo.is_match(arg)), false),
                        _ => (false, false),
                    },
                    None => (cargo.is_match(&instruction), false),
                };
                if build && (removed || !wrapped && !wrapper_env.is_match(&instruction)) {
                    out.push(Hit { rule: "docker-without-wrapper", file: path.to_string(), line: first + 1, what: format!("runs cargo without the sccache wrapper; {FIX_DOCKER}") });
                }
            }
            _ => {}
        }
        if !stage.is_empty() {
            stages.insert(stage.clone(), wrapped);
        }
    }
}

fn gather(root: &Path) -> (Vec<Hit>, usize) {
    let paths: Vec<String> = crate::git_files(root, &[])
        .unwrap_or_default()
        .iter()
        .filter_map(|p| p.strip_prefix(root).ok().map(|r| r.to_string_lossy().replace('\\', "/")))
        .filter(|p| !exempt(p))
        .collect();
    let p = patterns();
    let mut hits = Vec::new();
    cargo_configs(root, &paths, &mut hits);
    setup_job(root, &mut hits);
    tool_versions(root, &paths, &mut hits);
    for path in &paths {
        let Some(syntax) = syntax_of(path) else { continue };
        let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
        let Some(syntax) = syntax.or_else(|| text.starts_with("#!").then_some(Syntax::Hash)) else { continue };
        scan_text(path, &text, syntax, &p, &mut hits);
        if path.starts_with(".github/workflows/") && matches!(path.rsplit_once('.').map(|(_, e)| e), Some("yml" | "yaml")) {
            workflow_jobs(path, &text, &mut hits);
        }
        if name_of(path).starts_with("Dockerfile") {
            dockerfile(path, &text, &mut hits);
        }
    }
    (hits, paths.len())
}

/// Each hit as a known-list finding, keyed by file, rule and the ordinal of the hit in the file, so a file may only lose sites.
fn findings(hits: &[Hit]) -> Vec<Finding> {
    let mut ordinal: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    hits.iter()
        .map(|h| {
            let k = ordinal.entry((h.file.as_str(), h.rule)).or_default();
            *k += 1;
            find(format!("{}|{}#{k}", h.file, h.rule), format!("{}:{}: {}", h.file, h.line, h.what))
        })
        .collect()
}

pub fn write_known(root: &Path) -> usize {
    let note = "Places that run a build without its cache on purpose (`wf check --build-cache`), each with its reason. The file only shrinks: an entry that no longer occurs must be removed and an entry added since HEAD fails the check. A key is file, rule and the ordinal of the site in the file.";
    known::write(root, KNOWN, note, &findings(&gather(root).0))
}

pub fn check(root: &Path) -> Report {
    let (hits, scanned) = gather(root);
    let found = findings(&hits);
    let (violations, rows, known_count, baseline) = known::apply(root, KNOWN, &found);
    let rows: Vec<Json> = hits.iter().zip(rows).map(|(h, row)| json!({ "key": row["key"], "rule": h.rule, "file": h.file, "line": h.line, "message": row["message"], "known": row["known"] })).collect();
    let json = json!({ "ok": violations.is_empty(), "scanned": scanned, "findingsTotal": found.len(), "known": known_count, "baseline": baseline, "findings": rows, "violations": violations });
    Report { json, findings: violations }
}

pub fn count(root: &Path) -> usize {
    check(root).findings.len()
}
