//! A child process and a connection are traced without a word from the caller.
use std::collections::BTreeMap;
use std::net::TcpListener;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::Layer;

const SOON: Duration = Duration::from_secs(10);

type Fields = BTreeMap<String, String>;

#[derive(Clone, Default)]
struct Spans(Arc<Mutex<Vec<(Id, Fields)>>>);

struct Read<'a>(&'a mut Fields);

impl Visit for Read<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.insert(field.name().to_string(), format!("{value:?}").trim_matches('"').to_string());
    }
}

impl<S: tracing::Subscriber> Layer<S> for Spans {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, _: Context<'_, S>) {
        let mut fields = Fields::from([("span".to_string(), attributes.metadata().name().to_string())]);
        attributes.record(&mut Read(&mut fields));
        self.0.lock().unwrap().push((id.clone(), fields));
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, _: Context<'_, S>) {
        let mut spans = self.0.lock().unwrap();
        let (_, fields) = spans.iter_mut().rev().find(|(own, _)| own == id).unwrap();
        values.record(&mut Read(fields));
    }
}

fn traced(work: impl FnOnce()) -> Vec<Fields> {
    let spans = Spans::default();
    tracing::subscriber::with_default(tracing_subscriber::registry().with(spans.clone()), work);
    let seen = spans.0.lock().unwrap();
    seen.iter().map(|(_, fields)| fields.clone()).collect()
}

#[test]
fn every_child_process_is_a_span_that_says_how_it_ended_and_hides_its_arguments() {
    // Given a child that works, one that fails, one that cannot start and one the caller follows itself
    // When each is started
    let spans = traced(|| {
        waits::output(Command::new("/bin/echo").arg("a-secret"), SOON).unwrap();
        waits::status(Command::new("sh").args(["-c", "exit 3"]), SOON).unwrap();
        waits::output(&mut Command::new("no-such-program"), SOON).unwrap_err();
        waits::spawn(&mut Command::new("true")).unwrap().wait().unwrap();
    });

    // Then each is one span named by its program, with its outcome and the place that started it
    let told: Vec<_> = spans.iter().map(|span| (span["otel.name"].as_str(), span["api.outcome"].as_str(), span.get("process.exit_code").map(String::as_str))).collect();
    assert_eq!(told, [("process.run.echo", "ok", Some("0")), ("process.run.sh", "error", Some("3")), ("process.run.no-such-program", "error", None), ("process.start.true", "ok", None)]);
    assert!(spans.iter().all(|span| span["caller.file"].ends_with("spans.rs")));
    // and no argument is in any of them
    assert!(!format!("{spans:?}").contains("a-secret"));
}

#[test]
fn a_connection_is_a_span_and_ends_at_its_deadline() {
    // Given a port that answers and one that is closed
    let open = TcpListener::bind("127.0.0.1:0").unwrap();
    let answering = open.local_addr().unwrap();
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();

    // When both are connected to, the second also with no time left
    let spans = traced(|| {
        waits::connect(answering, SOON).unwrap();
        waits::connect(closed, SOON).unwrap_err();
        assert_eq!(waits::connect(closed, Duration::ZERO).unwrap_err().kind(), std::io::ErrorKind::TimedOut);
    });

    // Then each is one span with its address and outcome
    let told: Vec<_> = spans.iter().map(|span| (span["span"].as_str(), span["network.peer.address"].clone(), span["api.outcome"].as_str())).collect();
    assert_eq!(told, [("socket.connect", answering.to_string(), "ok"), ("socket.connect", closed.to_string(), "error"), ("socket.connect", closed.to_string(), "error")]);
}

#[test]
fn a_tokio_child_is_a_span_like_any_other_and_one_past_its_deadline_is_killed() {
    // Given children that work, fail, cannot start, hang, are followed by their caller and are only started
    let program = |line: &str| {
        let mut command = tokio::process::Command::new("sh");
        command.args(["-c", line]);
        command
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();

    // When each is started
    let spans = traced(|| {
        runtime.block_on(async {
            assert_eq!(waits::output_async(&mut program("echo a-secret"), SOON).await.unwrap().stdout, b"a-secret\n");
            waits::output_async(&mut program("exit 3"), SOON).await.unwrap();
            waits::output_async(&mut tokio::process::Command::new("no-such-program"), SOON).await.unwrap_err();
            let hung = waits::output_async(&mut program("exec sleep 60"), Duration::from_millis(50)).await.unwrap_err();
            assert_eq!((hung.kind(), hung.to_string()), (std::io::ErrorKind::TimedOut, "the child to exit did not happen within 50 ms".to_string()));
            let followed = waits::run_async(&mut program("exit 4"), async |mut child: tokio::process::Child| ("followed", child.wait().await.ok())).await;
            assert_eq!(followed.unwrap(), "followed");
            waits::spawn_async(&mut program("true")).unwrap().wait().await.unwrap();
        })
    });

    // Then each is one span with its outcome and the place that started it, and no argument
    let told: Vec<_> = spans.iter().map(|span| (span["otel.name"].as_str(), span["api.outcome"].as_str(), span.get("process.exit_code").map(String::as_str))).collect();
    let run = "process.run.sh";
    assert_eq!(told, [(run, "ok", Some("0")), (run, "error", Some("3")), ("process.run.no-such-program", "error", None), (run, "error", None), (run, "error", Some("4")), ("process.start.sh", "ok", None)]);
    assert!(spans.iter().all(|span| span["caller.file"].ends_with("spans.rs")));
    assert!(!format!("{spans:?}").contains("a-secret"));
}
