//! What one attempt of a model is measured by: its adapter tells it the deltas and the tokens, and it reports section boundaries and the final outcome.
use crate::domain::problem::{parts::SECTIONS, Answer, Source};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use telemetry_model::model::Progress;
use tokio::time::Instant;

#[derive(Clone)]
pub struct Attempt {
    answer: String,
    input: &'static str,
    follow_up: bool,
    generation: u64,
    level: u8,
    repair: bool,
    role: &'static str,
    backup: bool,
    start: Instant,
    expired: Arc<AtomicBool>,
    now: fn() -> Instant,
}

fn input_type(source: Option<&Source>) -> &'static str {
    // Capture acceptance moves PNG bytes to the problem store before scheduling.
    match source.map(|s| (s.ax().is_some(), s.kind == "image" || s.image.is_some())) {
        Some((true, true)) => "hybrid",
        Some((true, false)) => "ax",
        Some((false, true)) => "image",
        _ => "text",
    }
}

impl Attempt {
    pub fn routing(mut self, incoming: &Source) -> Self {
        self.role = "route";
        self.input = input_type(Some(incoming));
        self.follow_up = true;
        self
    }

    #[cfg(feature = "testing")]
    pub fn first_solution(&self) -> bool {
        self.level == 0 && !self.repair && self.role == "solution"
    }

    pub fn new(answer: &Answer, repair: bool, start: Instant, now: fn() -> Instant) -> Self {
        Self {
            answer: answer.id.clone(),
            input: input_type(answer.sources.last()),
            follow_up: answer.previous.is_some() || answer.parent.is_some(),
            generation: answer.generation,
            level: answer.level,
            repair,
            role: "solution",
            backup: false,
            start,
            expired: Arc::default(),
            now,
        }
    }

    pub fn role(mut self, role: &'static str) -> Self {
        self.role = role;
        self
    }

    pub fn mark_backup(&mut self) {
        self.backup = true;
    }

    pub fn backup_solution(&self) -> bool {
        self.backup && self.role == "solution" && !self.repair
    }

    pub fn deadline(&self) {
        self.expired.store(true, Ordering::Relaxed);
    }

    fn elapsed(&self) -> u64 {
        (self.now)().saturating_duration_since(self.start).as_millis() as u64
    }

    pub fn span(&self, model: &str, index: usize) -> tracing::Span {
        tracing::info_span!(
            "llm.chat",
            otel.kind = "client",
            openinference.span.kind = "LLM",
            llm.model_name = model,
            reader.answer = %self.answer,
            reader.generation = self.generation,
            reader.level = self.level,
            reader.role = self.role,
            reader.repair = self.repair,
            reader.attempt = index,
            reader.request_id = tracing::field::Empty,
            reader.provider_finished = tracing::field::Empty,
            reader.first_text_ms = tracing::field::Empty,
            reader.outcome = tracing::field::Empty,
            reader.failure = tracing::field::Empty,
            reader.variant = tracing::field::Empty,
            reader.first_activity_ms = tracing::field::Empty,
            reader.usage.input = tracing::field::Empty,
            reader.usage.output = tracing::field::Empty,
            app.contract = tracing::field::Empty,
            app.invocation.id = tracing::field::Empty,
            gen_ai.provider.name = tracing::field::Empty,
            gen_ai.request.model = tracing::field::Empty,
            app.observation.method = tracing::field::Empty,
            app.outcome = tracing::field::Empty,
            app.model.first_activity_ms = tracing::field::Empty,
            app.model.first_text_ms = tracing::field::Empty,
            app.model.duration_ms = tracing::field::Empty,
            app.usage.input = tracing::field::Empty,
            app.usage.output = tracing::field::Empty,
            app.reported_cost = tracing::field::Empty,
            app.reasoning.effort = tracing::field::Empty,
        )
    }

    pub fn begin(&self, model: &str) -> Measurement<'_> {
        Measurement {
            attempt: self,
            model: model.to_owned(),
            provider: "opencode",
            progress: Progress::starting(self.elapsed()),
            failure: None,
            accepted: false,
            request_id: None,
            replay: None,
            variant: None,
            parts: Parts::default(),
        }
    }
}

#[derive(Default, Serialize)]
struct Times {
    start_ms: u64,
    first_ms: Option<u64>,
    finish_ms: Option<u64>,
}

#[derive(Default)]
struct Parts {
    times: BTreeMap<&'static str, Times>,
    current: Option<&'static str>,
    heading: String,
    content: bool,
}

impl Parts {
    fn push(&mut self, delta: &str, ms: u64) {
        for piece in delta.split_inclusive('\n') {
            if !self.content {
                let candidate = piece.trim_end_matches('\n');
                if self.heading.len() + candidate.len() <= 24 {
                    self.heading.push_str(candidate);
                    if let Some(part) = self
                        .heading
                        .strip_prefix("## ")
                        .and_then(|title| SECTIONS.into_iter().find(|name| *name == title.trim_end()))
                    {
                        if piece.ends_with('\n') {
                            self.finish(ms);
                            self.current = Some(part);
                            self.times.entry(part).or_insert(Times {
                                start_ms: ms,
                                ..Times::default()
                            });
                            self.heading.clear();
                            continue;
                        }
                    }
                    if !piece.ends_with('\n') && ("## ".starts_with(&self.heading) || self.heading.starts_with("## ")) {
                        continue;
                    }
                }
                self.content = true;
            }
            if !piece.trim().is_empty() {
                if let Some(times) = self.current.and_then(|key| self.times.get_mut(key)) {
                    times.first_ms.get_or_insert(ms);
                }
            }
            if piece.ends_with('\n') {
                self.content = false;
                self.heading.clear();
            }
        }
    }

    fn finish(&mut self, ms: u64) {
        if let Some(times) = self.current.take().and_then(|key| self.times.get_mut(key)) {
            times.finish_ms = Some(ms);
        }
    }
}

pub struct Measurement<'a> {
    attempt: &'a Attempt,
    model: String,
    progress: Progress,
    pub failure: Option<&'static str>,
    pub accepted: bool,
    pub request_id: Option<String>,
    pub(crate) replay: Option<rca_cli_driver::infrastructure::replay::Replay>,
    pub provider: &'static str,
    pub variant: Option<&'static str>,
    parts: Parts,
}

impl Measurement<'_> {
    pub fn activity(&mut self) {
        self.progress.activity(self.attempt.elapsed());
    }

    pub fn provider_error(&mut self, error: &Value) {
        self.progress.error = Some(match error["data"]["statusCode"].as_u64() {
            Some(429) => "rate_limited",
            Some(401 | 403) => "access_denied",
            Some(500..=599) => "provider_unavailable",
            Some(400..=499) => "request_rejected",
            _ => "provider_error",
        });
    }

    pub fn fail(&mut self) {
        self.progress.error.get_or_insert("error");
    }

    fn outcome(&self) -> &'static str {
        self.progress.outcome(self.attempt.expired.load(Ordering::Relaxed))
    }

    pub fn report_progress(&self) {
        let a = self.attempt;
        tracing::info!(
            event = "reader.model_progress", request_id = self.request_id.as_deref(),
            input = a.input, follow_up = a.follow_up, role = a.role, model = %self.model, variant = self.variant,
            level = a.level, repair = a.repair,
            start_ms = self.progress.started, first_ms = self.progress.first, elapsed_ms = a.elapsed(),
            parts = %serde_json::json!(&self.parts.times)
        );
    }

    pub fn delta(&mut self, text: &str) {
        if !text.is_empty() {
            let at = self.attempt.elapsed();
            let first = self.progress.first.is_none();
            let section = self.parts.current;
            self.progress.text(at);
            self.parts.push(text, at);
            if self.request_id.is_some() && (first || section != self.parts.current) {
                self.report_progress();
            }
        }
    }

    pub fn claude_usage(&mut self, result: &Value) {
        self.progress.input = result["usage"]["input_tokens"].as_u64();
        self.progress.output = result["usage"]["output_tokens"].as_u64();
        self.progress.cost = result["total_cost_usd"].as_f64();
    }

    pub fn usage(&mut self, info: &Value) {
        if info["role"] == "assistant" && info["time"]["completed"].is_number() {
            self.progress.input = info["tokens"]["input"].as_u64();
            self.progress.output = info["tokens"]["output"].as_u64();
            self.progress.cost = info["cost"].as_f64();
        }
    }

    pub fn finish(&mut self) {
        self.progress.finished = true;
        self.parts.finish(self.attempt.elapsed());
    }
}

impl Drop for Measurement<'_> {
    fn drop(&mut self) {
        let a = self.attempt;
        let end = a.elapsed();
        if let Some(replay) = self.replay.take() {
            replay.finish(self.outcome());
        }
        // A subscription turn already records its model invocation in the CLI driver.
        if self.provider == "opencode" {
            let id = self.request_id.clone().unwrap_or_else(|| {
                let span = tracing::Span::current().id().map_or(0, |id| id.into_u64());
                format!("{}.{}.{}.{}", a.answer, a.generation, a.role, span)
            });
            let meta = serde_json::json!({"invocation":id,"provider":self.provider,"method":"stream",
                "requested_model":self.model,"effort":self.variant});
            match self.progress.observation(
                meta,
                end,
                a.expired.load(Ordering::Relaxed),
                &telemetry_model::redact::Redactor::default(),
            ) {
                Ok(item) => item.record(),
                Err(reason) => tracing::warn!(event = "model.metadata_rejected", reason),
            }
        }
        let parts = serde_json::json!(&self.parts.times);
        tracing::Span::current()
            .record("reader.request_id", self.request_id.as_deref())
            .record("reader.provider_finished", self.progress.finished)
            .record("reader.outcome", self.outcome())
            .record("reader.failure", self.failure)
            .record("reader.variant", self.variant)
            .record(
                "reader.first_activity_ms",
                self.progress.activity_ms.map(|t| t.saturating_sub(self.progress.started)),
            )
            .record(
                "reader.first_text_ms",
                self.progress.first.map(|t| t.saturating_sub(self.progress.started)),
            )
            .record("reader.usage.input", self.progress.input)
            .record("reader.usage.output", self.progress.output);
        tracing::info!(
            event = "reader.model_attempt", failure = self.failure, input = a.input, follow_up = a.follow_up,
            request_id = self.request_id.as_deref(),
            answer = %a.answer, generation = a.generation, level = a.level,
            repair = a.repair, role = a.role, provider = self.provider, model = %self.model, accepted = self.accepted,
            provider_finished = self.progress.finished, start_ms = self.progress.started,
            outcome = self.outcome(), first_activity_ms = self.progress.activity_ms,
            variant = self.variant, backup = a.backup,
            first_ms = self.progress.first, end_ms = end, parts = %parts,
            input_tokens = self.progress.input, output_tokens = self.progress.output,
            // Keep the numeric log field valid when the scrubber masks phone-length digit runs.
            reported_cost = self.progress.cost.map(|usd| (usd * 1_000_000.0).round() / 1_000_000.0)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn given_stored_pixels_when_routing_an_incoming_hybrid_then_both_attempts_keep_the_input_kind() {
        let source: Source = serde_json::from_value(serde_json::json!({
            "kind":"image","id":"id","text":"window","at":1,
            "desktop":{"sequence":1,"requested":"hybrid","ax":{"scope":"document","blocks":[]}}
        })).unwrap();
        assert_eq!(input_type(Some(&source)), "hybrid");
        use crate::testing::TEST_CLOCK;
        let attempt = Attempt::new(&Answer::default(), false, TEST_CLOCK(), TEST_CLOCK).routing(&source);
        assert!(attempt.follow_up);
        assert_eq!((attempt.input,attempt.role), ("hybrid","route"));
    }

    #[tokio::test(start_paused = true)]
    async fn given_parallel_providers_when_a_race_ends_then_report_why_each_stream_stopped() {
        use crate::testing::TEST_CLOCK;
        let attempt = Attempt::new(&Answer::default(), false, TEST_CLOCK(), TEST_CLOCK);
        let mut primary = attempt.begin("primary");
        let mut backup = attempt.begin("backup");
        let mut failure = attempt.begin("failed");
        let mut complete = attempt.begin("winner");
        assert_eq!(backup.outcome(), "cancelled");
        backup.provider_error(&serde_json::json!({"data":{"statusCode":429,"message":"private"}}));
        assert_eq!(backup.outcome(), "rate_limited");
        primary.activity();
        assert_eq!(primary.progress.first, None);
        failure.fail();
        complete.delta("## Answer\nTry one step");
        complete.finish();
        attempt.deadline();
        assert_eq!(primary.outcome(), "deadline");
        assert_eq!(backup.outcome(), "rate_limited");
        assert_eq!(failure.outcome(), "error");
        assert_eq!(complete.outcome(), "finished");
        assert!(primary.progress.activity_ms.is_some());
    }

    #[test]
    fn given_split_headers_when_a_stream_stops_then_only_finished_parts_get_an_end_time() {
        let mut parts = Parts::default();
        for (i, text) in [
            "#",
            "# Ques",
            "tion\n",
            "π\n## ",
            "Answer\n",
            "Use ",
            "BFS\n## Code\n~~~python\nreturn",
        ]
        .into_iter()
        .enumerate()
        {
            parts.push(text, i as u64);
        }
        let question = &parts.times["Question"];
        assert_eq!((question.start_ms, question.first_ms, question.finish_ms), (2, Some(3), Some(4)));
        let answer = &parts.times["Answer"];
        assert_eq!((answer.start_ms, answer.first_ms, answer.finish_ms), (4, Some(5), Some(6)));
        assert_eq!(parts.times["Code"].first_ms, Some(6));
        assert_eq!(parts.times["Code"].finish_ms, None);
        parts.finish(8);
        assert_eq!(parts.times["Code"].finish_ms, Some(8));
    }
}
