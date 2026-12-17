use crate::nx_cache::{write_script, Workspace};
use crate::support::lane_task;
use std::path::PathBuf;

pub(crate) const RCA_GROUPS: [&str; 2] = ["alpha", "compare_beta"];

pub(crate) fn declare_rca_e2e_modules(workspace: &Workspace) {
    let manifest = workspace.path("clis/rca/Cargo.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let declared = "[package.metadata.e2e]\nuses = [\"rca-service\"]\n\n";
    std::fs::write(&manifest, text.replace("[package.metadata.arch]", &format!("{declared}[package.metadata.arch]"))).unwrap();
    for (file, body) in [
        ("e2e.rs", "#[path = \"e2e_support/shared.rs\"]\nmod shared;\n#[path = \"e2e_units/testing/alpha.rs\"]\nmod alpha;\n#[path = \"e2e_units/testing/compare_beta.rs\"]\nmod compare_beta;\n"),
        ("e2e_support/shared.rs", "\n"),
        ("e2e_units/testing/alpha.rs", "#[test]\nfn given_a_request_when_sent_then_it_answers() {}\n"),
        ("e2e_units/testing/compare_beta.rs", "#[test]\nfn given_a_live_model_when_compared_then_scores_are_recorded() {}\n"),
    ] {
        let path = workspace.path(&format!("clis/rca/tests/{file}"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
}

pub(crate) struct CliE2eFixture {
    workspace: Workspace,
    plan: PathBuf,
}

impl CliE2eFixture {
    pub(crate) fn seeded() -> Self {
        let workspace = Workspace::copy();
        declare_rca_e2e_modules(&workspace);
        write_script(&workspace.bin.join("cargo"), "if [ \"$1\" = metadata ]; then echo 'the Nx graph must not need cargo' >&2; exit 1; fi\nwhile [ $# -gt 0 ]; do [ \"$1\" = -p ] && p=\"$2\"; last=\"$1\"; shift; done\necho \"cargo $p $last\" >> \"$RAN_LOG\"\n");
        let entries = RCA_GROUPS.iter().map(|group| lane_task("e2e", &format!("crate-rca:cargo-e2e-{group}"), &format!("crate-rca/{group}"))).collect();
        let plan = workspace.plan("cli-e2e", &["run:cli-e2e"], entries);
        let fixture = Self { workspace, plan };
        fixture.expect_runs(&RCA_GROUPS, "initial execution");
        fixture
    }

    pub(crate) fn expect_runs(&self, groups: &[&str], context: &str) {
        let (result, ran) = self.workspace.run_lane("cli-e2e", &self.plan, &[]);
        assert_eq!(result.exit_code, 0, "{context}: {}\n{}", result.stdout, result.stderr);
        let expected = groups.iter().map(|group| format!("cargo rca {group}::")).collect();
        assert_eq!(ran, expected, "{context}");
    }

    pub(crate) fn expect_after_edit(&self, file: &str, groups: &[&str]) {
        self.workspace.with_edit(file, || self.expect_runs(groups, file));
    }
}
