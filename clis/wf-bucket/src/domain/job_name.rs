//! A job's name as the Actions API renders it: `<caller job> / <job>` when a reusable workflow ran it, and a matrix job's parameters after it, in
//! parentheses (`deploy (libs-proxy)`, `flow-tests (2/4)`) or as the bare shard the lane jobs use (`rust-flow 16/29`). A matrix job skipped before it
//! expanded keeps its name expression (`matrix.n && format('rust-flow {0}/{1}', matrix.n, matrix.of) || 'rust-flow'`), which names its lane. Every
//! comparison against a job name goes through here.

fn is_shard(s: &str) -> bool {
    s.split_once('/').is_some_and(|(i, n)| [i, n].iter().all(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())))
}

/// Where the parameters a matrix job's name ends with start (at the space before them): a `(…)` group, or a bare `i/n` shard.
fn parameters_at(raw: &str) -> Option<usize> {
    if raw.ends_with(')') {
        return raw.rfind(" (");
    }
    raw.rfind(' ').filter(|at| is_shard(&raw[at + 1..]))
}

fn parameters(name: &str, at: usize) -> &str {
    let rest = &name[at + 1..];
    rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')).unwrap_or(rest)
}

/// The lane of a job whose name never expanded: the expression's fallback literal (`'rust-flow'`), else the first word of its format string.
pub fn unexpanded(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let body = trimmed.strip_prefix("${{").and_then(|b| b.strip_suffix("}}")).unwrap_or(trimmed);
    if !body.contains("matrix.") || !body.contains('\'') {
        return None;
    }
    let literals: Vec<&str> = body.split('\'').skip(1).step_by(2).collect();
    let lane = literals.iter().rev().find(|l| !l.is_empty() && !l.contains('{')).or_else(|| literals.first())?;
    Some(lane.split(" {").next().unwrap_or(lane).trim()).filter(|l| !l.is_empty())
}

/// The job's own name: everything up to the last ` / ` of the name proper dropped, the matrix parameters kept; an unexpanded name is its lane.
pub fn job_name(raw: &str) -> &str {
    if let Some(lane) = unexpanded(raw) {
        return lane;
    }
    let core = &raw[..parameters_at(raw).unwrap_or(raw.len())];
    core.rfind(" / ").map_or(raw, |at| &raw[at + 3..])
}

/// The job's own name and its matrix parameters apart: `("flow-tests", Some("2/4"))` for `run / flow-tests (2/4)` and for `flow-tests 2/4`.
pub fn split(raw: &str) -> (&str, Option<&str>) {
    let name = job_name(raw);
    parameters_at(name).map_or((name, None), |at| (&name[..at], Some(parameters(name, at))))
}

/// The job without its shard: `flow-tests` for `run / flow-tests (2/4)` and for `rust-flow 2/4`. Other matrix parameters stay.
pub fn stage(raw: &str) -> &str {
    match split(raw) {
        (stage, Some(params)) if is_shard(params) => stage,
        _ => job_name(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_called_workflows_prefix_is_dropped_and_a_plain_name_is_kept() {
        assert_eq!((job_name("run / flow-tests"), job_name("flow-tests"), job_name("a / b / c")), ("flow-tests", "flow-tests", "c"));
    }

    #[test]
    fn matrix_parameters_survive_and_a_slash_inside_them_is_not_a_prefix() {
        assert_eq!((job_name("run / deploy (libs-proxy)"), job_name("deploy (a / b)"), job_name("run / deploy (a / b)")), ("deploy (libs-proxy)", "deploy (a / b)", "deploy (a / b)"));
    }

    #[test]
    fn a_shard_suffix_is_dropped_by_stage_only() {
        assert_eq!((stage("run / flow-tests (2/4)"), stage("flow-tests (1/1)"), stage("run / deploy (libs-proxy)"), stage("flow-tests")), ("flow-tests", "flow-tests", "deploy (libs-proxy)", "flow-tests"));
        assert_eq!(job_name("run / flow-tests (2/4)"), "flow-tests (2/4)");
    }

    #[test]
    fn given_a_lane_shard_named_without_parentheses_when_parsed_then_it_reads_like_the_parenthesised_form() {
        // Given the lane jobs' bare `<lane> i/n`, alone and behind a caller, and the parenthesised form
        let (bare, called, parenthesised) = ("rust-flow 16/29", "android 1/2 / android-e2e-tests 1/2", "rust-flow (16/29)");
        // When each is split, staged and named
        // Then both forms give the lane and the shard, and the caller's own shard is not mistaken for the job's
        assert_eq!((split(bare), split(parenthesised)), (("rust-flow", Some("16/29")), ("rust-flow", Some("16/29"))));
        assert_eq!((stage(bare), job_name(bare), job_name(called), stage(called)), ("rust-flow", "rust-flow 16/29", "android-e2e-tests 1/2", "android-e2e-tests"));
        // and a last word that is not a shard stays part of the name
        assert_eq!((split("android-e2e-tests sample 2"), stage("flow 1/x")), (("android-e2e-tests sample 2", None), "flow 1/x"));
    }

    #[test]
    fn given_a_skipped_matrix_job_whose_name_never_expanded_when_parsed_then_it_is_its_lane() {
        // Given the name expression as the API lists a skipped lane job, bare and in its `${{ }}`
        let raw = "matrix.n && format('rust-flow {0}/{1}', matrix.n, matrix.of) || 'rust-flow'";
        let wrapped = "${{ matrix.n && format('node-flow {0}/{1}', matrix.n, matrix.of) || 'node-flow' }}";
        // When it is named, split and staged
        // Then every reading is the lane, never the expression
        assert_eq!((job_name(raw), stage(raw), split(raw)), ("rust-flow", "rust-flow", ("rust-flow", None)));
        assert_eq!((job_name(wrapped), unexpanded("${{ format('cli-e2e {0}/{1}', matrix.n, matrix.of) }}")), ("node-flow", Some("cli-e2e")));
        // and an ordinary name is no expression
        assert_eq!((unexpanded("rust-flow 16/29"), unexpanded("Expo deploy · web export")), (None, None));
    }
}
