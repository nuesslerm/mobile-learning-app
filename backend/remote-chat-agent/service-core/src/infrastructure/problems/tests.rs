use super::group::act;
use super::{Generation, Models, Problems};
use crate::application::ports::generation::measurement::Attempt;
use crate::application::ports::generation::Task;
use crate::application::problems::capture_problem::{CaptureProblem, CaptureProblemHandler};
use crate::domain::library::chats;
use crate::domain::problem::{Capture, Mode, Source};
use async_trait::async_trait;
use rca_group_agent::testing::MemoryThreads;
use rca_group_state::testing::MemoryStore;
use std::sync::{Arc, Mutex};
use tokio::{
    sync::mpsc,
    time::{Duration, Instant},
};

use crate::testing::TEST_CLOCK;
use serde_json::Value;
use use_case::UseCase;

/// What a client asks of the reader through its group.
trait Asked {
    async fn submit(&self, capture: Capture) -> Result<Value, String>;
    fn act(&self, action: &str, params: &Value) -> Result<Value, String>;
}

impl Asked for Arc<Problems> {
    async fn submit(&self, capture: Capture) -> Result<Value, String> {
        UseCase::bind(CaptureProblemHandler::new(self.clone())).run(CaptureProblem(capture)).await
    }

    fn act(&self, action: &str, params: &Value) -> Result<Value, String> {
        act(self, action, params)
    }
}

#[derive(Default)]
struct Script {
    proposal: bool,
    extra_rules: bool,
    fail_first: bool,
    route_delay: u64,
    route: Option<&'static str>,
    calls: Mutex<Vec<(String, Instant)>>,
    tasks: Mutex<Vec<Task>>,
}

#[async_trait]
impl Generation for Script {
    async fn generate(
        &self,
        task: Task,
        model: &str,
        output: mpsc::Sender<String>,
    ) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push((model.to_owned(), TEST_CLOCK()));
        self.tasks.lock().unwrap().push(task.clone());
        if self.fail_first && self.calls.lock().unwrap().len() == 1 {
            return Err("unavailable".into());
        }
        if (self.proposal || model == "slow-finish") && !task.prompt.contains("optimization would repeat")
            && !task.prompt.starts_with("Repair only")
        {
            output.send("## Question\n- Schedule shifts\n- One owner each\n## Answer\n- A roster assigns shifts\n- A shift has one owner\n".into()).await.unwrap();
            if self.extra_rules {
                output.send("- Keep the assigned shifts.\n- Preserve the owner.\n".into()).await.unwrap();
            }
            waits::pace_async("streamed delay before the design fields arrive", Duration::from_secs(1)).await;
            output.send("## Code\n~~~python\nclass Shift:\n  owner: str\nclass Roster:\n  shifts: list[Shift]\nRoster(shifts=[])\n~~~\n## Cost\nDesign trade-off: No swaps.\n## Takeaway\nAssign one person per shift\n## Walkthrough\n- Choose an owner.\n- Assign the shift.".into()).await.unwrap();
            if model == "slow-finish" {
                waits::pace_async("provider never acknowledges the last token", Duration::from_secs(60)).await;
            }
            return Ok(());
        }
        if matches!(model, "illustration" | "unbound") {
            let code = "## Code\n~~~python\ndef prices(routes):\n  for a, b in routes:\n    yield min(a // 2 + b, a + b // 2)\n~~~";
            let answer = if task.prompt.starts_with("Repair only") {
                code.into()
            } else {
                let draft = if model == "unbound" {
                    "## Code\n~~~python\ndef prices(target):\n  for edge in range(len(target)):\n    a = source[edge]\n    b = target[edge]\n    yield a + b // 2\n~~~"
                } else {
                    code
                };
                format!(r"## Question
Find the cheapest route.
## Sources
One coupon can halve the price of any single flight, rounded down.
## Answer
Compare both placements.
{draft}
## Example
### Illustration
$1 \xrightarrow{{7}} 2 \xrightarrow{{5}} 3$

$7 + \lfloor 5/2 \rfloor = 9$
## Takeaway
Compare both.
## Walkthrough
Check each pair.
## Cost
Linear")
            };
            output.send(answer).await.unwrap();
            return Ok(());
        }
        if model == "mirrored" {
            let repair = task.prompt.starts_with("Repair only");
            let second = if repair { "reverse" } else { "graph" };
            let code = format!("## Code\n~~~python\nfor a, b, cost in routes:\n  graph[a].append((b, cost))\n  {second}[b].append((a, cost))\n~~~");
            let answer = if repair {
                code
            } else {
                format!("## Question\nCheapest route\n## Answer\nFind both legs\n{code}\n## Sources\nEach connection is unidirectional.\n## Example\nOne\n## Takeaway\nTwo\n## Walkthrough\nAdd\n## Cost\nO(1)")
            };
            output.send(answer).await.unwrap();
            return Ok(());
        }
        if task.prompt.starts_with("Classify") {
            if model == "ambiguous" {
                output.send("## Answer\nREQUEST".into()).await.unwrap();
                output.send(" or EVIDENCE".into()).await.unwrap();
                return Ok(());
            }
            if self.route_delay != 0 {
                waits::pace_async("scripted classification", Duration::from_secs(self.route_delay)).await;
            }
            let request = task.sources[0].image.is_some() || task.prompt.ends_with('?');
            output
                .send(
                    if let Some(response) = self.route {
                        response
                    } else if request {
                        "## Answer\nREQUEST"
                    } else {
                        "## Answer\nEVIDENCE"
                    }
                    .into(),
                )
                .await
                .unwrap();
            return Ok(());
        }
        if task.prompt.starts_with("Repair only") {
            if self.calls.lock().unwrap().len() >= 3 {
                output
                    .send("## Example\nA corrected trace".into())
                    .await
                    .unwrap();
            }
            return Ok(());
        }
        if task.prompt.starts_with("Transcribe") {
            output
                .send("## Answer\nEvery literal".into())
                .await
                .unwrap();
            return Ok(());
        }
        let title = if model == "alternate" && task.sources.first().is_some_and(|s| s.id == "root" && s.image.is_some()) {
            "- Find flights\n- Minimize prices\n\nOnly one coupon per trip. Each flight is unidirectional."
        } else if model == "template" {
            "Can we split the string?\n~~~python\nclass Solution:\n  pass\n~~~"
        } else if model == "ties" {
            "Given aa, bb and ab, ba, bb, return all shortest paths changing one letter each step"
        } else if model == "ambiguous" && task.question.is_none() {
            "First pair\nAlternative — Return all pairs"
        } else {
            model
        };
        output
            .send(format!("## Question\n{title}\n"))
            .await
            .unwrap();
        let seconds = match model {
            "reverse" if task.sources.last().is_some_and(|s| s.id == "older") => 9,
            "late" | "template" => 10,
            "early" => 4,
            "stalled" | "also-stalled" => 60,
            _ => 1,
        };
        waits::pace_async("scripted model latency", Duration::from_secs(seconds)).await;
        output.send(format!("## Answer\n{model}")).await.unwrap();
        if model == "early" || (model == "ambiguous" && task.question.is_none()) {
            waits::pace_async("scripted model latency", Duration::from_secs(3)).await;
        }
        if task.question.as_deref() == Some("What happens if the array is empty?") {
            output.send("\n## Example\n[]\n## Takeaway\nNo pair\n## Walkthrough\nNo iterations\n## Cost\nO(1)".into()).await.unwrap();
            return Ok(());
        }
        let value = if task.prompt.contains("distinct further optimization") {
            3
        } else if task.prompt.contains("meaningful standard optimization") {
            2
        } else {
            1
        };
        if model == "ties" && value == 2 {
            output.send("\n## Code\n~~~python\nreturn 2\n~~~\n## Example\naa → ab → bb\n## Takeaway\nTwo\n## Walkthrough\nAdd\n## Cost\nO(1)".into()).await.unwrap();
            return Ok(());
        }
        if model == "lost-default" {
            output.send("\n## Code\n~~~python\n# Defaults: Settings(name='')\nclass Settings:\n  name: str\nclass Panel:\n  settings: Settings\n~~~".into()).await.unwrap();
            return Ok(());
        }
        if model == "duplicated" {
            output.send("\n## Code\n~~~python\nfrom typing import Literal\nclass Settings:\n  mode: Literal['fast', 'slow'] = 'fast'\nclass Panel:\n  mode: Settings | Literal['fast', 'slow'] = ''\n~~~".into()).await.unwrap();
            return Ok(());
        }
        if model == "orphan" || model == "linked" {
            let orphan = if model == "orphan" { "class Duplicate:\n  name: str\n" } else { "" };
            output.send(format!("\n## Code\n~~~python\n{orphan}class Settings:\n  name: str\nclass Panel:\n  settings: Settings\n~~~")).await.unwrap();
            return Ok(());
        }
        if model == "malformed" {
            output.send("\n## Code\n~~~python\nvalue = 1\n~~~\n## Example\nTrace\n~~~mermaid\ngraph LR\nstart-->\n## Takeaway\nOne\n## Walkthrough\nOne\n## Cost\nO(1)".into()).await.unwrap();
            return Ok(());
        }
        output.send(format!("\n## Code\n~~~python\nreturn {value}\n~~~\n## Example\nOne\n## Takeaway\nOne\n## Walkthrough\nOne\n## Cost\nO(1)")).await.unwrap();
        Ok(())
    }
}

fn models(script: &Arc<Script>, name: &str, fallback: Option<&str>) -> Models {
    Models {
        now: TEST_CLOCK,
        share_task: false,
        provider: script.clone(),
        primary: name.into(),
        fallback: fallback.map(str::to_owned),
    }
}
fn task() -> Task {
    Task {
        design: false,
        attempt: Attempt::new(
            &Default::default(),
            false,
            TEST_CLOCK(),
            TEST_CLOCK,
        ),
        prompt: String::new(),
        question: None,
        sources: vec![],
        steering: None,
    }
}

#[tokio::test(start_paused = true)]
async fn given_only_a_title_when_five_seconds_pass_then_the_first_useful_attempt_wins() {
    let provider = Arc::new(Script::default());
    let start = TEST_CLOCK();
    let mut frames = vec![];
    models(&provider, "late", Some("alternate"))
        .race(task(), start, |v| {
            frames.push(v.to_string());
            Ok(())
        })
        .await
        .unwrap();
    let calls = provider.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    let tasks = provider.tasks.lock().unwrap();
    assert!(!tasks[0].attempt.backup_solution());
    assert!(tasks[1].attempt.backup_solution());
    assert!(!tasks[1].design);
    assert_eq!(calls[1].1 - start, Duration::from_secs(5));
    assert_eq!(TEST_CLOCK() - start, Duration::from_secs(6));
    assert!(frames[0].contains("late"));
    assert!(frames.last().unwrap().contains("## Answer\nalternate"));
    assert!(!frames.last().unwrap().contains("late\n"));
}

#[tokio::test(start_paused = true)]
async fn given_useful_text_at_four_seconds_when_code_is_pending_then_no_other_model_starts() {
    let provider = Arc::new(Script::default());
    models(&provider, "early", Some("alternate"))
        .race(task(), TEST_CLOCK(), |_| Ok(()))
        .await
        .unwrap();
    assert_eq!(provider.calls.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_stalled_work_when_forty_five_seconds_pass_then_both_workers_stop() {
    let provider = Arc::new(Script::default());
    let start = TEST_CLOCK();
    let result = models(&provider, "stalled", Some("also-stalled"))
        .race(task(), start, |_| Ok(()))
        .await;
    assert_eq!(result, Err("reader deadline".into()));
    assert_eq!(TEST_CLOCK() - start, Duration::from_secs(45));
    tokio::task::yield_now().await;
    assert_eq!(Arc::strong_count(&provider), 1);
}

fn input(id: &str, parent: Option<&str>, mode: Mode) -> Capture {
    Capture {
        id: id.to_owned(),
        parent: parent.map(str::to_owned),
        mode,
        pseudo: false,
        steer: false,
        trial: Default::default(),
        sources: vec![Source {
            id: id.into(),
            kind: "chat".into(),
            text: "Add one".into(),
            at: 1,
            image: None,
            desktop: None,
        }],
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_chat_reply_when_reopened_then_both_clients_recover_one_answer_per_request() {
    let provider = Arc::new(Script::default());
    let engine = Arc::new(MemoryThreads::default());
    let store = Arc::new(MemoryStore::default());
    let open = || {
        Problems::new(
            engine.clone(),
            store.clone(),
            models(&provider, "primary", None),
            "/workspace".into(),
        )
        .unwrap()
    };
    let owner = open();
    let receipt = owner.capture(input("first", None, Mode::New)).unwrap();
    let mut stream = owner.changes();
    for (id, parent) in [("first", None), ("reply", Some("first"))] {
        let r = owner.capture(input(id, parent, Mode::Continue)).unwrap();
        assert_eq!(r["thread"], receipt["thread"]);
        let mut partial = false;
        loop {
            let event = stream.recv().await.unwrap();
            if event.kind == "problem.delta" {
                partial = true;
            }
            if event.kind == "problem.answer" && event.data["answer"]["status"] == "complete" {
                break;
            }
        }
        assert!(partial);
    }
    drop(owner);
    let restored = open();
    let state = restored.snapshot();
    assert_eq!(state["answers"].as_array().unwrap().len(), 2);
    assert_eq!(state["answers"][1]["sources"].as_array().unwrap().len(), 2);
    let events = engine.events_of(receipt["thread"].as_str().unwrap());
    assert_eq!(
        events.iter().filter(|e| e.kind == "turn.finished").count(),
        2
    );
    assert_eq!(provider.calls.lock().unwrap().len(), 2);
}
fn real_threads(script: &Arc<Script>) -> Arc<Problems> {
    chat_engine(script).0
}

fn chat_engine(
    script: &Arc<Script>,
) -> (
    Arc<Problems>,
    Arc<remote_chat_agent_core::infrastructure::engine::Engine>,
) {
    use crate::infrastructure::EngineThreads;
    use remote_chat_agent_core::infrastructure::{engine::Engine, memory_store};
    use remote_chat_agent_core::testing::{CountingIds, FixedClock};
    let engine = Arc::new(Engine::new(
        Box::new(Arc::new(memory_store::MemoryStore::default())),
        "/work".into(),
        Arc::new(FixedClock(1_700_000_000_000)),
        Arc::new(CountingIds::default()),
    ));
    let problems = Problems::new(
        Arc::new(EngineThreads::new(engine.clone())),
        Arc::new(MemoryStore::default()),
        models(script, "primary", None),
        "/work".into(),
    )
    .unwrap();
    (problems, engine)
}

async fn settle(owner: &Arc<Problems>) {
    let mut changes = owner.changes();
    while owner.lock().answers.iter().any(|a| a.status == "working") {
        changes.recv().await.unwrap();
    }
}

fn photo(id: &str, parent: Option<&str>, data: &str) -> Capture {
    let mut request = input(
        id,
        parent,
        if parent.is_some() {
            Mode::Revise
        } else {
            Mode::New
        },
    );
    request.sources[0].kind = "image".into();
    request.sources[0].image = Some(format!("data:image/jpeg;base64,{data}"));
    request
}

#[tokio::test(start_paused = true)]
async fn given_three_levels_when_a_correction_targets_the_middle_then_only_it_and_the_higher_level_change(
) {
    let provider = Arc::new(Script::default());
    let owner = real_threads(&provider);
    let status = owner.capture(photo("start", None, "AQID")).unwrap();
    settle(&owner).await;
    let first = owner.snapshot();
    let answers = first["answers"].as_array().unwrap();
    assert_eq!(answers.len(), 3);
    assert!(
        answers
            .iter()
            .all(|a| a["question"] == "start" && a["status"] == "complete"),
        "{first}"
    );
    let calls = provider.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|(_, at)| at == &calls[0].1));
    let middle = answers[1]["id"].as_str().unwrap();
    let duplicate = owner.capture(photo("dupe", Some(middle), "AQID")).unwrap();
    assert_eq!(duplicate["id"], middle);
    let retry = owner.capture(photo("new", Some(middle), "BAUG")).unwrap();
    assert_eq!(
        owner.capture(photo("new", Some(middle), "BAUG")).unwrap(),
        retry
    );
    settle(&owner).await;
    let next = owner.snapshot();
    let revised = next["answers"].as_array().unwrap();
    assert_eq!(revised.len(), 5);
    assert_eq!(revised[0]["thread"], status["thread"]);
    assert_eq!(revised[3]["thread"], answers[1]["thread"]);
    assert_eq!(revised[4]["thread"], answers[2]["thread"]);
    assert_eq!(revised[4]["sources"].as_array().unwrap().len(), 2);
    assert_eq!(provider.calls.lock().unwrap().len(), 5);
}

#[tokio::test(start_paused = true)]
async fn given_a_completed_question_when_forking_twice_then_each_child_has_a_resumable_thread_and_frozen_prefix(
) {
    let owner = real_threads(&Arc::new(Script::default()));
    let root = owner.capture(input("q1", None, Mode::New)).unwrap();
    settle(&owner).await;
    let child = owner.capture(input("q2", Some("q1"), Mode::Fork)).unwrap();
    settle(&owner).await;
    let leaf = owner.capture(input("q3", Some("q2"), Mode::Fork)).unwrap();
    settle(&owner).await;
    let sibling = owner
        .capture(input("another", Some("q1"), Mode::Continue))
        .unwrap();
    settle(&owner).await;
    let earlier = owner
        .capture(input("older", Some("q1"), Mode::Continue))
        .unwrap();
    settle(&owner).await;
    assert_ne!(root["thread"], child["thread"]);
    assert_ne!(child["thread"], leaf["thread"]);
    assert_eq!(root["thread"], sibling["thread"]);
    assert_ne!(root["thread"], earlier["thread"]);
    let state = owner.snapshot();
    for answer in state["answers"].as_array().unwrap() {
        assert_eq!(answer["status"], "complete", "{answer}");
        assert!(owner
            .engine
            .get(answer["thread"].as_str().unwrap())
            .unwrap()
            .is_some());
    }
    assert_eq!(state["answers"][2]["sources"].as_array().unwrap().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn given_a_running_capture_when_archived_and_deleted_then_sources_follow_the_problem_and_no_late_answer_returns(
) {
    use serde_json::json;
    let owner = real_threads(&Arc::new(Script::default()));
    owner.capture(photo("root", None, "YWJj")).unwrap();
    let target = json!({"id":"root","source":"root"});
    owner.act("problem.archive", &target).unwrap();
    assert!(owner.act("problem.source", &target).unwrap().is_string());
    owner.act("problem.delete", &target).unwrap();
    assert!(owner.capture(input("root", None, Mode::New)).is_err());
    assert!(owner
        .capture(input("queued", Some("root"), Mode::Continue))
        .is_err());
    waits::pace_async("late provider finishes", Duration::from_secs(46)).await;
    assert_eq!(owner.snapshot()["answers"], json!([]));
    assert!(owner.act("problem.source", &target).is_err());
}

#[tokio::test(start_paused = true)]
async fn given_a_failed_repair_when_retried_then_only_the_bad_part_is_requested_again() {
    let provider = Arc::new(Script::default());
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "malformed", None),
        "/work".into(),
    )
    .unwrap();
    owner.capture(input("q", None, Mode::New)).unwrap();
    settle(&owner).await;
    let before = owner.lock().answers[0].clone();
    assert_eq!(before.status, "complete");
    assert!(before.base_complete);
    assert_eq!(before.missing, ["Example"]);
    assert_eq!(provider.calls.lock().unwrap().len(), 2);
    owner
        .act("problem.retry", &serde_json::json!({"id":"q"}))
        .unwrap();
    settle(&owner).await;
    let after = owner.lock().answers[0].clone();
    assert_eq!(after.status, "complete");
    assert!(after.text.contains("A corrected trace"));
    assert!(after.text.contains("value = 1"));
    assert_eq!(after.steps, before.steps);
    let tasks = provider.tasks.lock().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks[1..].iter().all(|t| t
        .prompt
        .starts_with("Repair only these incomplete or malformed sections: Example.")
        && t.sources.is_empty()));
}

#[tokio::test(start_paused = true)]
async fn given_two_answers_when_a_photo_asks_and_speech_clarifies_then_only_the_request_branches() {
    let provider = Arc::new(Script::default());
    let owner = real_threads(&provider);
    let first = owner.submit(input("q1", None, Mode::New)).await.unwrap();
    settle(&owner).await;
    let mut next = input("q2", Some("q1"), Mode::Continue);
    next.sources[0].kind = "speech".into();
    next.sources[0].text = "Why BFS?".into();
    let second = owner.submit(next).await.unwrap();
    assert_eq!(first["thread"], second["thread"]);
    settle(&owner).await;
    let tip = owner
        .lock()
        .answers
        .iter()
        .find(|a| a.id == "q2")
        .unwrap()
        .text
        .clone();
    let mut camera = photo("photo", Some("q1"), "YWJj");
    camera.mode = Mode::Continue;
    let branch = owner.submit(camera).await.unwrap();
    assert_ne!(first["thread"], branch["thread"]);
    settle(&owner).await;
    let mut evidence = input("constraint", Some("q1"), Mode::Continue);
    evidence.sources[0].kind = "speech".into();
    evidence.sources[0].text = "The words contain only lowercase letters.".into();
    let updated = owner.submit(evidence.clone()).await.unwrap();
    assert_eq!(updated["thread"], first["thread"]);
    settle(&owner).await;
    let before = provider.calls.lock().unwrap().len();
    assert_eq!(owner.submit(evidence).await.unwrap(), updated);
    assert_eq!(provider.calls.lock().unwrap().len(), before);
    let library = owner.lock();
    let correction = library
        .answers
        .iter()
        .find(|a| a.id == "constraint")
        .unwrap();
    assert_eq!(correction.question, "q1");
    assert_eq!(correction.previous.as_deref(), Some("q1"));
    let current = library.tip(first["thread"].as_str().unwrap()).unwrap();
    assert_eq!(current.id, "q2");
    assert_eq!(current.text, tip);
}

#[tokio::test(start_paused = true)]
async fn given_a_revision_to_q1_after_q2_when_chat_resumes_then_it_continues_q2() {
    let owner = real_threads(&Arc::new(Script::default()));
    let receipt = owner.capture(input("q1", None, Mode::New)).unwrap();
    settle(&owner).await;
    owner
        .capture(input("q2", Some("q1"), Mode::Continue))
        .unwrap();
    settle(&owner).await;
    owner
        .capture(input("update", Some("q1"), Mode::Revise))
        .unwrap();
    settle(&owner).await;
    assert_eq!(
        owner
            .lock()
            .tip(receipt["thread"].as_str().unwrap())
            .unwrap()
            .id,
        "q2"
    );
}

#[tokio::test(start_paused = true)]
async fn given_shared_inference_when_a_task_arrives_then_optimizations_overlap_without_reuploading()
{
    let provider = Arc::new(Script::default());
    let mut config = models(&provider, "early", None);
    config.share_task = true;
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        config,
        "/work".into(),
    )
    .unwrap();
    owner.capture(photo("root", None, "AQID")).unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let calls = provider.calls.lock().unwrap();
    assert_eq!(tasks.len(), 3);
    assert_eq!(calls[1].1 - calls[0].1, Duration::from_secs(4));
    assert_eq!(calls[1].1, calls[2].1);
    assert!(tasks[0].sources[0].image.is_some());
    assert!(tasks[1..]
        .iter()
        .all(|t| t.prompt.ends_with("early") && t.sources[0].image.is_none()));
}

#[tokio::test(start_paused = true)]
async fn given_a_reader_fork_when_mobile_chat_continues_then_reconnect_preserves_a_frozen_prefix_and_one_reply(
) {
    use remote_chat_agent_core::domain::types::{Body, Command};
    let (owner, engine) = chat_engine(&Arc::new(Script::default()));
    let chat = super::MobileChat::new(owner.clone(), engine);
    let initial = owner.capture(photo("root", None, "AQID")).unwrap();
    settle(&owner).await;
    let optimized = owner.lock().answers[1].clone();
    let fork = owner
        .capture(input("count", Some(&optimized.id), Mode::Fork))
        .unwrap();
    settle(&owner).await;
    let key = fork["thread"].as_str().unwrap();
    let command = Command {
        command_id: "once".into(),
        thread_id: key.into(),
        body: Body::TurnStart {
            message_id: "trace".into(),
            text: "Trace the count".into(),
            attachments: None,
            model_selection: None,
            runtime_mode: "full-access".into(),
            interaction_mode: "default".into(),
            source_proposed_plan: None,
            bootstrap: None,
        },
    };
    assert_eq!(
        chat.dispatch(&command).unwrap().unwrap()["status"],
        "accepted"
    );
    chat.dispatch(&command).unwrap().unwrap();
    settle(&owner).await;
    owner
        .capture(input("sibling", Some("root"), Mode::Continue))
        .unwrap();
    settle(&owner).await;
    let restored = chat.thread(key).unwrap().unwrap();
    let turns = chats::settled_turns(&owner.lock(), key).unwrap();
    assert_eq!(
        turns.into_iter().flatten().collect::<Vec<_>>(),
        restored
            .messages
            .iter()
            .map(|m| m.text.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(restored.messages.len(), 6);
    assert_eq!(restored.messages[1].text, optimized.text);
    assert_eq!(restored.messages[4].text, "Trace the count");
    assert!(restored.title.contains("Fork from Q1"));
    let levels = |question: &str| {
        owner
            .lock()
            .answers
            .iter()
            .filter(|a| a.question == question && a.status == "complete")
            .map(|a| a.level)
            .collect::<Vec<_>>()
    };
    assert_eq!(levels("count"), [1, 2]);
    assert_eq!(levels("trace"), [1, 2]);
    assert_eq!(levels("sibling"), [0, 1, 2]);
    assert_eq!(chat.summaries().len(), 8);
    chat.select(key).unwrap();
    assert_eq!(owner.lock().selected.as_deref(), Some("trace"));
    assert_eq!(
        chat.thread(initial["thread"].as_str().unwrap())
            .unwrap()
            .unwrap()
            .messages
            .len(),
        4
    );
    let archive = Command {
        body: Body::Archive,
        ..command.clone()
    };
    chat.dispatch(&archive).unwrap().unwrap();
    assert!(owner.lock().answers.iter().all(|a| a.archived));
    chat.dispatch(&Command {
        body: Body::Delete,
        ..command
    })
    .unwrap()
    .unwrap();
    assert!(chat.summaries().is_empty());
    assert!(chat.thread(key).unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn given_two_queued_corrections_when_the_first_receipt_is_lost_and_the_newer_finishes_first_then_q2_and_the_new_selection_survive(
) {
    let provider = Arc::new(Script::default());
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "reverse", None),
        "/work".into(),
    )
    .unwrap();
    let first = owner.capture(photo("root", None, "AQID")).unwrap();
    settle(&owner).await;
    owner
        .capture(input("q2", Some("root"), Mode::Continue))
        .unwrap();
    settle(&owner).await;
    owner.capture(input("elsewhere", None, Mode::New)).unwrap();
    settle(&owner).await;

    let original = owner.capture(photo("older", Some("root"), "BAUG")).unwrap();
    assert_eq!(
        owner.capture(photo("older", Some("root"), "BAUG")).unwrap(),
        original
    );
    owner.capture(photo("newer", Some("root"), "BwgJ")).unwrap();
    waits::pace_async("fast revision settles first", Duration::from_secs(2)).await;
    {
        let library = owner.lock();
        assert_eq!(
            library
                .answers
                .iter()
                .find(|a| a.id == "older")
                .unwrap()
                .status,
            "working"
        );
        assert_eq!(
            library
                .answers
                .iter()
                .find(|a| a.id == "newer")
                .unwrap()
                .status,
            "complete"
        );
    }
    settle(&owner).await;
    {
        let library = owner.lock();
        assert_eq!(library.selected.as_deref(), Some("elsewhere"));
        assert_eq!(
            library.tip(first["thread"].as_str().unwrap()).unwrap().id,
            "q2"
        );
        for level in 0..=2 {
            let answer = library
                .answers
                .iter()
                .rev()
                .find(|a| a.question == "root" && a.level == level && a.status == "complete")
                .unwrap();
            assert_eq!(
                answer
                    .sources
                    .iter()
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>(),
                ["root", "older", "newer"]
            );
        }
    }
    let fork = owner
        .capture(input("fork", Some("root"), Mode::Continue))
        .unwrap();
    assert_ne!(fork["thread"], first["thread"]);
    settle(&owner).await;
    assert_eq!(
        owner
            .lock()
            .tip(first["thread"].as_str().unwrap())
            .unwrap()
            .id,
        "q2"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_chat_list_when_publishing_approaches_then_only_ready_threads_are_linked_to_their_parent(
) {
    use serde_json::json;
    let owner = real_threads(&Arc::new(Script::default()));
    let root = owner.capture(photo("root", None, "AQID")).unwrap();
    let list = || {
        let library = owner.lock();
        let mut rows = vec![json!({"id":"unrelated"})];
        rows.extend(library.answers.iter().map(|a| json!({"id":a.thread})));
        rows[1..].reverse();
        chats::decorate(&library, &mut rows, "id");
        rows
    };
    assert_eq!(list(), [json!({"id":"unrelated"})]);
    settle(&owner).await;
    let rows = list();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[1]["reader"]["answer"], "root");
    assert_eq!(rows[2]["reader"]["parentThreadId"], root["thread"]);
    assert_eq!(rows[3]["reader"]["level"], 2);
    let mut matches = vec![
        json!({"thread":rows[2]["id"],"source":"assistant"}),
        json!({"thread":root["thread"]}),
    ];
    chats::decorate(&owner.lock(), &mut matches, "thread");
    assert_eq!(matches[0]["thread"], root["thread"]);
    assert_eq!(matches[1]["reader"]["parentThreadId"], root["thread"]);
    assert_eq!(matches[1]["source"], "assistant");
    owner.act("problem.archive", &json!({"id":"root"})).unwrap();
    assert_eq!(list(), [json!({"id":"unrelated"})]);
}

#[tokio::test(start_paused = true)]
async fn given_a_queued_voice_question_when_selection_moves_then_each_reply_keeps_the_transcript_on_the_original_path(
) {
    use crate::domain::problem::heading;
    use serde_json::json;
    let provider = Arc::new(Script::default());
    let owner = real_threads(&provider);
    let initial = owner.capture(photo("root", None, "AQID")).unwrap();
    settle(&owner).await;
    let mut follow = input("spoken", Some("root"), Mode::Continue);
    let transcript = "Can the same index be used twice?";
    follow.sources[0].kind = "speech".into();
    follow.sources[0].text = transcript.into();

    owner.capture(input("other", None, Mode::New)).unwrap();
    let receipt = owner.capture(follow.clone()).unwrap();
    assert_eq!(owner.capture(follow).unwrap(), receipt);
    settle(&owner).await;

    assert_eq!(receipt["thread"], initial["thread"]);
    let state = owner.lock();
    assert_eq!(state.selected.as_deref(), Some("other"));
    let replies: Vec<_> = state
        .answers
        .iter()
        .filter(|a| a.question == "spoken")
        .collect();
    assert_eq!(replies.len(), 3);
    for a in replies {
        assert_eq!(a.status, "complete");
        assert_eq!(heading(&a.text, "Question").as_deref(), Some(transcript));
        assert_eq!(a.text.matches("## Question").count(), 1);
        assert!(a
            .sources
            .iter()
            .any(|s| s.text == transcript && s.kind == "speech"));
    }
    drop(state);
    owner
        .act("problem.select", &json!({"id":"spoken"}))
        .unwrap();
    assert!(owner
        .lock()
        .answers
        .iter()
        .filter(|a| a.question == "spoken")
        .all(|a| a.read));
}

#[tokio::test(start_paused = true)]
async fn given_an_explanation_only_follow_up_when_all_workers_reuse_code_then_no_retry_is_needed() {
    let owner = real_threads(&Arc::new(Script::default()));
    owner.capture(photo("root", None, "AQID")).unwrap();
    settle(&owner).await;

    let mut follow = input("explain", Some("root"), Mode::Continue);
    follow.sources[0].text = "What happens if the array is empty?".into();
    owner.capture(follow).unwrap();
    settle(&owner).await;

    let state = owner.lock();
    let statuses: Vec<_> = state
        .answers
        .iter()
        .filter(|a| a.question == "explain")
        .map(|a| a.status.as_str())
        .collect();
    assert_eq!(statuses, ["complete", "unavailable", "unavailable"]);
}

#[tokio::test(start_paused = true)]
async fn given_a_separate_interpreter_when_it_finishes_first_then_both_improvements_use_every_literal(
) {
    use crate::domain::problem::Trial;
    let provider = Arc::new(Script::default());
    let mut config = models(&provider, "early", None);
    config.share_task = true;
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        config,
        "/work".into(),
    )
    .unwrap();
    let mut capture = photo("root", None, "AQID");
    capture.trial = Trial::Interpret;
    owner.capture(capture).unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let calls = provider.calls.lock().unwrap();
    assert_eq!(tasks.len(), 4);
    assert_eq!(
        tasks
            .iter()
            .filter(|t| t.prompt.ends_with("Every literal") && t.sources[0].image.is_none())
            .count(),
        2
    );
    assert!(calls.iter().all(|(_, at)| *at == calls[0].1));
    assert!(owner
        .lock()
        .answers
        .iter()
        .all(|a| a.status == "complete" && !a.text.contains("Every literal")));
}

#[tokio::test(start_paused = true)]
async fn given_two_readings_when_early_or_deferred_then_only_a_successful_child_follows_the_main_answer(
) {
    use crate::domain::problem::Trial;
    for trial in [Trial::Combined, Trial::Deferred] {
        let provider = Arc::new(Script::default());
        let (_, engine) = chat_engine(&provider);
        let owner = Problems::new(
            Arc::new(crate::infrastructure::EngineThreads::new(engine)),
            Arc::new(MemoryStore::default()),
            models(&provider, "ambiguous", None),
            "/work".into(),
        )
        .unwrap();
        let mut capture = photo("root", None, "AQID");
        capture.trial = trial;
        let mut events = owner.changes();
        let start = TEST_CLOCK();
        owner.capture(capture).unwrap();
        let mut primary = false;
        while let Ok(Ok(e)) = tokio::time::timeout(Duration::from_secs(8), events.recv()).await {
            if e.kind != "problem.answer" || e.data["answer"]["status"] != "complete" {
                continue;
            }
            if e.data["answer"]["id"] == "root" {
                primary = true;
            }
            if e.data["answer"]["parent"] == "root" {
                assert!(primary);
                break;
            }
        }
        let library = owner.lock();
        assert_eq!(library.answers.len(), 4);
        let fork = library.answers.last().unwrap();
        assert_eq!(fork.parent.as_deref(), Some("root"));
        assert_ne!(fork.thread, library.answers[0].thread);
        assert!(fork.text.starts_with("## Question\nReturn all pairs"));
        assert!(fork.read);
        assert_eq!(library.selected.as_deref(), Some("root"));
        let calls = provider.calls.lock().unwrap();
        assert_eq!(
            calls.last().unwrap().1 - start,
            Duration::from_secs(if trial == Trial::Combined { 1 } else { 4 })
        );
    }
}

struct Deadline;

#[async_trait]
impl Generation for Deadline {
    async fn generate(
        &self,
        task: Task,
        _model: &str,
        output: mpsc::Sender<String>,
    ) -> Result<(), String> {
        let delay = if task.prompt.starts_with("Repair only") {
            53
        } else if task.prompt.contains("distinct further optimization") {
            48
        } else if task.prompt.contains("meaningful standard optimization") {
            25
        } else if task.sources[0].id == "elsewhere" {
            3
        } else {
            1
        };
        waits::pace_async("scripted response delay", Duration::from_secs(delay)).await;
        let example = if delay == 1 {
            "~~~mermaid\ngraph LR\nstart-->\n~~~"
        } else {
            "One"
        };
        output.send(format!("## Question\nSum\n## Answer\nAdd\n## Code\n~~~python\nreturn {delay}\n~~~\n## Example\n{example}\n## Takeaway\nTwo\n## Walkthrough\nAdd\n## Cost\nO(1)")).await.map_err(|_|"closed".to_string())?;
        Ok(())
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_pending_diagram_when_reconnecting_at_44_seconds_then_the_base_and_25_second_improvement_survive_deadline(
) {
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        Models {
            share_task: false,
            now: TEST_CLOCK,
            provider: Arc::new(Deadline),
            primary: "script".into(),
            fallback: None,
        },
        "/work".into(),
    )
    .unwrap();
    let start = TEST_CLOCK();
    let receipt = owner.capture(photo("root", None, "AQID")).unwrap();
    waits::pace_async("reader reconnect", Duration::from_secs(44)).await;
    assert_eq!(owner.capture(photo("root", None, "AQID")).unwrap(), receipt);
    let restored = owner.snapshot();
    assert_eq!(restored["answers"].as_array().unwrap().len(), 3);
    assert_eq!(restored["answers"][1]["status"], "complete");
    assert_eq!(restored["answers"][0]["base_complete"], true);
    owner.capture(input("elsewhere", None, Mode::New)).unwrap();
    waits::pace_async("reader deadline observation", Duration::from_millis(1100)).await;
    let snapshot = owner.snapshot();
    let records = &snapshot["answers"];
    assert_eq!(records[0]["status"], "complete");
    assert_eq!(records[0]["missing"], serde_json::json!(["Example"]));
    assert_eq!(records[1]["status"], "complete");
    assert_eq!(records[2]["status"], "failed");
    assert_eq!(records[3]["status"], "working");
    settle(&owner).await;
    assert_eq!(TEST_CLOCK() - start, Duration::from_secs(47));
    waits::pace_async("late provider observation", Duration::from_secs(10)).await;
    let after = owner.snapshot();
    assert_eq!(after["answers"][3]["status"], "complete");
    for i in 0..3 {
        assert_eq!(after["answers"][i], records[i]);
    }
}

#[tokio::test(start_paused = true)]
async fn given_an_optimization_omits_a_tied_path_when_repaired_then_keep_the_code_and_publish_one_complete_example(
) {
    let provider = Arc::new(Script::default());
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "ties", None),
        "/work".into(),
    )
    .unwrap();
    owner.capture(photo("root", None, "AQID")).unwrap();
    settle(&owner).await;
    let library = owner.lock();
    let answer = &library.answers[1];
    assert_eq!(answer.status, "complete");
    assert_eq!(
        answer.example_check,
        crate::domain::problem::examples::Check::Matched
    );
    assert!(answer.text.contains("return 2"));
    assert!(answer.text.contains("aa → ba → bb"));
    assert_eq!(provider.calls.lock().unwrap().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn given_an_unavailable_first_approach_when_a_revision_succeeds_then_a_later_failure_preserves_the_published_turn(
) {
    let owner = real_threads(&Arc::new(Script::default()));
    let receipt = owner.capture(input("root", None, Mode::New)).unwrap();
    settle(&owner).await;
    let thread = receipt["thread"].as_str().unwrap();
    let mut library = owner.lock();
    let mut revision = library.tip(thread).unwrap().clone();
    library
        .answers
        .iter_mut()
        .find(|a| a.thread == thread)
        .unwrap()
        .status = "unavailable".into();
    revision.previous = Some(revision.id.clone());
    revision.id = "published".into();
    library.answers.push(revision.clone());
    assert_eq!(library.tip(thread).unwrap().id, "published");
    revision.id = "later".into();
    revision.status = "failed".into();
    library.answers.push(revision);
    assert_eq!(library.tip(thread).unwrap().id, "published");
    assert_eq!(
        chats::settled_turns(&library, thread)
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test(start_paused = true)]
async fn given_corrected_screenshots_when_reopening_chat_then_each_source_is_named_once_on_its_question(
) {
    let (owner, engine) = chat_engine(&Arc::new(Script::default()));
    let chat = super::MobileChat::new(owner.clone(), engine);
    let mut first = photo("first", None, "AQID");
    first.sources[0].text = "Problem".into();
    let root = owner.capture(first).unwrap();
    settle(&owner).await;
    let mut extra = photo("extra", Some("first"), "BAUG");
    extra.sources[0].text = "Constraint".into();
    owner.capture(extra).unwrap();
    settle(&owner).await;
    owner
        .capture(input("next", Some("extra"), Mode::Continue))
        .unwrap();
    settle(&owner).await;
    let key = root["thread"].as_str().unwrap();
    let messages = chat.thread(key).unwrap().unwrap().messages;
    let turns = chats::settled_turns(&owner.lock(), key).unwrap();
    assert_eq!(
        messages[0].text,
        "Screenshot 1 · Problem\nScreenshot 2 · Constraint"
    );
    assert_eq!(messages[2].text, "Add one");
    assert_eq!(turns[0][0], messages[0].text);
    assert_eq!(turns[1][0], messages[2].text);
}

fn desktop(id: &str, requested: &str, image: bool, ax: bool) -> serde_json::Value {
    use serde_json::json;
    let mut source = json!({
        "id": id, "kind": if image { "image" } else { "ax" }, "text": "Map", "at": 123,
        "desktop": {"sequence": 3, "requested": requested}
    });
    if image {
        source["image"] = json!("data:image/png;base64,AQID");
    }
    if ax {
        source["desktop"]["ax"] = json!({"scope":"document","blocks":[
            {"role":"AXHeading","text":"Shortest route"},
            {"role":"AXStaticText","text":"  B is closed.\n  B is closed."}
        ]});
    }
    json!({"id":id, "mode":"new", "sources":[source]})
}

#[tokio::test(start_paused = true)]
async fn given_desktop_evidence_when_delivered_twice_then_one_receipt_preserves_each_original() {
    use serde_json::json;
    for (mode, image, ax) in [
        ("ax", false, true),
        ("screenshot", true, false),
        ("hybrid", true, true),
        ("hybrid", true, false),
        ("hybrid", false, true),
    ] {
        let provider = Arc::new(Script::default());
        let (owner, _) = chat_engine(&provider);
        let wire = desktop("press", mode, image, ax);
        let request: Capture = serde_json::from_value(wire.clone()).unwrap();
        let receipt = owner.submit(request.clone()).await.unwrap();
        settle(&owner).await;
        let before = owner.snapshot();
        let calls = provider.calls.lock().unwrap().len();
        assert_eq!(owner.submit(request).await.unwrap(), receipt);
        settle(&owner).await;
        assert_eq!(provider.calls.lock().unwrap().len(), calls);
        assert_eq!(owner.snapshot(), before);
        let root = &before["answers"][0];
        assert_eq!(root["id"], receipt["id"]);
        assert_eq!(root["sources"].as_array().unwrap().len(), 1);
        assert_eq!(root["sources"][0]["desktop"], wire["sources"][0]["desktop"]);
        let params = json!({"id":"press","source":"press"});
        if image {
            assert_eq!(
                owner.act("problem.source", &params).unwrap(),
                wire["sources"][0]["image"]
            );
        }
        let tasks = provider.tasks.lock().unwrap();
        let first = &tasks[0];
        assert_eq!(first.sources[0].image.is_some(), image);
        assert_eq!(first.prompt.contains("  B is closed.\n  B is closed."), ax);
    }
}

#[test]
fn given_desktop_inputs_when_inconsistent_or_empty_then_the_press_is_rejected() {
    let bad = |value| {
        serde_json::from_value::<Capture>(value).map_or(true, |input| input.validate().is_err())
    };
    assert!(bad(desktop("one", "ax", true, true)));
    assert!(bad(desktop("two", "screenshot", true, true)));
    assert!(bad(desktop("three", "hybrid", false, false)));
    let mut empty = desktop("four", "ax", false, true);
    empty["sources"][0]["desktop"]["ax"]["blocks"] = serde_json::json!([]);
    assert!(bad(empty));
    let mut split = desktop("five", "hybrid", true, true);
    split["sources"][0]["id"] = serde_json::json!("unrelated");
    assert!(bad(split));
}

fn reading(id: &str, sequence: u64, text: &str) -> Capture {
    let mut wire = desktop(id, "ax", false, true);
    let press = &mut wire["sources"][0]["desktop"];
    press["sequence"] = sequence.into();
    press["ax"]["blocks"][1]["text"] = text.into();
    if id != "root" {
        wire["mode"] = "continue".into();
        wire["parent"] = "root".into();
    }
    serde_json::from_value(wire).unwrap()
}

#[tokio::test(start_paused = true)]
async fn given_a_failed_answer_when_a_new_press_repeats_the_view_then_one_retry_reaches_chat() {
    for repeat in ["same graph", "graph from a different angle"] {
        let provider = Arc::new(Script {
            fail_first: true,
            route: Some("## Answer\nREPEAT"),
            ..Default::default()
        });
        let (owner, engine) = chat_engine(&provider);
        let first = reading("root", 1, "same graph");
        let root = owner.submit(first.clone()).await.unwrap();
        settle(&owner).await;
        assert_eq!(owner.snapshot()["answers"][0]["status"], "failed");
        assert_eq!(owner.submit(first).await.unwrap(), root);
        assert_eq!(provider.calls.lock().unwrap().len(), 1);
        let next = reading("again", 2, repeat);
        let receipt = owner.submit(next.clone()).await.unwrap();
        settle(&owner).await;
        assert_eq!(receipt["id"], "again");
        assert_eq!(receipt["thread"], root["thread"]);
        assert_eq!(owner.submit(next).await.unwrap(), receipt);
        let before = owner.snapshot();
        assert_eq!(before["answers"][1]["previous"], "root");
        assert_eq!(before["answers"][1]["status"], "complete");
        assert_eq!(before["answers"][1]["sources"].as_array().unwrap().len(), 2);
        let copy = reading("copy", 3, repeat);
        assert_eq!(owner.submit(copy).await.unwrap(), receipt);
        assert_eq!(owner.snapshot(), before);
        let messages = super::MobileChat::new(owner, engine)
            .thread(root["thread"].as_str().unwrap())
            .unwrap()
            .unwrap()
            .messages;
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[1].text, before["answers"][1]["text"]);
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_longer_ax_document_when_solving_then_send_the_shared_blocks_once_and_keep_both_sources() {
    let provider = Arc::new(Script {
        route: Some("## Answer\nEVIDENCE"),
        ..Default::default()
    });
    let (owner, _) = chat_engine(&provider);
    owner.submit(reading("root", 1, "B is closed")).await.unwrap();
    settle(&owner).await;
    let mut wire = desktop("more", "ax", false, true);
    wire["parent"] = "root".into();
    wire["mode"] = "continue".into();
    wire["sources"][0]["desktop"]["ax"]["blocks"][1]["text"] = "B is closed".into();
    wire["sources"][0]["desktop"]["ax"]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"role":"AXStaticText","text":"The last stop is D"}));
    owner.submit(serde_json::from_value(wire).unwrap()).await.unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let task = tasks.iter().find(|t| t.sources.len() == 2 && !t.prompt.starts_with("Classify")).unwrap();
    assert_eq!(task.prompt.matches("B is closed").count(), 1);
    assert!(task.prompt.contains("The last stop is D"));
    let saved = owner.snapshot();
    let sources = &saved["answers"][1]["sources"];
    assert_eq!(sources[0]["desktop"]["ax"]["blocks"][1]["text"], "B is closed");
    assert_eq!(sources[1]["desktop"]["ax"]["blocks"][1]["text"], "B is closed");
}

#[tokio::test(start_paused = true)]
async fn given_a_repeated_document_when_the_press_id_changes_then_the_saved_receipt_needs_no_model()
{
    let provider = Arc::new(Script::default());
    let (owner, _) = chat_engine(&provider);
    let root = owner.submit(reading("root", 1, "n < 7")).await.unwrap();
    settle(&owner).await;
    let calls = provider.calls.lock().unwrap().len();
    let before = owner.snapshot();
    let repeat = reading("copy", 2, "n < 7");
    assert_eq!(owner.submit(repeat.clone()).await.unwrap(), root);
    assert_eq!(provider.calls.lock().unwrap().len(), calls);
    assert_eq!(owner.snapshot(), before);
    owner.submit(reading("edit", 3, "n <= 7")).await.unwrap();
    settle(&owner).await;
    let updated = owner.snapshot();
    assert_eq!(updated["selected"], "edit");
    assert_eq!(owner.submit(repeat).await.unwrap(), root);
    assert_eq!(owner.snapshot(), updated);
    let undo = owner.submit(reading("undo", 4, "n < 7")).await.unwrap();
    assert_eq!(undo["id"], "undo");
}

#[tokio::test(start_paused = true)]
async fn given_the_same_facts_in_an_image_when_the_router_reports_a_repeat_then_only_the_first_answer_remains(
) {
    let provider = Arc::new(Script {
        route: Some("## Answer\nREPEAT"),
        ..Default::default()
    });
    let (owner, _) = chat_engine(&provider);
    let root = owner
        .submit(reading("root", 1, "B is closed"))
        .await
        .unwrap();
    settle(&owner).await;
    let before = owner.snapshot();
    let mut wire = desktop("same", "screenshot", true, false);
    wire["parent"] = "root".into();
    wire["mode"] = "continue".into();
    let repeated: Capture = serde_json::from_value(wire).unwrap();
    assert_eq!(owner.submit(repeated.clone()).await.unwrap(), root);
    let calls = provider.calls.lock().unwrap().len();
    assert_eq!(owner.submit(repeated).await.unwrap(), root);
    assert_eq!(owner.snapshot(), before);
    assert_eq!(provider.calls.lock().unwrap().len(), calls);
}

#[tokio::test(start_paused = true)]
async fn given_reversed_delivery_when_the_operator_changes_then_chat_and_reader_keep_press_order() {
    let (owner, engine) = chat_engine(&Arc::new(Script {
        route: Some("## Answer\nREQUEST"),
        ..Default::default()
    }));
    let root = owner
        .submit(reading("root", 1, "Check the limit"))
        .await
        .unwrap();
    let mut newer = reading("newer", 8, "n <= 7");
    newer.mode = Mode::Revise;
    owner.submit(newer).await.unwrap();
    owner.submit(reading("older", 6, "n < 7")).await.unwrap();
    settle(&owner).await;
    let state = owner.snapshot();
    let tip = state["answers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == state["selected"])
        .unwrap();
    assert_eq!(tip["question"], "root");
    let ids: Vec<_> = tip["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["root", "older", "newer"]);
    let messages = super::MobileChat::new(owner, engine)
        .thread(root["thread"].as_str().unwrap())
        .unwrap()
        .unwrap()
        .messages;
    let question = &messages[0].text;
    assert!(question.find("n < 7").unwrap() < question.find("n <= 7").unwrap());
    assert_eq!(messages[1].text, tip["text"]);
}

#[tokio::test(start_paused = true)]
async fn given_a_one_character_correction_when_the_router_would_ignore_it_then_the_edit_still_revises(
) {
    let provider = Arc::new(Script {
        route: Some("## Answer\nREPEAT"),
        ..Default::default()
    });
    let (owner, _) = chat_engine(&provider);
    owner.submit(reading("root", 1, "n < 7")).await.unwrap();
    let edit = owner.submit(reading("edit", 2, "n <= 7")).await.unwrap();
    settle(&owner).await;
    assert_eq!(edit["id"], "edit");
    let state = owner.snapshot();
    assert_eq!(state["answers"][1]["previous"], "root");
    assert_eq!(
        state["answers"][1]["sources"][1]["desktop"]["ax"]["blocks"][1]["text"],
        "n <= 7"
    );
    let tasks = provider.tasks.lock().unwrap();
    let revision = tasks.iter().find(|t| t.sources.len() == 2).unwrap();
    assert!(revision.prompt.contains("n < 7"));
    assert!(revision.prompt.contains("n <= 7"));
}

#[tokio::test(start_paused = true)]
async fn given_a_deleted_problem_when_a_repeated_press_is_replayed_then_neither_original_can_be_read(
) {
    let (owner, _) = chat_engine(&Arc::new(Script::default()));
    owner.submit(reading("root", 1, "limit")).await.unwrap();
    settle(&owner).await;
    let copy = reading("copy", 2, "limit");
    owner.submit(copy.clone()).await.unwrap();
    let query = serde_json::json!({"id":"root", "source":"copy"});
    assert_eq!(owner.act("problem.source", &query).unwrap()["id"], "copy");
    owner.act("problem.delete", &query).unwrap();
    assert!(owner.act("problem.source", &query).is_err());
    assert!(owner.submit(copy).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn given_a_direct_question_with_a_new_constraint_when_an_older_answer_is_selected_then_the_successor_survives(
) {
    let provider = Arc::new(Script {
        route: Some("## Answer\nEVIDENCE"),
        ..Default::default()
    });
    let (owner, _) = chat_engine(&provider);
    let initial = owner
        .submit(reading("root", 1, "Station B is closed"))
        .await
        .unwrap();
    settle(&owner).await;
    let mut second = input("second", Some("root"), Mode::Continue);
    second.sources[0].text = "What if B reopened?".into();
    let next = owner.submit(second).await.unwrap();
    settle(&owner).await;
    let mut branch = input("branch", Some("root"), Mode::Continue);
    branch.sources[0].text =
        "If the fare doubles but B stays closed, what does my ticket cost? ".into();
    let fork = owner.submit(branch).await.unwrap();
    settle(&owner).await;
    assert_eq!(initial["thread"], next["thread"]);
    assert_ne!(initial["thread"], fork["thread"]);
    let state = owner.snapshot();
    let rows = state["answers"].as_array().unwrap();
    for key in ["second", "branch"] {
        let reply = rows.iter().find(|r| r["id"] == key).unwrap();
        assert_eq!(reply["question"], key);
        assert_eq!(reply["parent"], "root");
        assert!(reply["previous"].is_null());
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_second_window_when_revising_then_only_the_selected_solver_uploads_the_images() {
    let provider = Arc::new(Script::default());
    let mut config = models(&provider, "early", None);
    config.share_task = true;
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        config,
        "/work".into(),
    )
    .unwrap();
    let first = desktop("first", "screenshot", true, false);
    owner
        .capture(serde_json::from_value(first).unwrap())
        .unwrap();
    settle(&owner).await;
    let mut next = desktop("scroll", "screenshot", true, false);
    next["parent"] = serde_json::json!("first");
    next["mode"] = serde_json::json!("revise");
    next["sources"][0]["desktop"]["sequence"] = serde_json::json!(4);
    next["sources"][0]["image"] = serde_json::json!("data:image/png;base64,BAUG");
    owner
        .capture(serde_json::from_value(next).unwrap())
        .unwrap();
    settle(&owner).await;

    let tasks = provider.tasks.lock().unwrap();
    let calls = provider.calls.lock().unwrap();
    assert_eq!(tasks.len(), 6);
    let revised = &tasks[3..];
    assert_eq!(revised[0].sources.len(), 2);
    assert!(revised[0].sources.iter().all(|s| s.image.is_some()));
    assert!(revised[1..].iter().all(
        |task| task.sources.iter().all(|s| s.image.is_none()) && task.prompt.ends_with("early")
    ));
    assert_eq!(calls[4].1 - calls[3].1, Duration::from_secs(4));
    assert_eq!(calls[4].1, calls[5].1);
}

#[tokio::test]
async fn given_a_large_window_when_solving_then_the_model_sees_a_preview_and_sources_keeps_the_png()
{
    use base64::{engine::general_purpose::STANDARD, Engine};
    use image::{DynamicImage, ImageFormat, ImageReader};
    use serde_json::json;
    use std::io::Cursor;
    let provider = Arc::new(Script::default());
    let owner = real_threads(&provider);
    let mut png = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(3024, 1900)
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    let mut wire = desktop("large", "hybrid", true, true);
    let url = format!(
        "data:image/png;base64,{}",
        STANDARD.encode(png.into_inner())
    );
    wire["sources"][0]["image"] = json!(url);
    owner
        .submit(serde_json::from_value(wire).unwrap())
        .await
        .unwrap();
    settle(&owner).await;

    let params = json!({"id":"large","source":"large"});
    assert_eq!(owner.act("problem.source", &params).unwrap(), url);
    let tasks = provider.tasks.lock().unwrap();
    let input = tasks[0].sources[0].image.as_deref().unwrap();
    let data = STANDARD
        .decode(input.strip_prefix("data:image/png;base64,").unwrap())
        .unwrap();
    let reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Png);
    assert_eq!(reader.into_dimensions().unwrap(), (1512, 950));
    assert!(tasks[0].prompt.contains("Shortest route"));
}

#[tokio::test(start_paused = true)]
async fn given_an_ambiguous_route_when_the_backup_classifies_it_then_only_one_revision_reaches_chat() {
    let provider = Arc::new(Script {
        route: Some("## Answer\r\n**EVIDENCE**."),
        ..Default::default()
    });
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "ambiguous", Some("fallback")),
        "/work".into(),
    )
    .unwrap();
    let first = owner.submit(reading("root", 1, "B is closed")).await.unwrap();
    settle(&owner).await;
    let more = reading("more", 2, "The final stop is D");
    let receipt = owner.submit(more.clone()).await.unwrap();
    settle(&owner).await;
    assert_eq!(owner.submit(more).await.unwrap(), receipt);
    assert_eq!(first["thread"], receipt["thread"]);
    let snapshot = owner.snapshot();
    assert_eq!(snapshot["answers"].as_array().unwrap().len(), 2);
    assert_eq!(snapshot["answers"][1]["previous"], "root");
    let tasks = provider.tasks.lock().unwrap();
    assert_eq!(tasks.iter().filter(|t| t.prompt.starts_with("Classify")).count(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_two_ambiguous_routes_when_neither_can_classify_then_the_selected_answer_stays_intact() {
    let provider = Arc::new(Script {
        route: Some("## Answer\nEVIDENCE\nREQUEST"),
        ..Default::default()
    });
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "ambiguous", Some("fallback")),
        "/work".into(),
    )
    .unwrap();
    owner.submit(reading("root", 1, "B is closed")).await.unwrap();
    settle(&owner).await;
    let before = owner.snapshot();
    assert!(owner.submit(reading("more", 2, "The final stop is D")).await.is_err());
    assert_eq!(owner.snapshot(), before);
    let tasks = provider.tasks.lock().unwrap();
    assert_eq!(tasks.iter().filter(|t| t.prompt.starts_with("Classify")).count(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_a_slow_route_when_a_window_adds_evidence_then_solving_overlaps_without_publishing_early(
) {
    slow_revision("complete", "## Answer\nEVIDENCE", false).await;
}

#[tokio::test(start_paused = true)]
async fn given_a_failed_answer_when_a_second_view_repeats_it_then_solving_uses_the_routing_time() {
    slow_revision("failed", "## Answer\nREPEAT", false).await;
}

#[tokio::test(start_paused = true)]
async fn given_an_interrupted_answer_when_more_evidence_arrives_then_solving_uses_the_routing_time() {
    slow_revision("interrupted", "## Answer\nEVIDENCE", false).await;
}

#[tokio::test(start_paused = true)]
async fn given_a_failed_answer_when_ax_adds_context_then_solving_uses_the_routing_time() {
    slow_revision("failed", "## Answer\nEVIDENCE", true).await;
}

async fn slow_revision(status: &str, classification: &'static str, ax: bool) {
    let provider = Arc::new(Script {
        route: Some(classification),
        route_delay: 12,
        ..Default::default()
    });
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "late", None),
        "/work".into(),
    )
    .unwrap();
    owner
        .submit(reading("root", 1, "B is closed"))
        .await
        .unwrap();
    settle(&owner).await;
    owner.lock().answers[0].status = status.into();
    let before = owner.snapshot();
    let capture = if ax {
        reading("scroll", 3, "The last stop must be reached before noon")
    } else {
        let mut wire = desktop("scroll", "screenshot", true, false);
        wire["parent"] = "root".into();
        wire["mode"] = "continue".into();
        serde_json::from_value(wire).unwrap()
    };
    let start = TEST_CLOCK();
    let request = owner.submit(capture);
    tokio::pin!(request);
    tokio::select! {
        _ = waits::pace_async("before route decision", Duration::from_secs(11)) => {},
        _ = &mut request => panic!("published before classification"),
    }
    assert_eq!(owner.snapshot(), before);
    request.await.unwrap();
    let mut events = owner.changes();
    loop {
        let snapshot = owner.snapshot();
        let scroll = &snapshot["answers"][1];
        if scroll["status"] != "working" {
            assert_eq!(scroll["status"], "complete");
            assert_eq!(scroll["previous"], "root");
            assert_eq!(scroll["sources"].as_array().unwrap().len(), 2);
            break;
        }
        events.recv().await.unwrap();
    }
    assert!(TEST_CLOCK() - start < Duration::from_secs(14));
}

#[tokio::test(start_paused = true)]
async fn given_a_slow_repeat_when_the_draft_is_pending_then_no_backup_or_chat_is_created_for_it() {
    let provider = Arc::new(Script {
        route: Some("## Answer\nREPEAT"),
        route_delay: 8,
        ..Default::default()
    });
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "late", Some("alternate")),
        "/work".into(),
    )
    .unwrap();
    let receipt = owner
        .submit(reading("root", 1, "B is closed"))
        .await
        .unwrap();
    settle(&owner).await;
    let before = owner.snapshot();
    let mut wire = desktop("repeat", "screenshot", true, false);
    wire["parent"] = "root".into();
    wire["mode"] = "continue".into();
    assert_eq!(
        owner
            .submit(serde_json::from_value(wire).unwrap())
            .await
            .unwrap(),
        receipt
    );
    tokio::task::yield_now().await;
    let tasks = provider.tasks.lock().unwrap();
    let solvers = tasks
        .iter()
        .filter(|task| {
            !task.prompt.starts_with("Classify") && task.sources.iter().any(|s| s.id == "repeat")
        })
        .count();
    assert_eq!(solvers, 1);
    assert_eq!(owner.snapshot(), before);
}

#[tokio::test(start_paused = true)]
async fn given_a_desktop_task_when_streaming_then_request_the_solution_before_the_full_transcription() {
    let provider = Arc::new(Script::default());
    let (owner, _) = chat_engine(&provider);
    let wire = desktop("root", "hybrid", true, true);
    owner.submit(serde_json::from_value(wire).unwrap()).await.unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let prompt = &tasks.iter()
        .find(|task| task.prompt.contains("Give ONE simple solution"))
        .expect("base approach regardless of scheduling order")
        .prompt;
    let code = prompt.find("\n## Code\n").unwrap();
    let facts = prompt.find("\n## Sources\n").expect("retain the full problem separately");
    let walkthrough = prompt.find("\n## Walkthrough\n").unwrap();
    assert!(code < facts && facts < walkthrough, "do not block the code on transcribing every example");
}

#[tokio::test(start_paused = true)]
async fn given_a_design_doc_when_captured_then_the_model_gets_only_the_design_instructions() {
    let provider = Arc::new(Script::default());
    let (owner, _) = chat_engine(&provider);
    let mut wire = desktop("root", "hybrid", true, true);
    wire["sources"][0]["desktop"]["ax"]["blocks"][0]["text"] =
        "Design doc of recurring events".into();
    owner
        .submit(serde_json::from_value(wire).unwrap())
        .await
        .unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(owner.snapshot()["answers"].as_array().unwrap().len(), 1);
    assert!(tasks[0].design);
    assert!(tasks[0].prompt.contains("@dataclass"));
    let prompt = &tasks[0].prompt;
    let code = prompt.find("\n## Code\n").unwrap();
    let facts = prompt.find("\n## Sources\n").expect("retain the proposal separately");
    assert!(code < facts, "do not transcribe the document before giving usable code");
    assert!(!tasks[0].prompt.contains("time and space Big O"));
}

#[tokio::test(start_paused = true)]
async fn given_fine_print_when_only_pixels_are_available_then_primary_reads_original_and_backup_a_preview() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use image::{DynamicImage, ImageFormat};
    let mut bytes = std::io::Cursor::new(Vec::new());
    DynamicImage::new_rgb8(3024, 1900)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    let actual = format!("data:image/png;base64,{}", STANDARD.encode(bytes.into_inner()));
    for (design, ax) in [(true, true), (false, false), (false, true)] {
        let provider = Arc::new(Script::default());
        let mut request = task();
        request.design = design;
        let mode = if ax { "hybrid" } else { "screenshot" };
        let mut wire = desktop("window", mode, true, ax);
        wire["sources"][0]["image"] = actual.clone().into();
        request.sources = serde_json::from_value(wire["sources"].clone()).unwrap();
        models(&provider, "late", Some("alternate"))
            .race(request, TEST_CLOCK(), |_| Ok(()))
            .await
            .unwrap();
        let tasks = provider.tasks.lock().unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].sources[0].image.as_deref() == Some(actual.as_str()), !ax,
            "primary resolution for {mode}, design={design}");
        assert_eq!(tasks[1].sources[0].image.as_deref() == Some(actual.as_str()), design,
            "backup resolution for {mode}, design={design}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_an_extracted_task_when_a_revision_is_slow_then_the_backup_reads_the_new_image_and_prior_facts(
) {
    slow_screenshot_revision(false).await;
}

#[tokio::test(start_paused = true)]
async fn given_an_example_when_design_declarations_follow_then_both_models_can_recheck_the_call() {
    slow_screenshot_revision(true).await;
}

async fn slow_screenshot_revision(design: bool) {
    let provider = Arc::new(Script {
        route_delay: 8,
        route: Some("## Answer\nEVIDENCE"),
        ..Default::default()
    });
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "late", Some("alternate")),
        "/work".into(),
    )
    .unwrap();
    owner
        .submit(serde_json::from_value(desktop("root", "screenshot", true, false)).unwrap())
        .await
        .unwrap();
    settle(&owner).await;
    if design {
        owner.lock().answers[0].text = "## Question\nRecurring events\n## Sources\nAssume weekends only.\n## Cost\nDesign trade-off: limited availability.".into();
    }
    let mut wire = desktop("scroll", "screenshot", true, false);
    wire["parent"] = "root".into();
    wire["mode"] = "continue".into();
    wire["sources"][0]["desktop"]["sequence"] = 4.into();
    wire["sources"][0]["image"] = "data:image/png;base64,BAUG".into();
    let accepted = TEST_CLOCK();
    owner
        .submit(serde_json::from_value(wire).unwrap())
        .await
        .unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let calls = provider.calls.lock().unwrap();
    let solves: Vec<_> = tasks
        .iter()
        .zip(calls.iter())
        .filter(|(task, _)| {
            task.sources.len() == 2
                && !task.prompt.starts_with("Classify")
                && !task.prompt.contains("optimization would repeat")
        })
        .collect();
    assert_eq!(solves.len(), 2);
    let (primary, _) = solves[0];
    let (backup, (_, began)) = solves[1];
    let delay = *began - accepted;
    assert!((Duration::from_secs(8)..Duration::from_secs(9)).contains(&delay));
    assert!(primary.sources.iter().all(|s| s.image.is_some()));
    if design {
        for solve in [primary, backup] {
            assert!(solve.design);
            assert!(solve.sources.iter().all(|source| source.image.is_some()));
            assert!(!solve.prompt.contains("Assume weekends only"));
        }
        return;
    }
    assert!(backup.sources[0].image.is_none());
    assert_eq!(
        backup.sources[1].image.as_deref(),
        Some("data:image/png;base64,BAUG")
    );
    for solve in [primary, backup] {
        assert_eq!(solve.prompt.matches("Only one coupon per trip").count(), 1);
        assert!(solve.prompt.contains("Each flight is unidirectional."));
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_proposal_in_a_screenshot_when_solving_then_chat_and_reader_share_one_derived_diagram() {
    let provider = Arc::new(Script { proposal: true, ..Default::default() });
    let (owner, engine) = chat_engine(&provider);
    let request = desktop("root", "screenshot", true, false);
    let root = owner.submit(serde_json::from_value(request).unwrap()).await.unwrap();
    settle(&owner).await;
    let snapshot = owner.snapshot();
    let answers = snapshot["answers"].as_array().unwrap();
    let main = answers[0]["text"].as_str().unwrap();
    assert_eq!(answers[0]["status"], "complete");
    assert_eq!(main.matches("Roster --> Shift").count(), 1);
    assert!(answers[1..].iter().all(|a| a["status"] == "unavailable"));
    let thread = super::MobileChat::new(owner, engine)
        .thread(root["thread"].as_str().unwrap()).unwrap().unwrap();
    assert_eq!(thread.messages[1].text, main);
    assert!(!thread.messages[1].text.contains("Correction"));
}

#[tokio::test(start_paused = true)]
async fn given_starter_code_in_the_question_when_the_primary_stalls_then_the_backup_can_still_win() {
    let provider = Arc::new(Script::default());
    let start = TEST_CLOCK();
    let mut last = String::new();
    models(&provider, "template", Some("alternate"))
        .race(task(), start, |text| {
            last = text.to_owned();
            Ok(())
        })
        .await
        .unwrap();
    assert!(last.contains("## Answer\nalternate"));
    assert!(!last.contains("class Solution:"));
    assert_eq!(TEST_CLOCK() - start, Duration::from_secs(6));
}

#[test]
fn given_streaming_sections_when_checking_usefulness_then_only_real_solution_content_counts() {
    use crate::domain::problem::useful;
    assert!(!useful("## Question\n~~~text\nhello\n~~~\n## Code\n~~~python\n~~~"));
    assert!(!useful("## Sources\n~~~python\npass\n~~~\n## Answer\n"));
    assert!(useful("## Code\n~~~python3\nreturn 1"));
    assert!(useful("## Answer\nCheck shorter prefixes."));
}

#[tokio::test(start_paused = true)]
async fn given_a_design_guess_when_a_new_view_arrives_then_the_primary_reads_originals_without_the_guess() {
    let provider = Arc::new(Script {
        route: Some("## Answer\nEVIDENCE"),
        ..Default::default()
    });
    let (owner, _) = chat_engine(&provider);
    let mut root = desktop("root", "hybrid", true, true);
    root["sources"][0]["desktop"]["ax"]["blocks"][0]["text"] = "Design doc of recurring events".into();
    owner.submit(serde_json::from_value(root).unwrap()).await.unwrap();
    settle(&owner).await;
    owner.lock().answers[0].text =
        "## Question\nSchedule\n\nAssume weekends only.\n## Cost\nDesign trade-off: limited availability.".into();
    let mut next = desktop("next", "screenshot", true, false);
    next["parent"] = "root".into();
    next["mode"] = "continue".into();
    next["sources"][0]["desktop"]["sequence"] = 4.into();
    next["sources"][0]["image"] = "data:image/png;base64,BAUG".into();
    owner.submit(serde_json::from_value(next).unwrap()).await.unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let primary = tasks.iter().find(|t| t.sources.len() == 2 && !t.prompt.starts_with("Classify")).unwrap();
    assert!(primary.sources.iter().all(|s| s.image.is_some()));
    assert!(primary.design);
    assert!(primary.prompt.contains("Design doc of recurring events"));
    assert!(!primary.prompt.contains("Assume weekends only."));
}

#[tokio::test(start_paused = true)]
async fn given_a_finished_design_when_the_provider_never_closes_then_preserve_it_and_record_the_timeout() {
    let provider = Arc::new(Script::default());
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "slow-finish", None),
        "/work".into(),
    ).unwrap();
    let start = TEST_CLOCK();
    owner.submit(reading("root", 1, "Design doc of recurring events")).await.unwrap();
    settle(&owner).await;
    let design = owner.lock().answers[0].clone();
    assert_eq!(TEST_CLOCK() - start, Duration::from_secs(45));
    assert_eq!(design.status, "failed");
    assert!(design.base_complete);
    assert!(design.text.contains("Roster --> Shift"));
    assert!(design.text.contains("~~~pseudocode\nRoster(shifts=[])\n~~~"));
    assert!(design.missing.is_empty());
    let mut library = owner.lock();
    let mut partial = design.clone();
    partial.id = "partial".into();
    partial.previous = Some(design.id.clone());
    partial.missing.push("Walkthrough".into());
    partial.text = "incomplete".into();
    library.answers.push(partial.clone());
    let saved = crate::domain::library::chats::settled_turns(&library, &design.thread)
        .expect("chat retains a complete answer after the next incomplete revision");
    assert_eq!(saved[0][1], design.text);
    assert!(!crate::domain::library::needs_retry(&design));
    assert!(crate::domain::library::needs_retry(&partial));
    assert_eq!(provider.calls.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_a_proposal_in_a_screen_when_its_cue_arrives_then_no_algorithm_calls_run() {
    let provider = Arc::new(Script { proposal: true, ..Default::default() });
    let mut config = models(&provider, "early", None);
    config.share_task = true;
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        config,
        "/work".into(),
    ).unwrap();
    let request = desktop("root", "screenshot", true, false);
    owner.submit(serde_json::from_value(request).unwrap()).await.unwrap();
    settle(&owner).await;
    assert_eq!(provider.calls.lock().unwrap().len(), 1);
    let state = owner.snapshot();
    let answers = state["answers"].as_array().unwrap();
    assert_eq!(answers[0]["status"], "complete");
    assert!(answers[1..].iter().all(|a| a["status"] == "unavailable"));
}

#[tokio::test(start_paused = true)]
async fn given_a_fast_design_backup_when_it_offers_disconnected_types_then_the_primary_survives() {
    for (backup, winner) in [("orphan", "late"), ("duplicated", "late"), ("lost-default", "late"), ("linked", "linked")] {
        let provider = Arc::new(Script::default());
        let mut request = task();
        request.design = true;
        let mut frames = Vec::new();
        models(&provider, "late", Some(backup))
            .race(request, TEST_CLOCK(), |text| {
                frames.push(text.to_owned());
                Ok(())
            })
            .await
            .unwrap();
        assert!(frames.last().unwrap().contains(winner));
        assert!(frames.iter().all(|text| !text.contains("orphan") && !text.contains("duplicated") && !text.contains("lost-default")));
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_wrong_discount_when_code_also_needs_repair_then_only_code_uses_another_call() {
    for model in ["illustration", "unbound"] {
        let provider = Arc::new(Script::default());
        let owner = Problems::new(
            Arc::new(MemoryThreads::default()),
            Arc::new(MemoryStore::default()),
            models(&provider, model, None),
            "/work".into(),
        ).unwrap();
        let wire = desktop("root", "screenshot", true, false);
        owner.capture(serde_json::from_value(wire).unwrap()).unwrap();
        settle(&owner).await;
        let tasks = provider.tasks.lock().unwrap();
        assert_eq!(tasks.len(), if model == "unbound" { 6 } else { 3 });
        if model == "unbound" {
            let repair = tasks.iter().find(|t| t.prompt.starts_with("Repair only")).unwrap();
            assert!(repair.prompt.contains("indexed variable source"));
            assert!(repair.prompt.contains("sections: Code."));
            assert!(repair.sources[0].image.is_some());
        }
        let snapshot = owner.snapshot();
        let answer = &snapshot["answers"][0];
        assert_eq!(answer["status"], "complete");
        let text = answer["text"].as_str().unwrap();
        assert!(text.contains(r"\lfloor 7/2 \rfloor + 5 = 8"));
        assert!(!text.contains("source[edge]"));
    }
}

#[tokio::test(start_paused = true)]
async fn given_mirrored_one_way_edges_when_time_remains_then_one_capture_corrects_only_the_code() {
    let provider = Arc::new(Script::default());
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "mirrored", None),
        "/work".into(),
    ).unwrap();
    let wire = desktop("root", "screenshot", true, false);
    owner.capture(serde_json::from_value(wire).unwrap()).unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let repair = tasks.iter().find(|t| t.prompt.starts_with("Repair only")).unwrap();
    assert!(repair.prompt.contains("both directions"));
    assert!(repair.sources[0].image.is_some());
    let snapshot = owner.snapshot();
    let answer = &snapshot["answers"][0];
    assert_eq!(answer["status"], "complete");
    let text = answer["text"].as_str().unwrap();
    assert!(text.contains("reverse[b].append"));
    assert!(!text.contains("graph[b].append"));
    assert_eq!(text.matches("Each connection is unidirectional.").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_a_desktop_draft_when_an_example_needs_repair_then_it_has_the_capture_and_exact_text() {
    let provider = Arc::new(Script::default());
    let owner = Problems::new(
        Arc::new(MemoryThreads::default()),
        Arc::new(MemoryStore::default()),
        models(&provider, "malformed", None),
        "/work".into(),
    ).unwrap();
    let wire = desktop("root", "hybrid", true, true);
    owner.capture(serde_json::from_value(wire).unwrap()).unwrap();
    settle(&owner).await;
    let tasks = provider.tasks.lock().unwrap();
    let repair = tasks.iter().find(|t| t.prompt.starts_with("Repair only")).unwrap();
    assert!(repair.prompt.contains("B is closed."));
    assert!(repair.sources[0].image.is_some());
}

#[tokio::test(start_paused = true)]
async fn given_a_stalled_primary_when_the_backup_code_is_invalid_then_only_keep_the_finished_explanation() {
    let provider = Arc::new(Script::default());
    let mut request = task();
    request.design = true;
    let mut last = String::new();
    let result = models(&provider, "stalled", Some("orphan"))
        .race(request, TEST_CLOCK(), |text| {
            last = text.to_owned();
            Ok(())
        })
        .await;
    assert_eq!(result.unwrap_err(), "reader deadline");
    assert!(last.contains("## Answer\norphan"));
    assert!(!last.contains("## Code"));
}

#[tokio::test(start_paused = true)]
async fn given_a_design_outline_when_only_the_document_page_changes_then_keep_the_new_evidence() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use image::{DynamicImage, ImageFormat};

    fn view(id: &str, change: u32) -> Capture {
        let mut wire = desktop(id, "hybrid", true, true);
        let source = &mut wire["sources"][0];
        source["desktop"]["ax"]["blocks"][0]["text"] = "Design doc of reports".into();
        source["desktop"]["sequence"] = (if id == "original" { 1 } else { 2 }).into();
        let pixels = image::GrayImage::from_fn(800, 600, |x, y| {
            let ink = y < change && (200..600).contains(&x) && y % 5 == 0;
            image::Luma([if ink { 20 } else { 255 }])
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageLuma8(pixels).write_to(&mut bytes, ImageFormat::Png).unwrap();
        source["image"] = format!("data:image/png;base64,{}", STANDARD.encode(bytes.into_inner())).into();
        if id != "original" {
            wire["parent"] = "original".into();
            wire["mode"] = "continue".into();
        }
        serde_json::from_value(wire).unwrap()
    }

    for (height, route, expected) in [(600, "## Answer\nREPEAT", 2), (60, "## Answer\nREPEAT", 1)] {
        let provider = Arc::new(Script { route: Some(route), ..Default::default() });
        let (owner, _) = chat_engine(&provider);
        let first = owner.submit(view("original", 0)).await.unwrap();
        settle(&owner).await;
        let next = owner.submit(view("scroll", height)).await.unwrap();
        settle(&owner).await;
        assert_eq!(next == first, expected == 1);
        assert_eq!(owner.lock().answers.last().unwrap().sources.len(), expected);
    }
}

#[tokio::test(start_paused = true)]
async fn given_four_design_bullets_when_only_the_summary_is_too_long_then_preserve_rules_without_another_call() {
    let provider = Arc::new(Script { proposal: true, extra_rules: true, ..Default::default() });
    let (owner, _) = chat_engine(&provider);
    owner.submit(reading("root", 1, "Design doc of recurring events")).await.unwrap();
    settle(&owner).await;
    assert_eq!(provider.calls.lock().unwrap().len(), 1);
    let answer = &owner.snapshot()["answers"][0];
    assert_eq!(answer["status"], "complete");
    let text = answer["text"].as_str().unwrap();
    assert!(text.contains("Roster --> Shift"));
    assert!(text.contains("class Roster:"));
    let details = text.split_once("## Walkthrough").unwrap().1;
    for rule in ["Keep the assigned shifts.", "Preserve the owner.", "Assign the shift."] {
        assert!(details.contains(rule));
        assert_eq!(text.matches(rule).count(), 1);
    }
}
