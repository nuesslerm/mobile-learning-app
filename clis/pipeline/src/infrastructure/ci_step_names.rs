//! What a step's name or a log line says about the work: the one place that reads the tools' own words in a job's log.
use ci_host::job;

/// Whether a step of this lower-case name installs something.
pub(crate) fn installs(name: &str) -> bool {
    const TOOLS: [&str; 5] = ["install", "pnpm", "bun", "apt", "playwright"];
    ["install-test-deps", "install-wf", "install wf", "actions/chromium"].iter().any(|step| name.contains(step)) || name.split(|c: char| !c.is_alphanumeric()).any(|word| TOOLS.contains(&word))
}

/// The first subcategory with a word the text holds, or the last resort.
type Names = (&'static [(&'static [&'static str], &'static str)], &'static str);

const TEARDOWN: Names = (&[(&["checkout"], "post-checkout"), (&["cache", "pnpm"], "post-cache-save"), (&["stats", "upload"], "stats-upload")], "complete-job");
const CHECKOUT: Names = (&[(&["fetching"], "git-fetch"), (&["checking out"], "git-checkout"), (&["auth"], "git-auth"), (&["submodule"], "git-submodules")], "git-checkout");
const CACHE: Names = (
    &[(&["package-cache", "pnpm", "cargo"], "packages-cache"), (&["compiler-cache"], "compiler-cache"), (&["configure-cache", "azure"], "targets-cache"), (&["playwright"], "browsers-cache"), (&["references"], "references-cache"), (&["transform-cache"], "bundler-cache")],
    "cache-misc",
);
const SETUP: Names = (
    &[
        (&["tailscale"], "tailnet"),
        (&["rustup"], "toolchain-rust"),
        (&["setup-node"], "toolchain-node"),
        (&["setup-bun"], "toolchain-bun"),
        (&["pnpm/action-setup"], "toolchain-pnpm"),
        (&["bws"], "bws"),
        (&["clis", "install-wf", "download-artifact"], "wf-binary"),
        (&["dns"], "dns"),
        (&["apt"], "apt-packages"),
        (&["rm -rf", "disk"], "disk-cleanup"),
        (&["stats"], "runner-telemetry"),
        (&["wf ci live"], "live-comment"),
    ],
    "runner-setup",
);
const INSTALL: Names = (&[(&["pnpm install"], "pnpm-install"), (&["playwright", "actions/chromium"], "playwright-install"), (&["install-test-deps"], "install-test-deps")], "deps-misc");
const DEPLOY: Names = (&[(&["eas"], "eas-update"), (&["pages"], "gh-pages"), (&["artifact"], "artifact-transfer")], "deploy-misc");
const TEST: Names = (
    &[
        (&["flow"], "flow-tests"),
        (&["integration"], "integration-tests"),
        (&["cli-e2e", "cli e2e"], "cli-e2e-tests"),
        (&["browser"], "browser-e2e-tests"),
        (&["android"], "android-e2e-tests"),
        (&["ios"], "ios-e2e-tests"),
        (&["react", "render", "perf"], "perf-bench"),
        (&["typecheck", "lint", "unit"], "lint-typecheck-unit"),
    ],
    "tests-misc",
);
const BUILD: Names = (&[(&["wf-build", "build-wf", "build wf"], "wf-build"), (&["docker", "image"], "docker-build"), (&["cargo"], "cargo-build"), (&["expo", "export"], "expo-export")], "ts-build");
const OTHER: Names = (&[(&["plan", "shard"], "ci-plan"), (&["report", "comment", "metrics", "dashboard"], "ci-report")], "misc");

const GIT_LINES: [&str; 5] = ["fetching the repository", "checking out the ref", "setting up auth", "initializing the repository", "getting git version info"];
const SETUP_COMMANDS: [&str; 15] = [
    "setup-job", "hosted-setup", "hosted-dns", "hosted-apt", "hosted-stats", "tailscale", "rustup", "setup-node", "setup-bun", "pnpm/action-setup", "install-bws", "install-wf", "clis-bin", "wf ci live",
    "rm -rf /usr/share/dotnet",
];

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| text.contains(word))
}

fn named(text: &str, (names, otherwise): Names) -> &'static str {
    names.iter().find(|(words, _)| has(text, words)).map_or(otherwise, |(_, name)| name)
}

/// Assigns `(category, subcategory)` for a command or step so every recorded execution rolls up cleanly. The first category that fits wins.
pub(crate) fn classify_command(parent_step: &str, command: &str) -> (&'static str, &'static str) {
    let (step, command) = (parent_step.to_lowercase(), command.to_lowercase());
    let text = format!("{step} {command}");
    let all = |words: &[&str]| words.iter().all(|word| text.contains(word));
    let categories = [
        (step.starts_with("post ") || step == "complete job" || command.starts_with("post "), "teardown", TEARDOWN, &text),
        (command.contains("actions/checkout") || step.contains("checkout") || GIT_LINES.contains(&command.as_str()), "checkout", CHECKOUT, &command),
        (has(&text, &["cache", "azure/login"]), "cache", CACHE, &text),
        (step == "set up job" || has(&command, &SETUP_COMMANDS), "setup", SETUP, &text),
        (has(&text, &["pnpm install", "install-test-deps", "actions/chromium", "install-ffmpeg"]) || all(&["playwright", "install"]), "install", INSTALL, &text),
        (has(&text, &["deploy-pages", "upload-pages", "upload-artifact", "download-artifact"]) || all(&["eas", "update"]) || all(&["eas", "promote"]), "deploy", DEPLOY, &text),
        (has(&text, &["targets of this job", "flow", "test", "typecheck", "lint", "e2e", "perf", "benchmark", "verify"]), "test", TEST, &text),
        (has(&text, &["build", "docker", "cargo", "export"]), "build", BUILD, &text),
    ];
    let (_, category, names, read) = categories.into_iter().find(|(fits, ..)| *fits).unwrap_or((true, "other", OTHER, &text));
    (category, named(read, names))
}

pub(crate) fn strip_sha(s: &str) -> String {
    match s.split_once('@') {
        Some((head, tail)) if tail.len() >= 12 && tail.bytes().all(|b| b.is_ascii_hexdigit()) => head.to_string(),
        _ => s.to_string(),
    }
}

/// The command a log group or step title stands for, or none for the runner's own.
pub(crate) fn clean_command_name(raw_group: &str) -> Option<String> {
    let title = raw_group.trim();
    if job::is_runner_preamble(title) {
        return None;
    }
    if let Some(rest) = title.strip_prefix("Run ") {
        let rest = rest.trim();
        if rest.starts_with("./.github/actions/setup-job") || rest.starts_with("./.github/actions/hosted-setup") || rest.starts_with("./.github/actions/install-test-deps") || rest.starts_with("actions/checkout@") {
            return None;
        }
        if rest.starts_with("./.github/actions/") {
            return Some(rest.trim_start_matches("./.github/actions/").to_string());
        }
        if rest.contains('/') && !rest.starts_with("./") && !rest.starts_with('$') && !rest.contains(' ') {
            return Some(strip_sha(rest));
        }
        // Normalize bash snippet headlines into recognizable command names
        let line = rest.trim_start_matches('#').trim();
        if line.contains("rustup toolchain install") {
            return Some("rustup toolchain install".to_string());
        }
        if line.contains("pnpm install") {
            return Some("pnpm install --frozen-lockfile".to_string());
        }
        if line.contains("wf ci live") {
            return Some("wf ci live".to_string());
        }
        if line.contains("rm -rf /usr/share/dotnet") {
            return Some("free runner disk".to_string());
        }
        if line.contains("pnpm store path") {
            return Some("pnpm store path".to_string());
        }
        if line.contains("bws") {
            return Some("install bws".to_string());
        }
        let first_cmd = line.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
        return (!first_cmd.is_empty()).then_some(first_cmd.chars().take(72).collect());
    }
    if matches!(title, "Fetching the repository" | "Checking out the ref" | "Setting up auth" | "Initializing the repository" | "Getting Git version info" | "Running self-installer...") {
        return Some(title.trim_end_matches("...").to_string());
    }
    None
}
