//! What a use case leaves in the trace when it runs, against the span contract both languages share.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;
use use_case::testing::Traced;
use use_case::{blocking, Handler, Message, UseCase};

type Fields = BTreeMap<String, String>;

#[derive(Clone, Default)]
struct Spans(Arc<Mutex<Vec<(Id, Fields)>>>);

struct Read<'a>(&'a mut Fields);

impl Visit for Read<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.insert(field.name().to_string(), format!("{value:?}").trim_matches('"').to_string());
    }
}

impl<S: tracing::Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Spans {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let mut fields = Fields::from([("span".to_string(), attributes.metadata().name().to_string())]);
        if let Some(parent) = context.lookup_current() {
            fields.insert("parent".to_string(), parent.name().to_string());
        }
        attributes.record(&mut Read(&mut fields));
        self.0.lock().unwrap().push((id.clone(), fields));
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, _: Context<'_, S>) {
        let mut spans = self.0.lock().unwrap();
        let (_, fields) = spans.iter_mut().rev().find(|(own, _)| own == id).unwrap();
        values.record(&mut Read(fields));
    }
}

impl Spans {
    fn watch(&self) -> tracing::subscriber::DefaultGuard {
        tracing::subscriber::set_default(tracing_subscriber::registry().with(self.clone()))
    }

    fn seen(&self) -> Vec<Fields> {
        self.0.lock().unwrap().iter().map(|(_, fields)| fields.clone()).collect()
    }
}

struct Halve(u32);

impl Message for Halve {
    type Output = u32;
    type Error = &'static str;
}

struct HalveHandler;

impl Handler<Halve> for HalveHandler {
    async fn handle(&self, Halve(number): Halve) -> Result<u32, &'static str> {
        tracing::info_span!("db").in_scope(|| ());
        if number % 2 == 0 {
            Ok(number / 2)
        } else {
            Err("odd")
        }
    }
}

struct Wait;

impl Message for Wait {
    type Output = ();
    type Error = ();
}

struct WaitHandler;

impl Handler<Wait> for WaitHandler {
    async fn handle(&self, _: Wait) -> Result<(), ()> {
        std::future::pending().await
    }
}

fn field<'a>(span: &'a Fields, name: &str) -> Option<&'a str> {
    span.get(name).map(String::as_str)
}

#[tokio::test]
async fn given_a_bound_handler_when_it_answers_and_when_it_refuses_then_each_run_is_one_span_named_after_the_message_with_its_outcome_and_its_io_below_it() {
    // Given a handler bound to its message, held by two callers
    let spans = Spans::default();
    let _watching = spans.watch();
    let halve = UseCase::bind(HalveHandler);
    let other = halve.clone();

    // When one run succeeds and one fails
    let answers = (halve.run(Halve(4)).await, other.run(Halve(3)).await);

    // Then the callers get the handler's own answers
    assert_eq!(answers, (Ok(2), Err("odd")));
    // and each run is a span with its outcome, an error only when it failed, and what the handler does is inside it
    let seen = spans.seen();
    let told: Vec<_> = seen.iter().map(|span| (field(span, "otel.name").or(field(span, "span")), field(span, "app.outcome"), field(span, "otel.status_code"), field(span, "parent"))).collect();
    assert_eq!(told, [(Some("app.Halve"), Some("ok"), None, None), (Some("db"), None, None, Some("app")), (Some("app.Halve"), Some("error"), Some("ERROR"), None), (Some("db"), None, None, Some("app"))]);
}

#[tokio::test]
async fn given_a_run_whose_caller_goes_away_when_it_is_dropped_then_its_span_says_it_was_cancelled() {
    // Given a use case that never answers
    let spans = Spans::default();
    let _watching = spans.watch();
    let wait = UseCase::bind(WaitHandler);

    // When its caller stops waiting
    tokio::select! { biased; _ = wait.run(Wait) => unreachable!("it never answers"), () = std::future::ready(()) => {} }

    // Then the span does not claim an answer
    assert_eq!(field(&spans.seen()[0], "app.outcome"), Some("cancelled"));
}

#[tokio::test]
async fn given_the_shared_span_contract_when_a_use_case_runs_then_its_span_has_the_contracts_name_and_attributes() {
    // Given the contract of the `app` span
    let contract: serde_json::Value = serde_json::from_str(include_str!("../../../logging/spans.json")).unwrap();
    let app = &contract["spans"]["app"];
    let spans = Spans::default();
    let _watching = spans.watch();

    // When a use case runs
    UseCase::bind(HalveHandler).run(Halve(2)).await.unwrap();

    // Then its name and attributes are the contract's
    let seen = &spans.seen()[0];
    assert_eq!(field(seen, "otel.name").unwrap(), app["name"].as_str().unwrap().replace("{use_case}", "Halve"));
    assert!(app["attributes"].as_array().unwrap().iter().all(|key| seen.contains_key(key.as_str().unwrap())), "{seen:?}");
}

#[tokio::test]
async fn given_a_watched_thread_when_use_cases_answer_refuse_and_are_given_up_then_the_answered_ones_are_listed_by_name_with_their_outcomes() {
    // Given a watched thread
    let traced = Traced::default();
    let _watching = traced.watch();

    // When one use case answers and refuses, and another is given up
    let halve = UseCase::bind(HalveHandler);
    let _ = (halve.run(Halve(4)).await, halve.run(Halve(3)).await);
    let wait = UseCase::bind(WaitHandler);
    tokio::select! { biased; _ = wait.run(Wait) => unreachable!("it never answers"), () = std::future::ready(()) => {} }

    // Then only the first is listed, with both outcomes in order
    assert_eq!(traced.answered(), BTreeMap::from([("Halve".to_string(), vec!["ok".to_string(), "error".to_string()])]));
}

struct Third(u32);

impl blocking::Message for Third {
    type Output = u32;
    type Error = &'static str;
}

struct ThirdHandler;

impl blocking::Handler<Third> for ThirdHandler {
    fn handle(&mut self, Third(number): Third) -> Result<u32, &'static str> {
        tracing::info_span!("db").in_scope(|| ());
        if number % 3 == 0 {
            Ok(number / 3)
        } else {
            Err("a rest")
        }
    }
}

#[test]
fn given_a_blocking_use_case_when_it_answers_and_when_it_refuses_then_its_spans_are_those_of_an_async_one() {
    // Given a handler of a synchronous program
    let spans = Spans::default();
    let _watching = spans.watch();
    let mut third = blocking::UseCase::bind(ThirdHandler);

    // When one run succeeds and one fails
    let answers = (third.run(Third(9)), third.run(Third(4)));

    // Then the answers are its own, and each run is a span with its outcome and its I/O below it
    assert_eq!(answers, (Ok(3), Err("a rest")));
    let seen = spans.seen();
    let told: Vec<_> = seen.iter().map(|span| (field(span, "otel.name").or(field(span, "span")), field(span, "app.outcome"), field(span, "otel.status_code"), field(span, "parent"))).collect();
    assert_eq!(told, [(Some("app.Third"), Some("ok"), None, None), (Some("db"), None, None, Some("app")), (Some("app.Third"), Some("error"), Some("ERROR"), None), (Some("db"), None, None, Some("app"))]);
}
