//! What a step's name or a log line says about the work: the one place that reads the tools' own words in a job's log.
use ci_host::job;

/// Whether a step of this lower-case name installs something.
pub(crate) fn installs(name: &str) -> bool {
    const TOOLS: [&str; 5] = ["install", "pnpm", "bun", "apt", "playwright"];
    ["install-test-deps", "install-wf", "install wf", "actions/chromium"].iter().any(|step| name.contains(step)) || name.split(|c: char| !c.is_alphanumeric()).any(|word| TOOLS.contains(&word))
}

/// Assigns `(category, subcategory)` for a command or step so every recorded execution rolls up cleanly.
pub(crate) fn classify_command(parent_step: &str, command: &str) -> (&'static str, &'static str) {
    let p = parent_step.to_lowercase();
    let c = command.to_lowercase();
    let combined = format!("{p} {c}");

    if p.starts_with("post ") || p == "complete job" || c.starts_with("post ") {
        let sub = if combined.contains("checkout") {
            "post-checkout"
        } else if combined.contains("cache") || combined.contains("pnpm") {
            "post-cache-save"
        } else if combined.contains("stats") || combined.contains("upload") {
            "stats-upload"
        } else {
            "complete-job"
        };
        return ("teardown", sub);
    }
    if c.contains("actions/checkout") || p.contains("checkout") || matches!(c.as_str(), "fetching the repository" | "checking out the ref" | "setting up auth" | "initializing the repository" | "getting git version info") {
        let sub = if c.contains("fetching") {
            "git-fetch"
        } else if c.contains("checking out") {
            "git-checkout"
        } else if c.contains("auth") {
            "git-auth"
        } else if c.contains("submodule") {
            "git-submodules"
        } else {
            "git-checkout"
        };
        return ("checkout", sub);
    }
    if combined.contains("cache") || combined.contains("azure/login") {
        let sub = if combined.contains("package-cache") || combined.contains("pnpm") || combined.contains("cargo") {
            "packages-cache"
        } else if combined.contains("compiler-cache") {
            "compiler-cache"
        } else if combined.contains("configure-cache") || combined.contains("azure") {
            "targets-cache"
        } else if combined.contains("playwright") {
            "browsers-cache"
        } else if combined.contains("references") {
            "references-cache"
        } else {
            "cache-misc"
        };
        return ("cache", sub);
    }
    if p == "set up job" || c.contains("setup-job") || c.contains("hosted-setup") || c.contains("hosted-dns") || c.contains("hosted-apt") || c.contains("hosted-stats") || c.contains("tailscale") || c.contains("rustup") || c.contains("setup-node") || c.contains("setup-bun") || c.contains("pnpm/action-setup") || c.contains("install-bws") || c.contains("install-wf") || c.contains("clis-bin") || c.contains("wf ci live") || c.contains("rm -rf /usr/share/dotnet") {
        let sub = if combined.contains("tailscale") {
            "tailnet"
        } else if combined.contains("rustup") {
            "toolchain-rust"
        } else if combined.contains("setup-node") {
            "toolchain-node"
        } else if combined.contains("setup-bun") {
            "toolchain-bun"
        } else if combined.contains("pnpm/action-setup") {
            "toolchain-pnpm"
        } else if combined.contains("bws") {
            "bws"
        } else if combined.contains("clis") || combined.contains("install-wf") || combined.contains("download-artifact") {
            "wf-binary"
        } else if combined.contains("dns") {
            "dns"
        } else if combined.contains("apt") {
            "apt-packages"
        } else if combined.contains("rm -rf") || combined.contains("disk") {
            "disk-cleanup"
        } else if combined.contains("stats") {
            "runner-telemetry"
        } else if combined.contains("wf ci live") {
            "live-comment"
        } else {
            "runner-setup"
        };
        return ("setup", sub);
    }
    if combined.contains("pnpm install") || combined.contains("install-test-deps") || combined.contains("playwright") && combined.contains("install") || combined.contains("actions/chromium") || combined.contains("install-ffmpeg") {
        let sub = if combined.contains("pnpm install") {
            "pnpm-install"
        } else if combined.contains("playwright") || combined.contains("actions/chromium") {
            "playwright-install"
        } else if combined.contains("install-test-deps") {
            "install-test-deps"
        } else {
            "deps-misc"
        };
        return ("install", sub);
    }
    if combined.contains("eas") && (combined.contains("update") || combined.contains("promote")) || combined.contains("deploy-pages") || combined.contains("upload-pages") || combined.contains("upload-artifact") || combined.contains("download-artifact") {
        let sub = if combined.contains("eas") {
            "eas-update"
        } else if combined.contains("pages") {
            "gh-pages"
        } else if combined.contains("artifact") {
            "artifact-transfer"
        } else {
            "deploy-misc"
        };
        return ("deploy", sub);
    }
    if combined.contains("targets of this job") || combined.contains("flow") || combined.contains("test") || combined.contains("typecheck") || combined.contains("lint") || combined.contains("e2e") || combined.contains("perf") || combined.contains("benchmark") || combined.contains("verify") {
        let sub = if combined.contains("flow") {
            "flow-tests"
        } else if combined.contains("integration") {
            "integration-tests"
        } else if combined.contains("cli-e2e") || combined.contains("cli e2e") {
            "cli-e2e-tests"
        } else if combined.contains("browser") {
            "browser-e2e-tests"
        } else if combined.contains("android") {
            "android-e2e-tests"
        } else if combined.contains("ios") {
            "ios-e2e-tests"
        } else if combined.contains("react") || combined.contains("render") || combined.contains("perf") {
            "perf-bench"
        } else if combined.contains("typecheck") || combined.contains("lint") || combined.contains("unit") {
            "lint-typecheck-unit"
        } else {
            "tests-misc"
        };
        return ("test", sub);
    }
    if combined.contains("build") || combined.contains("docker") || combined.contains("cargo") || combined.contains("export") {
        let sub = if combined.contains("wf-build") || combined.contains("build-wf") || combined.contains("build wf") {
            "wf-build"
        } else if combined.contains("docker") || combined.contains("image") {
            "docker-build"
        } else if combined.contains("cargo") {
            "cargo-build"
        } else if combined.contains("expo") || combined.contains("export") {
            "expo-export"
        } else {
            "ts-build"
        };
        return ("build", sub);
    }
    let sub = if combined.contains("plan") || combined.contains("shard") {
        "ci-plan"
    } else if combined.contains("report") || combined.contains("comment") || combined.contains("metrics") || combined.contains("dashboard") {
        "ci-report"
    } else {
        "misc"
    };
    ("other", sub)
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
