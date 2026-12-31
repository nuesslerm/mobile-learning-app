mod alternatives;
mod approaches;
mod measurement;
mod mobile;
mod reconciliation;
mod scheduling;
pub use mobile::MobileChat;
mod generation;
mod turns;
use crate::domain::problem::{Answer, Capture, Mode, Source};
use agent_api_agent::{StartParams, TURN_START};
use agent_api_proto::{code, Event, GroupName, Method, Response};
use async_trait::async_trait;
pub use generation::{Generation, Models};
use rca_agent_core::{Call, Group, Served};
use rca_group_agent::{AgentThreadsGroup, Command, ThreadEngine};
use rca_group_state::StateStore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::broadcast;

const GROUP: GroupName = GroupName::new("agent.problems");
const fn operation(name: &'static str) -> Served {
    Served::service(Method::new(GROUP, name), &[])
}
const METHODS: &[Served] = &[
    operation("problem.create"),
    operation("problem.capture"),
    operation("problem.get"),
    operation("problem.subscribe"),
    operation("problem.fork"),
    operation("problem.retry"),
    operation("problem.select"),
    operation("problem.destination"),
    operation("problem.archive"),
    operation("problem.delete"),
    operation("problem.source"),
];

#[derive(Default, Serialize, Deserialize)]
struct Library {
    answers: Vec<Answer>,
    selected: Option<String>,
    deleted: Vec<String>,
    #[serde(default)]
    repeats: Vec<reconciliation::Repeat>,
    seq: u64,
}

impl Library {
    fn tip(&self, thread: &str) -> Option<&Answer> {
        let mut path = self
            .answers
            .iter()
            .filter(|a| a.thread == thread && a.status != "unavailable");
        path.clone()
            .filter(|a| a.status != "failed")
            .reduce(|current, next| {
                if next.previous.is_none() || next.question == current.question {
                    next
                } else {
                    current
                }
            })
            .or_else(|| path.next_back())
    }
}

pub struct Problems {
    engine: Arc<dyn ThreadEngine>,
    store: Arc<dyn StateStore>,
    library: Mutex<Library>,
    events: broadcast::Sender<Arc<Event>>,
    models: Models,
    steering: generation::Steering,
    workspace: String,
}

impl Problems {
    pub fn new(
        engine: Arc<dyn ThreadEngine>,
        store: Arc<dyn StateStore>,
        models: Models,
        workspace: String,
    ) -> Result<Arc<Self>, String> {
        let mut library: Library = store
            .get("reader", "library")
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        for answer in &mut library.answers {
            if answer.status == "working" {
                answer.status = if answer.base_complete {
                    "complete"
                } else {
                    "interrupted"
                }
                .into();
            }
        }
        Ok(Arc::new(Self {
            engine,
            store,
            models,
            workspace,
            library: Mutex::new(library),
            steering: generation::Steering::default(),
            events: broadcast::channel(512).0,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Library> {
        self.library.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn notify(&self, library: &mut Library, kind: &str, data: Value) {
        library.seq += 1;
        let _ = self.events.send(Arc::new(Event {
            seq: library.seq,
            thread: None,
            turn: None,
            kind: kind.into(),
            data: data.as_object().cloned().unwrap_or_default(),
        }));
    }

    /// Where the answer of `entry` is, unless it was deleted or is being written anew.
    fn position(library: &Library, entry: &Answer) -> Option<usize> {
        library
            .answers
            .iter()
            .position(|a| a.id == entry.id && a.generation == entry.generation)
    }

    /// Keeps the library and tells its readers what the answer at `index` is now.
    fn publish(&self, library: &mut Library, index: usize) {
        let answer = library.answers[index].clone();
        if let Err(error) = self.save(library) {
            tracing::error!(event="reader.persist_failed",%error);
        }
        self.notify(library, "problem.answer", json!({"answer":answer}));
    }

    fn save(&self, library: &Library) -> Result<(), String> {
        self.store.set(
            "reader",
            "library",
            serde_json::to_value(library).map_err(|e| e.to_string())?,
        )
    }

    fn snapshot(&self) -> Value {
        let library = self.lock();
        json!({"seq":library.seq,"selected":library.selected,"answers":library.answers})
    }

    async fn request(self: &Arc<Self>, call: &Call<'_>) -> Result<Value, String> {
        let action = call.method.name();
        let p = call.params;
        if action == "problem.destination" {
            return Ok(json!({"selected":self.lock().selected}));
        }
        if action == "problem.get" {
            return Ok(self.snapshot());
        }
        if action == "problem.subscribe" {
            let mut events = self.events.subscribe();
            let snapshot = self.snapshot();
            let mut seq = snapshot["seq"].as_u64().unwrap_or_default();
            let sink = call.connection.sink();
            let owner = self.clone();
            call.connection.follow("problems", async move {
                loop {
                    let event = match events.recv().await {
                        Ok(e) => e,
                        Err(broadcast::error::RecvError::Lagged(_)) => {
                            let value = owner.snapshot();
                            Arc::new(Event {
                                seq: value["seq"].as_u64().unwrap_or_default(),
                                thread: None,
                                turn: None,
                                kind: "problem.snapshot".into(),
                                data: value.as_object().cloned().unwrap_or_default(),
                            })
                        }
                        Err(_) => return,
                    };
                    if event.seq <= seq {
                        continue;
                    }
                    seq = event.seq;
                    if !sink.send_replay(&event).await {
                        return;
                    }
                }
            });
            return Ok(snapshot);
        }
        if matches!(
            action,
            "problem.capture" | "problem.create" | "problem.fork"
        ) {
            let mut capture: Capture =
                serde_json::from_value(p.clone()).map_err(|e| e.to_string())?;
            if action == "problem.create" {
                capture.mode = Mode::New;
            }
            if action == "problem.fork" {
                capture.mode = Mode::Fork;
            }
            return self.submit(capture).await;
        }
        self.act(action, p)
    }

    fn act(self: &Arc<Self>, action: &str, p: &Value) -> Result<Value, String> {
        self.apply_action(action, p, None)
    }

    fn apply_action(
        self: &Arc<Self>,
        action: &str,
        p: &Value,
        already: Option<&str>,
    ) -> Result<Value, String> {
        let id = p["id"].as_str().ok_or("missing id")?;
        let mut library = self.lock();
        let index = library
            .answers
            .iter()
            .position(|a| a.id == id)
            .ok_or("unknown answer")?;
        let target = library.answers[index].clone();
        match action {
            "problem.source" => {
                let source = p["source"].as_str().ok_or("missing source")?;
                if let Some(repeat) = library
                    .repeats
                    .iter()
                    .find(|r| r.answer == id && r.source.id == source)
                {
                    if repeat.source.kind == "ax" {
                        return Ok(json!(repeat.source));
                    }
                } else if !target.sources.iter().any(|s| s.id == source) {
                    return Err("unknown source".into());
                }
                return self
                    .store
                    .get(&target.problem, source)
                    .ok_or_else(|| "missing source".into());
            }
            "problem.select" => {
                if target.archived {
                    return Err("archived problem".into());
                }
                library.selected = Some(id.into());
                for answer in &mut library.answers {
                    if answer.question == target.question {
                        answer.read = true;
                    }
                }
                self.save(&library)?;
                self.notify(
                    &mut library,
                    "problem.selected",
                    json!({"id":id,"question":target.question}),
                );
            }
            "problem.retry" => {
                if target.archived {
                    return Err("archived problem".into());
                }
                if target.status != "failed"
                    && target.status != "interrupted"
                    && !(target.status == "complete" && !target.missing.is_empty())
                {
                    return Err("not retryable".into());
                }
                let answer = &mut library.answers[index];
                answer.status = "working".into();
                answer.generation += 1;
                let entry = answer.clone();
                self.save(&library)?;
                self.notify(&mut library, "problem.answer", json!({"answer":entry}));
                self.schedule(&library, entry, Default::default(), (self.models.now)());
            }
            "problem.archive" | "problem.delete" => {
                let delete = action == "problem.delete";
                let archived = p["archived"].as_bool().unwrap_or(true);
                let mut threads = std::collections::BTreeSet::new();
                for a in library
                    .answers
                    .iter()
                    .filter(|a| a.problem == target.problem)
                {
                    if delete {
                        for source in &a.sources {
                            self.store.set(&target.problem, &source.id, Value::Null)?;
                        }
                    }
                    threads.insert(a.thread.clone());
                }
                for thread in threads {
                    if already == Some(thread.as_str()) {
                        continue;
                    }
                    let command = if delete {
                        Command::Delete {
                            only_if_unused: false,
                        }
                    } else {
                        Command::Archive { archived }
                    };
                    if self.engine.get(&thread).map_err(|e| e.0)?.is_some() {
                        self.engine
                            .decide(&thread, command)
                            .map_err(|e| e.0)?
                            .map_err(|e| e.message)?;
                    }
                }
                if library.answers.iter().any(|a| {
                    a.problem == target.problem && Some(&a.id) == library.selected.as_ref()
                }) {
                    library.selected = None;
                }
                if delete {
                    let removed: Vec<_> = library
                        .answers
                        .iter()
                        .filter(|a| a.problem == target.problem)
                        .map(|a| a.id.clone())
                        .collect();
                    for repeat in &library.repeats {
                        if removed.contains(&repeat.answer) {
                            self.store
                                .set(&target.problem, &repeat.source.id, Value::Null)?;
                        }
                    }
                    let mut deleted = Vec::new();
                    library.repeats.retain(|repeat| {
                        if !removed.contains(&repeat.answer) {
                            return true;
                        }
                        deleted.push(repeat.source.id.clone());
                        false
                    });
                    library.deleted.extend(deleted);
                    library.deleted.extend(removed);
                    library.answers.retain(|a| a.problem != target.problem);
                } else {
                    for a in &mut library.answers {
                        if a.problem == target.problem {
                            a.archived = archived;
                        }
                    }
                }
                self.save(&library)?;
                self.notify(
                    &mut library,
                    "problem.lifecycle",
                    json!({"problem":target.problem,"deleted":delete,"archived":archived}),
                );
            }
            _ => return Err("invalid method".into()),
        }
        Ok(json!({"ok":true}))
    }
}

pub struct ProblemGroup(pub Arc<Problems>);
fn response(id: Value, r: Result<Value, String>) -> Response {
    match r {
        Ok(v) => Response::result(id, v),
        Err(e) => Response::error(id, code::INVALID_PARAMS, e),
    }
}

#[async_trait]
impl Group for ProblemGroup {
    fn name(&self) -> GroupName {
        GROUP
    }
    fn methods(&self) -> &[Served] {
        METHODS
    }
    async fn handle(&self, call: Call<'_>) -> Response {
        let r = self.0.request(&call).await;
        response(call.id, r)
    }
}

pub struct ChatThreads(pub Arc<AgentThreadsGroup>, pub Arc<Problems>);

#[async_trait]
impl Group for ChatThreads {
    fn name(&self) -> GroupName {
        self.0.name()
    }
    fn methods(&self) -> &[Served] {
        self.0.methods()
    }
    async fn handle(&self, call: Call<'_>) -> Response {
        if call.method == agent_api_agent::THREAD_HISTORY {
            let thread = call.params["thread"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            let mut response = self.0.handle(call).await;
            if let Response::Result { result, .. } = &mut response {
                if result["more"] == false {
                    if let Some(turns) = mobile::settled_turns(&self.1.lock(), &thread) {
                        result["readerTurns"] = json!(turns);
                    }
                }
            }
            return response;
        }
        if call.method == agent_api_agent::THREAD_LIST {
            let mut response = self.0.handle(call).await;
            if let Response::Result { result, .. } = &mut response {
                if let Some(rows) = result["threads"].as_array_mut() {
                    mobile::decorate(&self.1.lock(), rows, "id");
                }
            }
            return response;
        }
        if call.method == TURN_START {
            let p = match StartParams::parse(call.params) {
                Ok(p) => p,
                Err(e) => return e.response(call.id),
            };
            let parent = self.1.lock().tip(&p.thread).cloned();
            if let Some(parent) = parent {
                if p.attachments.is_some_and(|ids| !ids.is_empty())
                    || !p.workspace_attachment_paths.is_empty()
                {
                    return Response::error(
                        call.id,
                        code::INVALID_PARAMS,
                        "Use problem.capture for screenshots",
                    );
                }
                let id = self.1.engine.new_id();
                let source = Source {
                    id: id.clone(),
                    text: p.prompt,
                    kind: "chat".into(),
                    at: parent.sources.last().map_or(1, |s| s.at.saturating_add(1)),
                    image: None,
                    desktop: None,
                };
                return response(
                    call.id,
                    self.1.capture(Capture {
                        id,
                        sources: vec![source],
                        mode: Mode::Continue,
                        parent: Some(parent.id),
                        pseudo: false,
                        steer: false,
                        trial: Default::default(),
                    }),
                );
            }
        }
        self.0.handle(call).await
    }
}

#[cfg(test)]
mod tests;
pub struct ChatLifecycle(
    pub Arc<rca_group_agent::AgentLifecycleGroup>,
    pub Arc<Problems>,
);

#[async_trait]
impl Group for ChatLifecycle {
    fn name(&self) -> GroupName {
        self.0.name()
    }
    fn methods(&self) -> &[Served] {
        self.0.methods()
    }
    async fn handle(&self, call: Call<'_>) -> Response {
        use agent_api_agent::lifecycle::{THREAD_ARCHIVE, THREAD_DELETE, THREAD_SEARCH};
        if call.method == THREAD_SEARCH {
            let mut response = self.0.handle(call).await;
            if let Response::Result { result, .. } = &mut response {
                if let Some(matches) = result["matches"].as_array_mut() {
                    mobile::decorate(&self.1.lock(), matches, "thread");
                }
            }
            return response;
        }
        if call.method != THREAD_ARCHIVE && call.method != THREAD_DELETE {
            return self.0.handle(call).await;
        }
        let thread = call.params["thread"].as_str().unwrap_or_default();
        let target = self
            .1
            .lock()
            .answers
            .iter()
            .find(|a| a.thread == thread)
            .map(|a| a.id.clone());
        let Some(id) = target else {
            return self.0.handle(call).await;
        };
        let delete = call.method == THREAD_DELETE;
        let archived = call.params["archived"].as_bool().unwrap_or(true);
        let already = thread.to_owned();
        let reply = self.0.handle(call).await;
        if let Response::Result {
            id: request_id,
            result,
        } = &reply
        {
            if delete && result["deleted"] != true {
                return reply;
            }
            let action = if delete {
                "problem.delete"
            } else {
                "problem.archive"
            };
            if let Err(error) = self.1.apply_action(
                action,
                &json!({"id":id,"archived":archived}),
                Some(&already),
            ) {
                return response(request_id.clone(), Err(error));
            }
        }
        reply
    }
}
