//! The files and commands of the service's own model calls at the executor: what `ExecFiles` and `ExecCommands` send, and what they make of the answers.
//! The executor is a double that keeps files in memory and answers the file actions and `run_command` like the real one's contract.
use base64::Engine;
use rca_exec_channel::remote::{ActionOutput, RemoteError};
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_service::infrastructure::exec_ports::{AskExecutor, ExecCommands, ExecFiles};
use remote_chat_agent_core::application::ports::{Commands, WorkspaceFiles};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub type Files = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

fn answer(result: Value) -> Result<ActionOutput, RemoteError> {
    Ok(ActionOutput { result, output: String::new() })
}

pub fn executor() -> (Arc<AskExecutor>, Files, Arc<ScriptedChannel>, Arc<Registry>) {
    let files: Files = Arc::default();
    let held = files.clone();
    let b64 = base64::engine::general_purpose::STANDARD;
    let channel = ScriptedChannel::new(move |tool, args| {
        let path = args["path"].as_str().unwrap_or_default().trim_end_matches('/').to_string();
        let mut files = held.lock().unwrap();
        let bytes = || b64.decode(args["data"].as_str().unwrap_or_default()).unwrap();
        match tool {
            "write_bytes" => {
                let data = bytes();
                files.insert(path.clone(), data.clone());
                answer(json!({"path": path, "bytes": data.len()}))
            }
            "append_file" => {
                let data = bytes();
                files.entry(path.clone()).or_default().extend(&data);
                answer(json!({"path": path, "bytes": data.len()}))
            }
            "remove_path" => {
                let before = files.len();
                files.retain(|name, _| name != &path && !name.starts_with(&format!("{path}/")));
                answer(json!({"path": path, "removed": files.len() != before}))
            }
            "make_dir" => answer(json!({"path": path, "created": true})),
            "stat" => match files.get(&path) {
                Some(data) => answer(json!({"kind": "file", "size": data.len(), "modified_ms": 1_000})),
                None if files.keys().any(|name| name.starts_with(&format!("{path}/"))) => answer(json!({"kind": "dir", "size": 0, "modified_ms": 1_000})),
                None => Err(RemoteError::Action { code: "NOT_FOUND".into(), message: format!("{path} does not exist") }),
            },
            "read_chunk" => {
                let offset = args["offset"].as_u64().unwrap_or(0) as usize;
                match files.get(&path) {
                    Some(data) => {
                        let part = &data[offset.min(data.len())..];
                        answer(json!({"data": b64.encode(part), "offset": offset, "bytes": part.len(), "total_bytes": data.len(), "eof": true}))
                    }
                    None => Err(RemoteError::Action { code: "NOT_FOUND".into(), message: format!("{path} does not exist") }),
                }
            }
            "list_dir" => {
                let prefix = format!("{path}/");
                let mut seen: BTreeMap<String, (&str, usize)> = BTreeMap::new();
                for (name, data) in files.iter().filter(|(name, _)| name.starts_with(&prefix)) {
                    let rest = &name[prefix.len()..];
                    match rest.split_once('/') {
                        Some((dir, _)) => seen.insert(dir.to_string(), ("dir", 0)),
                        None => seen.insert(rest.to_string(), ("file", data.len())),
                    };
                }
                answer(json!({"entries": seen.into_iter().map(|(name, (kind, size))| json!({"name": name, "kind": kind, "size": size})).collect::<Vec<_>>()}))
            }
            "run_command" => {
                let command = args["command"].as_str().unwrap_or_default();
                let (code, output) = if command.contains("'fails'") { (1, "boom") } else { (0, "1 file changed") };
                Ok(ActionOutput { result: json!({"exit_code": code, "timed_out": false, "cancelled": false, "truncated": false}), output: format!("{output}|{command}|{}", args["cwd"].as_str().unwrap_or("")) })
            }
            other => panic!("the double does not answer {other}"),
        }
    });
    let at = AskExecutor::new("ask-w".into());
    let registry = Arc::new(Registry::default());
    registry.open("ask-w", channel.clone()).unwrap();
    at.bind(registry.clone());
    (at, files, channel, registry)
}

/// The files adapter blocks, so it is driven from a blocking thread as the ladder's run is.
async fn on_a_blocking_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(work).await.unwrap()
}

#[tokio::test]
async fn given_an_executor_when_files_are_written_appended_read_listed_and_removed_then_each_goes_through_its_action() {
    let (at, files, _, _) = executor();
    let handle = tokio::runtime::Handle::current();

    let seen = on_a_blocking_thread(move || {
        let fs = ExecFiles::new(at, handle);
        let dir = Path::new("/w/ask/s1");
        // When bytes are written, appended to and read back, and the directory is listed and walked
        fs.write(&dir.join("a.bin"), &[0, 1, 255]).unwrap();
        fs.append(&dir.join("log.txt"), b"x").unwrap();
        fs.append(&dir.join("log.txt"), b"y").unwrap();
        fs.write(&dir.join("sub/b.txt"), b"b").unwrap();
        let read = fs.read(&dir.join("a.bin"));
        let log = fs.read(&dir.join("log.txt"));
        let listed = fs.list(dir);
        let walked: Vec<_> = fs.files_under(dir).into_iter().map(|(path, bytes)| (path.to_string_lossy().into_owned(), bytes)).collect();
        let (there, missing, age) = (fs.exists(&dir.join("a.bin")), fs.exists(&dir.join("nope")), fs.age(&dir.join("a.bin")));
        fs.remove(dir);
        (read, log, listed, walked, there, missing, age.is_some(), fs.exists(&dir.join("a.bin")))
    })
    .await;

    // Then the bytes come back exactly, the listing and the walk see every file, a missing path is not there, and removing the directory takes its files
    let (read, log, listed, walked, there, missing, aged, after) = seen;
    assert_eq!(read, Some(vec![0, 1, 255]));
    assert_eq!(log, Some(b"xy".to_vec()));
    assert_eq!(listed.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>(), vec!["/w/ask/s1/a.bin", "/w/ask/s1/log.txt", "/w/ask/s1/sub"]);
    assert_eq!(walked.len(), 3);
    assert!(walked.contains(&("/w/ask/s1/sub/b.txt".to_string(), b"b".to_vec())));
    assert!((there, !missing, aged, !after) == (true, true, true, true));
    assert!(files.lock().unwrap().is_empty());
}

#[tokio::test]
async fn given_an_executor_when_a_command_runs_then_the_program_is_quoted_in_the_asked_directory_and_a_failure_carries_its_output() {
    let (at, _, channel, _) = executor();
    let commands = ExecCommands::new(at);

    let stat = commands.run("git", &["diff", "--stat", "a b"], Some(Path::new("/w/ask/s1")), None).await.expect("the command succeeds");
    let failed = commands.run("git", &["fails"], None, None).await.err().expect("a nonzero exit fails");

    assert_eq!(stat.stdout, "1 file changed|'git' 'diff' '--stat' 'a b'|/w/ask/s1");
    assert!(failed.message.contains("boom"), "{}", failed.message);
    assert_eq!(channel.calls().iter().filter(|(tool, _)| tool == "run_command").count(), 2);
}

#[tokio::test]
async fn given_no_connected_executor_when_a_file_or_command_is_asked_for_then_nothing_is_there_and_the_command_fails() {
    let at = AskExecutor::new("ask-w".into());
    at.bind(Arc::new(Registry::default()));
    let handle = tokio::runtime::Handle::current();
    let commands = ExecCommands::new(at.clone());

    let there = on_a_blocking_thread(move || ExecFiles::new(at, handle).exists(Path::new("/w/x"))).await;
    let failed = commands.run("git", &["status"], None, None).await;

    assert!(!there);
    assert!(failed.is_err());
}
