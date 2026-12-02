use std::os::unix::fs::PermissionsExt;
use serde_json::json;
use t3_core::domain::events::EventDraft;
use t3_core::ports::EventStore;
use t3_store::SqliteStore;

fn draft(kind: &str, thread: &str) -> EventDraft {
    EventDraft { event_id: format!("event:{kind}"), kind: kind.into(), thread_id: Some(thread.into()), project_id: None, occurred_at: 10, payload: json!({ "n": kind }) }
}

#[test]
fn given_a_new_database_when_events_are_appended_then_they_read_back_in_one_global_sequence_and_the_file_is_private() {
    // Given a database file that does not exist yet
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t3.sqlite");
    let store = SqliteStore::open(&path).unwrap();

    // When two events are appended in one call and a third in another
    let first = store.append(vec![draft("a", "t1"), draft("b", "t1")], Some(("cmd-1", "thread.create"))).unwrap();
    let second = store.append(vec![draft("c", "t2")], None).unwrap();

    // Then the sequences run 1, 2, 3 and read back after any point
    assert_eq!((first[0].sequence, first[1].sequence, second[0].sequence), (1, 2, 3));
    assert_eq!(store.last_sequence().unwrap(), 3);
    assert_eq!(store.read_after(1).unwrap().iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(), ["b", "c"]);
    // and only the owner can read the file
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn given_a_command_receipt_when_it_is_looked_up_then_it_names_the_last_event_of_that_command() {
    let dir = tempfile::tempdir().unwrap();
    let store = SqliteStore::open(&dir.path().join("t3.sqlite")).unwrap();
    store.append(vec![draft("a", "t1"), draft("b", "t1")], Some(("cmd-1", "thread.create"))).unwrap();

    let receipt = store.receipt("cmd-1").unwrap().unwrap();

    assert_eq!((receipt.command_type.as_str(), receipt.sequence), ("thread.create", 2));
    assert!(store.receipt("cmd-unknown").unwrap().is_none());
}

#[test]
fn given_a_database_that_is_reopened_when_it_is_read_then_the_events_and_the_sequence_survive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t3.sqlite");
    SqliteStore::open(&path).unwrap().append(vec![draft("a", "t1")], None).unwrap();

    let reopened = SqliteStore::open(&path).unwrap();

    assert_eq!(reopened.last_sequence().unwrap(), 1);
    assert_eq!(reopened.read_after(0).unwrap()[0].payload, json!({ "n": "a" }));
}
