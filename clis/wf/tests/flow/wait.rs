//! `wf wait`: a shell script waits for an event through `until` (a probe) or `retry` (an operation with a backoff), and a miss names it.
use crate::support::{run_wf, RunOpts};

#[test]
fn until_returns_once_the_probe_holds_and_names_the_event_it_never_saw() {
    // Given a marker file a probe looks for, and a probe that never holds
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("ready");
    std::fs::write(&marker, "").unwrap();
    let marker = marker.to_string_lossy().into_owned();
    // When each is waited for
    let seen = run_wf(&["wait", "until", "the marker exists", "--within", "5s", "--", "test", "-f", &marker], &RunOpts::default());
    let missed = run_wf(&["wait", "until", "the port to open", "--within", "200ms", "--", "false"], &RunOpts::default());
    // Then the first returns 0 and the second fails naming what never happened
    assert_eq!(seen.exit_code, 0, "{}", seen.stderr);
    assert_eq!(missed.exit_code, 1, "{}", missed.stderr);
    assert!(missed.stderr.contains("the port to open did not happen within 200 ms"), "{}", missed.stderr);
}

#[test]
fn retry_passes_the_operations_output_through_and_fails_with_its_last_exit_code() {
    // Given an operation that succeeds with output, and one that always exits 7
    // When each is retried
    let ok = run_wf(&["wait", "retry", "the listing", "--attempts", "3", "--first", "1ms", "--", "echo", "listed"], &RunOpts::default());
    let broken = run_wf(&["wait", "retry", "the download", "--attempts", "2", "--first", "1ms", "--", "sh", "-c", "exit 7"], &RunOpts::default());
    // Then the output passes through, and the failure keeps the last code and names the attempts
    assert_eq!(ok.exit_code, 0, "{}", ok.stderr);
    assert_eq!(ok.stdout.trim(), "listed");
    assert_eq!(broken.exit_code, 7, "{}", broken.stderr);
    assert!(broken.stderr.contains("the download failed 2 times, last: 7"), "{}", broken.stderr);
}
