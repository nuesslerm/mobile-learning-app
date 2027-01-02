pub mod measured;
pub mod records;
pub mod regression;
pub mod report;

#[cfg(test)]
mod tests {
    use super::records::Regression;

    #[test]
    fn given_a_regression_when_serialised_and_read_back_then_it_is_unchanged() {
        let r = Regression { perf_run_id: "b".into(), metric: "frame_p95_ms".into(), baseline_perf_run_id: "a".into(), baseline: 10.0, value: 20.0, delta_pct: 100.0, verdict: "regressed".into() };
        let back: Regression = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
    }
}
