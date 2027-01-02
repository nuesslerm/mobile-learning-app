//! Local evaluation host. There is one session and at most one native turn per admitted stage.
#[path = "reader_experiment/provider.rs"]
mod provider;
use async_trait::async_trait;
use rca_cli_driver::{
    application::ports::{Link, Linker, ReplaySink},
    domain::{Driver, ExecEvent, TurnRequest},
    infrastructure::sessions::Sessions,
    testing::{delta, finish, reply, say, started, ScriptedLinker},
};
use rca_service_core::{
    application::ports::generation::{Generation, Task},
    domain::problem::{parts, Answer, Capture, Mode},
    testing::reader,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use tokio::sync::mpsc;

#[derive(Deserialize)]
struct Stage {
    model: String,
    effort: String,
    fast: Option<bool>,
    template: String,
    upstream: String,
    recorded: Vec<String>,
    #[serde(default)]
    admission: Option<String>,
    replay: std::path::PathBuf,
    #[serde(default)]
    failure: bool,
    #[serde(default)]
    clock: Vec<u64>,
    #[serde(default)]
    cancel: bool,
}

struct Channel {
    delivery: Arc<tokio::sync::Semaphore>,
    inner: Arc<dyn Linker>,
    images: Vec<String>,
    clock: Vec<u64>,
    record: ReplaySink,
}

#[async_trait]
impl Linker for Channel {
    fn replay_sink(&self) -> Option<ReplaySink> {
        let record = self.record.clone();
        let images = self.images.clone();
        Some(Arc::new(move |id, mut body| {
            if let Some(parts) = body["parts"].as_array_mut() {
                parts.extend(
                    images
                        .iter()
                        .map(|image| json!({"type":"file","url":image})),
                );
            }
            record(id.clone(), body);
            println!("{}", json!({"event":"receipt","id":id}));
        }))
    }
    fn images(&self) -> &[String] {
        &self.images
    }
    async fn open(&self, driver: Driver, cwd: &Path, args: &[String]) -> Result<Link, String> {
        use futures_util::StreamExt;
        let mut link = self.inner.open(driver, cwd, args).await?;
        if !self.clock.is_empty() {
            let delivery = self.delivery.clone();
            let mut ticks = self.clock.clone().into_iter();
            let mut elapsed = 0;
            link.running.lines = Box::pin(link.running.lines.then(move |line| {
                let mut advance = 0;
                if line.contains("agentMessage/delta") || line.contains("content_block_delta") {
                    if let Some(next) = ticks.next() {
                        advance = next - elapsed;
                        elapsed = next;
                    }
                }
                let delivery = delivery.clone();
                async move {
                    if advance > 0 {
                        if let Ok(permit) = delivery.acquire().await {
                            permit.forget();
                        }
                        tokio::time::advance(std::time::Duration::from_millis(advance)).await;
                    }
                    line
                }
            }));
        }
        Ok(link)
    }
}

fn playback(chunks: Vec<String>, failure: bool) -> Arc<dyn Linker> {
    ScriptedLinker::reacting(move |_, m| {
        let id = &m["id"];
        match (m["method"].as_str(), m["type"].as_str()) {
            (Some("initialize"), _) => vec![reply(id, json!({"userAgent":"fixture"}))],
            (Some("thread/start"), _) => vec![reply(id, json!({"thread":{"id":"fixture"}}))],
            (Some("turn/start"), _) => {
                let mut events = vec![
                    reply(id, json!({"turn":{"id":"t"}})),
                    started("fixture", "t"),
                ];
                if !failure {
                    events.extend(chunks.iter().map(|s| delta("fixture", "t", s)));
                }
                events.push(finish(
                    "fixture",
                    "t",
                    if failure { "failed" } else { "completed" },
                ));
                events
            }
            (_, Some("control_request")) => vec![say(
                json!({"type":"control_response","response":{"subtype":"success","request_id":m["request_id"],"response":{"models":[]}}}),
            )],
            (_, Some("user")) => {
                let mut events = vec![say(
                    json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"message_start","message":{"id":"m"}}}),
                )];
                if !failure {
                    events.extend(chunks.iter().map(|s|say(json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":s}}}))));
                }
                events.push(say(json!({"type":"result","subtype":"success","is_error":failure,"user_message_uuids":[m["uuid"]],"result":if failure {"provider error"}else{""}})));
                events
            }
            _ => vec![],
        }
    })
}

fn replay_sink(root: &Path) -> Result<ReplaySink, String> {
    #[cfg(all(debug_assertions, unix))]
    {
        Ok(rca_service::infrastructure::private_replay::sink(
            root.to_owned(),
        ))
    }
    #[cfg(not(all(debug_assertions, unix)))]
    {
        Err(format!("Private replay unavailable for {}", root.display()))
    }
}

struct Candidate {
    stage: Stage,
    started: AtomicBool,
}

#[async_trait]
impl Generation for Candidate {
    fn experiment(&self) -> bool {
        true
    }

    async fn generate(
        &self,
        task: Task,
        model: &str,
        output: mpsc::Sender<String>,
    ) -> Result<(), String> {
        let s = &self.stage;
        if !task.attempt.first_solution()
            || model != s.model
            || self.started.swap(true, Ordering::SeqCst)
        {
            return Err("unplanned invocation".into());
        }
        let sessions = Sessions::default();
        let driver = match model {
            "claude-opus-5-6" | "claude-sonnet-5-6" | "claude-sonnet-5-5" => "claudeAgent",
            "gpt-6.2-sol" | "gpt-6.3-astra" => "codex",
            _ => return Err("unsupported candidate".into()),
        };
        let images = task
            .sources
            .into_iter()
            .filter_map(|source| source.image)
            .collect();
        let work = tempfile::tempdir().map_err(|e| e.to_string())?;
        let delivery = Arc::new(tokio::sync::Semaphore::new(1));
        let linker = Channel {
            delivery: delivery.clone(),
            clock: s.clock.clone(),
            inner: if let Some(key) = &s.admission {
                if !cfg!(debug_assertions)
                    || !s.clock.is_empty()
                    || !s.recorded.is_empty()
                    || key.len() != 64
                    || std::env::var("RCA_ADMISSION").as_ref() != Ok(key)
                {
                    return Err("invalid experiment admission".into());
                }
                Arc::new(provider::Local)
            } else {
                playback(s.recorded.clone(), s.failure)
            },
            images,
            record: replay_sink(&s.replay)?,
        };
        let req = TurnRequest {
            thread_id: "bench".into(),
            run_id: "stage".into(),
            instance_id: driver.into(),
            model: Some(model.into()),
            cwd: work.path().to_string_lossy().into_owned(),
            prompt: s
                .template
                .replace("{upstream}", &s.upstream)
                .replace("{reader}", &task.prompt),
            runtime_mode: "read-only".into(),
            interaction_mode: "default".into(),
            provider_events: false,
            goal_objective: None,
            resume_goal: false,
            goal_control: None,
            reasoning_effort: Some(s.effort.clone()),
            fast_mode: s.fast,
            resume: None,
            tools: None,
        };
        let start = tokio::time::Instant::now();
        let mut rx = sessions.turn("reader", Arc::new(linker), req).await?;
        while let Some(event) = rx.recv().await {
            match event {
                ExecEvent::Text(text) => {
                    let at = start.elapsed().as_millis();
                    println!("{}", json!({"event":"delta","text":text,"clock":at}));
                    if s.cancel {
                        if !sessions.interrupt("bench") {
                            return Err("interruption refused".into());
                        }
                        delivery.close();
                        while rx.recv().await.is_some() {}
                        return Err("cancelled".into());
                    }
                    output.send(text).await.map_err(|_| "consumer closed")?;
                    delivery.add_permits(1);
                }
                ExecEvent::Done => return Ok(()),
                ExecEvent::Error(_) => return Err("provider error".into()),
                ExecEvent::Approval { .. } | ExecEvent::ToolStarted { .. } => {
                    return Err("unexpected tool".into())
                }
                _ => {}
            }
        }
        Err("incomplete".into())
    }
}

#[derive(Deserialize)]
struct Input {
    stage: Stage,
    capture: Capture,
    prior: Option<String>,
    end_to_end: bool,
}

async fn run(input: Input) -> Result<Value, String> {
    if !input.stage.clock.is_empty() {
        tokio::time::pause();
    }
    let candidate = Arc::new(Candidate {
        stage: input.stage,
        started: AtomicBool::new(false),
    });
    let model = &candidate.stage.model;
    let owner = reader::session(candidate.clone(), model.clone())?;
    let text = if input.end_to_end {
        let mut capture = input.capture;
        capture.mode = Mode::New;
        let result = reader::submit(&owner, capture, |event| {
            println!("{}", json!({"event":"reader","data":event}))
        })
        .await?;
        if result["status"] != "complete" {
            return Err("reader generation failed".into());
        }
        result["text"].as_str().ok_or("missing answer")?.to_owned()
    } else {
        let prior = input.prior.map(|text| Answer {
            text,
            status: "complete".into(),
            ..Default::default()
        });
        let entry = Answer {
            sources: input.capture.sources,
            previous: prior.as_ref().map(|_| "prior".into()),
            ..Default::default()
        };
        let task = reader::task(&owner, &entry, prior.as_ref());
        let (tx, mut rx) = mpsc::channel::<String>(16);
        let consume = async {
            let mut answer = String::new();
            while let Some(chunk) = rx.recv().await {
                let mut next = answer.clone();
                next.push_str(&chunk);
                let edits = parts::edits(&answer, &next);
                println!(
                    "{}",
                    json!({"event":"parsed","edits":edits.len(),"sections":edits,"sources":rca_service_core::domain::problem::heading(&next, "Sources"),"code":parts::python(&next).is_some()})
                );
                answer = next;
            }
            answer
        };
        let (status, result) = tokio::join!(candidate.generate(task, model, tx), consume);
        status?;
        result
    };
    if text.trim().is_empty() {
        return Err("no text".into());
    }
    Ok(
        json!({"event":"final","missing":parts::problems(&text,true),"code":parts::python(&text),"text":text}),
    )
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("inspect") {
        let raw = std::io::read_to_string(std::io::stdin()).expect("read observation");
        let text = parts::code_heading(&raw).into_owned();
        let text = parts::with_design_diagram(&text, false).unwrap_or(text);
        println!(
            "{}",
            json!({"missing":parts::problems(&text,true),"code":parts::python(&text),"steps":parts::steps(&text),"text":text})
        );
        return;
    }
    let input = serde_json::from_reader(std::io::stdin());
    let result = match input {
        Ok(input) => run(input).await,
        Err(_) => Err("invalid input".to_string()),
    };
    println!(
        "{}",
        result.unwrap_or_else(|e| json!({"event":if e=="cancelled" {"cancelled"} else {"failed"},"error":"stage failed"}))
    );
}
