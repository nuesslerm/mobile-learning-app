use crate::nx_cache::Workspace;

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
