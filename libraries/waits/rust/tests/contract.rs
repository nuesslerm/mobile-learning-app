//! The waits against real time and a real child process; every bound below is the deadline under test, not a pause.
use std::process::Command;
use std::time::Duration;

use waits::{pace, pace_async, poll_until_async, retry, retry_async, wait_until, wait_until_async, Backoff};

const POLICY: Backoff = Backoff { first: Duration::from_millis(1), longest: Duration::from_millis(4), attempts: 3 };

#[test]
fn an_event_that_happens_ends_the_wait_with_its_value() {
    // Given a probe that sees the event on its third look
    let mut looks = 0;

    // When the wait runs
    let found = wait_until("the third look", Duration::from_secs(5), || {
        looks += 1;
        (looks == 3).then_some(looks)
    });

    // Then it returns what the probe saw, after exactly three looks
    assert_eq!(found, Ok(3));
}

#[test]
fn an_event_that_never_happens_fails_naming_it_and_its_deadline() {
    // Given a probe that never sees the event
    // When the wait runs with a short deadline
    let missed = wait_until::<()>("the port to open", Duration::from_millis(20), || None).unwrap_err();

    // Then the error names what never happened and the deadline
    assert_eq!(missed.to_string(), "the port to open did not happen within 20 ms");
}

#[test]
fn a_child_that_exits_is_waited_for_and_its_status_returned() {
    // Given a child that exits on its own
    let mut child = Command::new("true").spawn().unwrap();

    // When its exit is waited for
    let status = wait_until("true to exit", Duration::from_secs(10), || child.try_wait().ok().flatten()).unwrap();

    // Then the status is its own
    assert!(status.success());
}

#[test]
fn a_retried_operation_returns_its_first_success_and_gives_up_after_its_attempts() {
    // Given an operation that fails once, and one that always fails
    let mut calls = 0;
    let once = retry("flaky", POLICY, || {
        calls += 1;
        if calls < 2 { Err("not yet") } else { Ok(calls) }
    });
    let never = retry::<(), _>("broken", POLICY, || Err("down")).unwrap_err();

    // Then the first succeeds on its second attempt and the second names its attempts and last error
    assert_eq!(once.unwrap(), 2);
    assert_eq!(never.to_string(), "broken failed 3 times, last: down");
}

#[tokio::test]
async fn the_async_waits_behave_like_the_blocking_ones() {
    // Given an async probe that sees the event on its second look, and an async operation that always fails
    let mut looks = 0;
    let found = wait_until_async("the second look", Duration::from_secs(5), || {
        looks += 1;
        let seen = looks == 2;
        async move { seen.then_some(()) }
    })
    .await;
    let never = retry_async::<(), _>("broken", POLICY, || async { Err("down") }).await.unwrap_err();

    // Then the wait ends on the event and the retry names its attempts
    assert!(found.is_ok());
    assert_eq!(never.attempts, 3);
}

#[tokio::test]
async fn an_async_probe_may_borrow_its_client_mutably_across_an_await() {
    // Given a client whose reads need it mutably and await, which sees the event on its third read
    struct Client(u32);
    impl Client {
        async fn read(&mut self) -> u32 {
            tokio::task::yield_now().await;
            self.0 += 1;
            self.0
        }
    }
    let mut client = Client(0);

    // When the wait reads through it
    let seen = wait_until_async("the third read", Duration::from_secs(5), async || Some(client.read().await).filter(|n| *n == 3)).await;

    // Then it ends on that read
    assert_eq!(seen.ok(), Some(3));
}

#[test]
fn a_pace_lets_its_duration_pass_and_no_less() {
    // Given a pacing of a held touch
    let started = std::time::Instant::now();

    // When it runs
    pace("a touch is held", Duration::from_millis(30));

    // Then at least that long has passed
    assert!(started.elapsed() >= Duration::from_millis(30));
}

#[tokio::test]
async fn an_async_pace_lets_its_duration_pass_and_no_less() {
    // Given a pacing of gesture frames on tokio
    let started = std::time::Instant::now();

    // When it runs
    pace_async("a gesture frame", Duration::from_millis(30)).await;

    // Then at least that long has passed
    assert!(started.elapsed() >= Duration::from_millis(30));
}

#[tokio::test]
async fn a_sync_probe_waits_on_tokio_until_the_event_or_the_deadline() {
    // Given a probe that sees the event on its third look, and one that never does
    let mut looks = 0;

    // When each is waited for
    let found = poll_until_async("the third look", Duration::from_secs(5), || {
        looks += 1;
        (looks == 3).then_some(looks)
    })
    .await;
    let missed = poll_until_async::<()>("never", Duration::from_millis(20), || None).await.unwrap_err();

    // Then the first returns its value and the second names what never happened
    assert_eq!(found.unwrap(), 3);
    assert_eq!(missed.what, "never");
}

#[test]
fn a_child_that_finishes_returns_its_output_and_one_that_hangs_is_killed_at_the_deadline() {
    // Given a child that prints and one that sleeps far past the deadline
    let mut quick = Command::new("echo");
    let mut hung = Command::new("sleep");

    // When each runs under a deadline
    let done = waits::output(quick.arg("hi"), Duration::from_secs(10)).unwrap();
    let started = std::time::Instant::now();
    let late = waits::output(hung.arg("30"), Duration::from_millis(100)).unwrap_err();
    let unfinished = waits::status(Command::new("sleep").arg("30"), Duration::from_millis(100)).unwrap_err();

    // Then the first returns its stdout, the others time out quickly
    assert_eq!(String::from_utf8_lossy(&done.stdout).trim(), "hi");
    assert_eq!(late.kind(), std::io::ErrorKind::TimedOut);
    assert_eq!(unfinished.kind(), std::io::ErrorKind::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(10));
}
