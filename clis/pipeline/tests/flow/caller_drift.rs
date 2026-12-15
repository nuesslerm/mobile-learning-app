//! The caller `cold-ci.yml` shares one pipeline with the rest: it holds its trigger, name, concurrency group, permissions and
//! `with:`, and no job logic.
use crate::support::repo_root;

fn workflow(name: &str) -> String {
    std::fs::read_to_string(repo_root().join(".github/workflows").join(name)).unwrap_or_else(|e| panic!("{name} is readable: {e}"))
}

/// The text of one job, from its key to the next job (or the end).
fn job_block<'a>(text: &'a str, job: &str) -> &'a str {
    let start = text.find(&format!("\n  {job}:\n")).unwrap_or_else(|| panic!("job {job} exists")) + 1;
    let rest = &text[start..];
    let mut offset = rest.find('\n').map_or(rest.len(), |n| n + 1);
    for line in rest[offset..].split_inclusive('\n') {
        if !line.trim().is_empty() && !line.trim_start().starts_with('#') && line.len() - line.trim_start().len() <= 2 {
            break;
        }
        offset += line.len();
    }
    &rest[..offset]
}

#[test]
fn the_pipeline_group_scheme_guards_shards_by_workflow_deploys_by_target_and_the_rotating_login_globally() {
    // Given the pipeline's text
    let text = workflow("pipeline.yml");

    // When every `group:` line under a `concurrency:` key is read
    let groups: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with("group:")).collect();
    let cancels: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with("cancel-in-progress:")).collect();

    // Then the sharded jobs name github.workflow, the deploy jobs name the app only, and no job is guarded by a group that ends in a run id
    assert_eq!(groups.len(), 7, "seven jobs have a concurrency group: {groups:?}");
    for job in ["core-tests", "integration", "cli-e2e-tests"] {
        let prefix = format!("group: ${{{{ format('hosted-{job}-{{0}}-");
        let hits: Vec<&&str> = groups.iter().filter(|g| g.trim_start().starts_with(&prefix)).collect();
        assert_eq!(hits.len(), 1, "one group follows hosted-{job}-<workflow>-<key>: {groups:?}");
        assert!(hits[0].contains(", github.workflow, "), "{job} passes github.workflow as the first argument: {}", hits[0]);
    }
    let line = "group: ${{ format('hosted-deploy-build-{0}', matrix.app) }}";
    assert!(groups.iter().any(|g| g.trim() == line), "deploy-build is guarded per app across workflows: {groups:?}");
    for (job, group) in [("mac-rca-test", "rca-test-deploy-mac"), ("azure-rca-test", "rca-test-deploy-azure")] {
        assert!(job_block(&text, job).lines().any(|line| line.trim() == format!("group: {group}")), "{job} is guarded by {group}");
        assert_eq!(groups.iter().filter(|line| line.trim() == format!("group: {group}")).count(), 1, "{group} belongs to {job} alone");
    }
    // and the second Codex login, whose refresh token rotates on use, is held by one job at a time across every workflow and run: one fixed group, no workflow or run in its name
    assert_eq!(groups.iter().filter(|g| g.trim() == "group: codex-ci-login").count(), 1, "the login group is fixed: {groups:?}");
    assert!(groups.iter().all(|g| !g.contains("run_id")), "no group ends in a run id: {groups:?}");
    assert_eq!(cancels.len(), groups.len(), "every group states cancel-in-progress");
    assert!(cancels.iter().all(|c| c.trim() == "cancel-in-progress: false"), "no group cancels a running job: {cancels:?}");
}

#[test]
fn every_sharded_test_job_of_the_pipeline_puts_its_shard_index_before_its_shard_key_in_its_concurrency_group_and_the_deploy_groups_have_none() {
    // Given the pipeline's jobs
    let text = workflow("pipeline.yml");

    for (job, group, keys) in [
        ("core-tests", "hosted-core-tests-{0}-{1}-{2}{3}", "core_shard_keys"),
        ("integration-tests", "hosted-integration-{0}-{1}-{2}", "integration_shard_keys"),
        ("cli-e2e-tests", "hosted-cli-e2e-tests-{0}-{1}-{2}{3}", "cli_e2e_shard_keys"),
    ] {
        // When the group of a sharded job is read
        let block = job_block(&text, job);
        let spelled = block.lines().find(|l| l.trim_start().starts_with("group: ")).unwrap_or_else(|| panic!("{job} has a concurrency group"));

        // Then the workflow, the matrix shard and only then the shard's key make the name, so two shards of one run never share a group, and nothing is cancelled for a newer one
        assert!(spelled.contains(&format!("format('{group}', github.workflow, matrix.shard, fromJSON(needs.plan.outputs.{keys})[matrix.shard]")), "{job}: {spelled}");
        assert!(block.contains("      cancel-in-progress: false\n"), "{job} never cancels a running job");
    }
    // And the image build group stays per app
    assert!(text.contains("group: ${{ format('hosted-deploy-build-{0}', matrix.app) }}"));
}

#[test]
fn the_rotating_codex_login_is_reachable_only_from_a_push_to_dev_of_the_owners_repository_and_the_vault_token_is_in_one_step_of_its_job() {
    // Given the pipeline's codex job and every workflow that calls the pipeline
    let pipeline = workflow("pipeline.yml");
    let job = job_block(&pipeline, "codex-session-proof");
    let callers: Vec<String> = std::fs::read_dir(repo_root().join(".github/workflows")).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".yml") && workflow(n).contains("uses: ./.github/workflows/pipeline.yml")).collect();

    // When its condition, its concurrency and where the vault token appears are read
    let cond = job.lines().find(|l| l.starts_with("    if:")).expect("the job has a condition");
    let token_steps = job.split("\n      - ").filter(|step| step.contains("BWS_CI_DEPLOY_ACCESS_TOKEN")).count();

    // Then only a push to dev of a repository that is not a fork reaches it (no pull request, dispatch or fork), one job at a time across runs
    for part in ["github.event_name == 'push'", "github.ref == 'refs/heads/dev'", "github.event.repository.fork == false", "needs.plan.outputs.is_head == 'true'"] {
        assert!(cond.contains(part), "{part} in {cond}");
    }
    assert!(job.contains("    concurrency:\n      group: codex-ci-login\n      cancel-in-progress: false\n"), "{job}");
    // And the vault token is in the one step that runs the verb, which gives it to no child, and no workflow that calls the pipeline is triggered by a pull request
    assert_eq!(token_steps, 1, "the vault token is in one step: {job}");
    assert!(job.contains("wf mimic exec --clis real:codex-ci --skip-when-empty"), "{job}");
    assert!(!callers.is_empty());
    for caller in callers {
        assert!(!workflow(&caller).contains("pull_request"), "{caller} calls the pipeline and is triggered by a pull request");
    }
}
