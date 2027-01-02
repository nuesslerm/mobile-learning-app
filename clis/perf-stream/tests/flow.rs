use perf_stream::infrastructure::{server, store::LogStore};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

fn request(port: u16, head: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    stream.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(stream, "{head} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    out
}

fn start() -> u16 {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let store = Arc::new(LogStore::new(None).unwrap());
    std::thread::spawn(move || server::serve(&format!("127.0.0.1:{port}"), store, None, Default::default()).unwrap());
    waits::wait_until("perf stream listener", Duration::from_secs(5), || TcpStream::connect(("127.0.0.1", port)).ok()).unwrap();
    port
}

#[test]
fn given_a_waiting_viewer_when_samples_are_posted_then_the_poll_returns_them_at_once_and_the_summary_counts_them() {
    let port = start();
    let waiting = std::thread::spawn(move || request(port, "GET /poll?from=0", ""));
    let posted = request(port, "POST /samples", r#"[{"t":1,"jsFps":58,"uiFps":60,"cpu":12,"memMb":50,"commits":3,"renders":9,"renderMs":2.5,"top":[{"name":"render","selfMs":4}]}]"#);
    assert!(posted.contains(r#"{"ok":true}"#), "{posted}");
    let polled = waiting.join().unwrap();
    assert!(polled.contains(r#""jsFps":58.0"#), "{polled}");

    let summary = request(port, "GET /summary.json", "");
    assert!(summary.contains(r#""samples":1"#) && summary.contains(r#""commits":3"#) && summary.contains(r#""name":"render""#), "{summary}");
}

#[test]
fn given_a_malformed_body_when_posted_then_the_server_answers_400() {
    assert!(request(start(), "POST /samples", "nope").starts_with("HTTP/1.1 400"));
}

#[test]
fn given_a_site_directory_when_the_root_is_requested_then_its_index_is_served_and_paths_above_it_are_refused() {
    let dir = std::env::temp_dir().join(format!("perf-stream-site-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<h1>dash</h1>").unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let store = Arc::new(LogStore::new(None).unwrap());
    let site = Some(dir.clone());
    std::thread::spawn(move || server::serve(&format!("127.0.0.1:{port}"), store, site, Default::default()).unwrap());
    waits::wait_until("perf stream listener", Duration::from_secs(5), || TcpStream::connect(("127.0.0.1", port)).ok()).unwrap();
    assert!(request(port, "GET /", "").contains("<h1>dash</h1>"));
    assert!(request(port, "GET /../Cargo.toml", "").starts_with("HTTP/1.1 404"));
}
