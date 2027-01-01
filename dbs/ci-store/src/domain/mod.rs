pub mod breakdown;
pub mod compiler_report;
pub mod jobs;
pub mod metrics;
pub mod plan;
pub mod records;
pub mod report;
pub mod rows;
pub mod run_page;
pub mod tests_report;
pub mod traces;

#[cfg(test)]
mod tests {
    use super::records::CiConcurrency;

    #[test]
    fn given_a_concurrency_sample_when_serialised_and_read_back_then_it_is_unchanged() {
        let c = CiConcurrency { run_id: "1".into(), phase: "start".into(), ts: 5, workflow: "ci".into(), busy: 2, queued: 1, runs_active: 1, cap: 20, headroom: 18 };
        let back: CiConcurrency = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
pub mod budget;
