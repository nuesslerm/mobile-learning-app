use crate::domain::queries::Shelf;
use crate::domain::types::{Body, Command, ModelSelection, Receipt};
use crate::testing::{CountingIds, FixedClock};
use serde_json::{json, Value};
use std::sync::Arc;
use super::engine::Engine;
use super::memory_store::MemoryStore;

fn engine_over(store: Arc<MemoryStore>) -> Engine {
    Engine::new(Box::new(store), "/work".into(), Arc::new(FixedClock(1_700_000_000_000)), Arc::new(CountingIds::default()))
}

fn create(engine: &Engine, id: &str, workspace: Option<&str>) {
    let body = Body::NeutralCreate { title: format!("title of {id}"), workspace: workspace.map(String::from), driver: Some("claudeAgent".into()), model: None };
    let receipt = engine.dispatch(Command { command_id: format!("c-{id}"), thread_id: id.into(), body }, "agent").unwrap();
    assert!(receipt.accepted, "{:?}", receipt.error);
}

fn record(engine: &Engine, id: &str, turn: Option<&str>, event: Value) -> i64 {
    let body = Body::NeutralEvent { turn_id: turn.map(String::from), event };
    engine.dispatch(Command { command_id: "e".into(), thread_id: id.into(), body }, "agent").unwrap().events[0].sequence
}

#[test]
fn given_threads_that_interleave_their_events_when_read_then_each_sees_only_its_own_in_the_one_sequence_with_the_gaps_the_other_leaves() {
    // Given two threads of the agent API and a thread of the thread view, whose events are recorded alternately
    let engine = engine_over(Arc::default());
    create(&engine, "a", Some("w1"));
    create(&engine, "b", None);
    let view = Body::Create { title: "view".into(), cwd: None, model_selection: ModelSelection { cli: "opencode".into(), provider_id: None, model_id: None }, runtime_mode: "full-access".into(), interaction_mode: "default".into(), branch: None, worktree_path: None };
    engine.dispatch(Command { command_id: "v".into(), thread_id: "v".into(), body: view }, "client").unwrap();
    let seqs = [
        record(&engine, "a", Some("u1"), json!({"type": "turn.started"})),
        record(&engine, "b", Some("u2"), json!({"type": "turn.started"})),
        record(&engine, "a", Some("u1"), json!({"type": "message.delta", "role": "assistant", "text": "x"})),
    ];
    // When each thread's neutral events are read from the start and after its first
    let (a_all, a_last) = engine.neutral_events("a", 0).unwrap().unwrap();
    let (a_after, _) = engine.neutral_events("a", seqs[0]).unwrap().unwrap();
    let (b_all, b_last) = engine.neutral_events("b", 0).unwrap().unwrap();
    // Then a has its two events with the sequence numbers they were given, b its one, and the newest of each is its own
    assert_eq!(a_all.iter().map(|e| e.sequence).collect::<Vec<_>>(), [seqs[0], seqs[2]]);
    assert_eq!((a_last, b_all.iter().map(|e| e.sequence).collect::<Vec<_>>(), b_last), (seqs[2], vec![seqs[1]], seqs[1]));
    assert_eq!(a_after.iter().map(|e| e.sequence).collect::<Vec<_>>(), [seqs[2]]);
    assert!(seqs[2] - seqs[0] > 1, "b's event sits between a's, so a's sequence has a gap: {seqs:?}");
    // And the thread of the thread view is no thread of the agent API, and a thread nobody created is none either
    assert!(engine.neutral_events("v", 0).unwrap().is_none() && engine.neutral_thread("v").unwrap().is_none() && engine.neutral_thread("nope").unwrap().is_none());
    assert_eq!(engine.neutral_threads().unwrap().iter().map(|t| t.thread.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
}

#[test]
fn given_turns_that_end_for_each_reason_when_the_thread_is_read_then_it_runs_until_the_turn_finishes_and_a_late_finish_settles_nothing() {
    let engine = engine_over(Arc::default());
    create(&engine, "t", Some("w1"));
    let state = |engine: &Engine| engine.neutral_thread("t").unwrap().unwrap().thread.latest_turn.map(|turn| (turn.turn_id, turn.state));
    assert_eq!(state(&engine), None);
    for (reason, settled) in [("completed", "completed"), ("interrupted", "interrupted"), ("failed", "error")] {
        // Given a turn that started
        let turn = format!("turn-{reason}");
        record(&engine, "t", Some(&turn), json!({"type": "turn.started"}));
        // Then the thread runs it
        assert_eq!(state(&engine), Some((turn.clone(), "running".into())), "{reason}");
        // When it finishes for the reason, Then the thread has settled it that way
        record(&engine, "t", Some(&turn), json!({"type": "turn.finished", "reason": reason}));
        assert_eq!(state(&engine), Some((turn.clone(), settled.into())), "{reason}");
    }
    // And a finish that names a turn other than the running one leaves the running one running
    record(&engine, "t", Some("current"), json!({"type": "turn.started"}));
    record(&engine, "t", Some("old"), json!({"type": "turn.finished", "reason": "completed"}));
    assert_eq!(state(&engine), Some(("current".into(), "running".into())));
}

#[test]
fn given_a_log_on_a_store_when_another_engine_opens_it_then_the_threads_defaults_turn_and_newest_sequence_are_the_same() {
    // Given an engine whose threads ran, over a store that outlives it
    let store: Arc<MemoryStore> = Arc::default();
    let first = engine_over(store.clone());
    create(&first, "t", Some("w1"));
    record(&first, "t", Some("u1"), json!({"type": "turn.started"}));
    let newest = record(&first, "t", Some("u1"), json!({"type": "message.delta", "role": "assistant", "text": "hi"}));
    drop(first);
    // When an engine opens the same log and starts (as the service does after a restart)
    let second = engine_over(store);
    let stale = second.start().unwrap();
    // Then the thread has the defaults it was created with, the sequence of its newest event, and the turn the crash left running was interrupted
    let view = second.neutral_thread("t").unwrap().unwrap();
    assert_eq!((view.neutral.workspace.as_deref(), view.neutral.driver.as_deref(), view.neutral.last_seq), (Some("w1"), Some("claudeAgent"), newest));
    assert_eq!(stale.iter().map(|s| s.thread_id.as_str()).collect::<Vec<_>>(), ["t"]);
    assert_eq!(view.thread.latest_turn.map(|t| t.state), Some("interrupted".to_string()));
    // And the next event of the thread continues the sequence
    assert!(record(&second, "t", None, json!({"type": "usage", "input_tokens": 1, "output_tokens": 1})) > newest);
}

#[test]
fn given_a_thread_when_it_is_created_again_then_the_engine_refuses_it() {
    let engine = engine_over(Arc::default());
    create(&engine, "t", None);
    let again = Body::NeutralCreate { title: "other".into(), workspace: None, driver: None, model: None };
    let receipt = engine.dispatch(Command { command_id: "c2".into(), thread_id: "t".into(), body: again }, "agent").unwrap();
    assert_eq!((receipt.accepted, receipt.error.map(|e| e.0)), (false, Some("thread_exists".to_string())));
}

fn ask(engine: &Engine, thread: &str, body: Body) -> Receipt {
    engine.dispatch(Command { command_id: "c".into(), thread_id: thread.into(), body }, "agent").unwrap()
}

fn turn(engine: &Engine, thread: &str, id: &str, prompt: &str, reply: &str, end: Option<&str>) {
    record(engine, thread, Some(id), json!({"type": "turn.started"}));
    record(engine, thread, Some(id), json!({"type": "message.delta", "role": "user", "text": prompt}));
    record(engine, thread, Some(id), json!({"type": "message.delta", "role": "assistant", "text": reply}));
    if let Some(reason) = end {
        record(engine, thread, Some(id), json!({"type": "turn.finished", "reason": reason}));
    }
}

fn kinds(engine: &Engine, thread: &str) -> Vec<String> {
    engine.neutral_events(thread, 0).unwrap().unwrap().0.iter().map(|e| e.payload["event"]["type"].as_str().unwrap().to_string()).collect()
}

#[test]
fn given_a_source_thread_on_a_store_when_a_fresh_engine_forks_it_then_it_loads_the_source_from_its_log_and_the_fork_survives_a_restart_with_its_turns_and_lineage() {
    // Given a source with a completed turn and a running one, written by an engine that is gone
    let store: Arc<MemoryStore> = Arc::default();
    let before = engine_over(store.clone());
    create(&before, "src", Some("w1"));
    turn(&before, "src", "u1", "one", "first", Some("completed"));
    turn(&before, "src", "u2", "two", "partial", None);
    let source_newest = before.neutral_thread("src").unwrap().unwrap().neutral.last_seq;
    drop(before);
    // When an engine that has not seen the source forks it (naming the running turn first), and an engine over the same log reads the fork
    let engine = engine_over(store.clone());
    let running = ask(&engine, "fork", Body::Fork { source: "src".into(), at_turn: Some("u2".into()), title: None });
    let forked = ask(&engine, "fork", Body::Fork { source: "src".into(), at_turn: None, title: None });
    let missing = ask(&engine, "other", Body::Fork { source: "nobody".into(), at_turn: None, title: None });
    let reopened = engine_over(store);
    reopened.start().unwrap();
    // Then the running turn is refused and so is a source nobody has, and the fork was decided and kept
    assert_eq!((running.accepted, running.error.map(|e| e.0)), (false, Some("FORK_SOURCE_RUNNING".to_string())));
    assert_eq!((missing.accepted, missing.error.map(|e| e.0)), (false, Some("THREAD_NOT_FOUND".to_string())));
    assert!(forked.accepted, "{:?}", forked.error);
    assert_eq!(forked.events[0].kind, "thread.created");
    // And its events are the marker and the finished turn's four, numbered after everything the source had, and the source's own are untouched
    assert_eq!(kinds(&engine, "fork"), ["thread.forked", "turn.started", "message.delta", "message.delta", "turn.finished"]);
    let fork_seqs: Vec<i64> = engine.neutral_events("fork", 0).unwrap().unwrap().0.iter().map(|e| e.sequence).collect();
    assert!(fork_seqs[0] > source_newest && fork_seqs.windows(2).all(|w| w[0] < w[1]), "{fork_seqs:?} after {source_newest}");
    assert_eq!(kinds(&engine, "src").len(), 7);
    // And the reopened engine has the fork's lineage, title and turn from its log, and the source is not changed by being forked
    let view = reopened.neutral_thread("fork").unwrap().unwrap();
    assert_eq!(view.thread.title, "title of src fork");
    assert_eq!(view.lifecycle.lineage.as_ref().map(|l| (l.parent.as_deref(), l.root.as_str())), Some((Some("src"), "src")));
    assert_eq!(view.neutral.turns.iter().map(|t| (t.id.as_str(), t.state.as_str(), t.prompt.as_str())).collect::<Vec<_>>(), [("u1", "completed", "one")]);
    assert_eq!(view.neutral.inherited, ["u1"]);
}

#[test]
fn given_queue_and_settle_commands_when_dispatched_then_a_refusal_is_a_receipt_with_the_contracts_code_and_what_was_decided_is_in_the_thread_s_state_after_a_restart() {
    // Given a thread, a prompt added with no item id (the engine names it), and one added with a name
    let store: Arc<MemoryStore> = Arc::default();
    let engine = engine_over(store.clone());
    create(&engine, "t", Some("w1"));
    let add = |item: Option<&str>, prompt: &str| Body::QueueAdd { item: item.map(String::from), prompt: prompt.into(), attachments: vec![], workspace: None, driver: Some("claudeAgent".into()), model: None, runtime_mode: None, interaction_mode: None };
    let named = ask(&engine, "t", add(None, "first"));
    ask(&engine, "t", add(Some("q2"), "second"));
    // When it is snoozed until the instant of the clock, then until a moment after, and a queued prompt is started while the queue is not first in line
    let now = 1_700_000_000_000u64;
    let past = ask(&engine, "t", Body::SettleSet { to: crate::domain::lifecycle::SettleTo::Snoozed, until_ms: Some(now), at_ms: None });
    let queued = ask(&engine, "t", Body::SettleSet { to: crate::domain::lifecycle::SettleTo::Snoozed, until_ms: Some(now + 1), at_ms: None });
    let out_of_turn = ask(&engine, "t", Body::QueueStart { item: "q2".into() });
    // Then the engine named the item, the snoozes were refused (the first as not in the future, the second as queued), and so was the start
    assert!(named.accepted);
    let item = named.events[0].payload["event"]["item"]["item"].as_str().unwrap().to_string();
    assert!(!item.is_empty() && item != "q2", "{item}");
    assert_eq!(past.error.map(|e| e.0), Some("SNOOZE_NOT_FUTURE".to_string()));
    assert_eq!(queued.error.map(|e| e.0), Some("SNOOZE_QUEUED".to_string()));
    assert_eq!((out_of_turn.accepted, out_of_turn.error.map(|e| e.0)), (false, Some("ITEM_NOT_QUEUED".to_string())));
    // And the queue is what was decided, in a fresh engine over the same log too, with the time the add was made
    let reopened = engine_over(store);
    for engine in [&engine, &reopened] {
        let view = engine.neutral_thread("t").unwrap().unwrap();
        assert_eq!(view.lifecycle.queue.iter().map(|q| q.item.as_str()).collect::<Vec<_>>(), [item.as_str(), "q2"]);
        assert_eq!(view.lifecycle.queue[0].created_at_ms, now);
    }
}

#[test]
fn given_threads_of_several_kinds_when_searched_listed_and_shelved_through_a_fresh_engine_then_it_hydrates_them_all_and_deleted_ones_leave_the_list_and_archived_ones_the_search() {
    // Given a log of threads: one titled for the search, one archived, one deleted and one settled, written by an engine that is gone
    let store: Arc<MemoryStore> = Arc::default();
    let before = engine_over(store.clone());
    for id in ["login", "archived", "deleted", "settled"] {
        create(&before, id, Some("w1"));
    }
    for id in ["login", "archived", "deleted"] {
        ask(&before, id, Body::MetaUpdate { title: Some(format!("{id} fix")), model_selection: None, cwd: None, branch: None, worktree_path: None });
    }
    ask(&before, "archived", Body::LifecycleArchive { archive: true });
    ask(&before, "deleted", Body::LifecycleDelete { only_if_unused: false });
    ask(&before, "settled", Body::SettleSet { to: crate::domain::lifecycle::SettleTo::Settled, until_ms: None, at_ms: None });
    drop(before);
    // When a fresh engine starts over the log and is searched, listed and asked for the shelves
    let engine = engine_over(store);
    engine.start().unwrap();
    let hits = engine.search_threads("fix", 10).unwrap();
    let listed: Vec<String> = engine.neutral_threads().unwrap().iter().map(|v| v.thread.id.clone()).collect();
    let (archived, archived_views) = engine.thread_shelf(Shelf::Archived, None, 10).unwrap();
    let (settled, _) = engine.thread_shelf(Shelf::Settled, None, 10).unwrap();
    let (root, family) = engine.thread_family("login").unwrap();
    // Then the search finds the live titled thread only, the list has everything but the deleted one, and the shelves hold their own
    assert_eq!(hits.iter().map(|h| h.thread.as_str()).collect::<Vec<_>>(), ["login"]);
    let mut listed_sorted = listed;
    listed_sorted.sort();
    assert_eq!(listed_sorted, ["archived", "login", "settled"]);
    assert_eq!((archived.total, archived_views[0].thread.id.as_str()), (1, "archived"));
    assert_eq!(settled.rows.iter().map(|r| r.thread.as_str()).collect::<Vec<_>>(), ["settled"]);
    assert_eq!((root.as_deref(), family.iter().map(|v| v.thread.id.as_str()).collect::<Vec<_>>()), (Some("login"), vec!["login"]));
}
