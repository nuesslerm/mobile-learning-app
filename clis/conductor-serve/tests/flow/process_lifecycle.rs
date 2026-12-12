use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn lifecycle_reports_and_gracefully_stops_the_conductor_server() {
    // Given a launched mapper listening on an OS-selected port
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let traffic = dir.path().join("traffic");
    let binary = env!("CARGO_BIN_EXE_conductor-serve");
    let mut server = Server(
        Command::new(binary)
            .args([
                "serve",
                "--native",
                "127.0.0.1:9",
                "--rca",
                "127.0.0.1:9",
                "--project",
                "test",
                "--repository",
                "test",
                "--state",
            ])
            .arg(dir.path().join("state.sqlite"))
            .arg("--traffic-dir")
            .arg(&traffic)
            .env("CONDUCTOR_RCA_BEARER", "fixture")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(server.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let ready: Value = serde_json::from_str(&line).unwrap();
    let address = ready["listen"].as_str().unwrap();
    let socket = std::os::unix::net::UnixStream::connect(traffic.join("traffic.sock")).unwrap();
    socket
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    let mut monitor = BufReader::new(socket)
        .lines()
        .map(|line| serde_json::from_str::<Value>(&line.unwrap()).unwrap());
    assert_eq!(monitor.next().unwrap()["event"], "ready");

    // When the client sends a request to the mapper
    let mut client = TcpStream::connect(address).unwrap();
    let request = "GET /missing HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n";
    client.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();

    // Then the monitor reconstructs both wire streams
    let mut received = String::new();
    let mut sent = String::new();
    while sent.len() < response.len() {
        let row = monitor.next().unwrap();
        assert_eq!(row["schema"], "conductor-traffic/1");
        assert_eq!(row["protocol"], "tcp");
        assert_eq!(row["connection"], 1);
        match row["direction"].as_str().unwrap() {
            "request" => received.push_str(row["text"].as_str().unwrap()),
            "response" => sent.push_str(row["text"].as_str().unwrap()),
            direction => panic!("unexpected direction {direction}"),
        }
    }
    assert_eq!(received, request);
    assert_eq!(sent, response);
    assert!(response.starts_with("HTTP/1.1 404"));
    let pid = server.0.id().to_string();
    let check = |verb| {
        let out = Command::new(binary)
            .args([verb, "--pid", &pid])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };

    // When the mapper is inspected and stopped
    assert_eq!(check("status")["instances"][0]["pid"], server.0.id());
    assert_eq!(check("stop")["stopped"][0], server.0.id());

    // Then it exits normally and releases its listener
    assert!(server.0.wait().unwrap().success());
    assert!(TcpStream::connect(address).is_err());
    assert_eq!(check("status")["active"], false);
    assert!(!traffic.exists());
}
