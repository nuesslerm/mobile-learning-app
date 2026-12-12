use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_t3-serve");

struct Server {
    child: Child,
    addr: SocketAddr,
}

impl Server {
    fn start(state: &Path) -> Server {
        let mut child = Command::new(BIN)
            .args([
                "t3",
                "serve",
                "--bind",
                "127.0.0.1",
                "--port",
                "0",
                "--state-dir",
            ])
            .arg(state)
            .env_remove("T3_RCA_URL")
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let ready: Value = serde_json::from_str(&line).unwrap();
        let addr = ready["address"].as_str().unwrap().parse().unwrap();
        Server { child, addr }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn lifecycle_reports_and_gracefully_stops_only_the_selected_t3_server() {
    // Given two servers started in separate state directories
    let first = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let mut server = Server::start(first.path());
    let other = Server::start(other.path());
    let pid = server.child.id().to_string();
    let check = |verb| {
        let out = Command::new(BIN)
            .args([verb, "--pid", &pid])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };

    // When the selected server is inspected and stopped
    let all = Command::new(BIN).args(["t3", "status"]).output().unwrap();
    assert!(all.status.success());
    let all: Value = serde_json::from_slice(&all.stdout).unwrap();
    let rows = all["instances"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["pid"] == server.child.id()));
    assert!(rows.iter().any(|row| row["pid"] == other.child.id()));
    assert_eq!(check("status")["instances"][0]["pid"], server.child.id());
    assert_eq!(check("stop")["stopped"][0], server.child.id());

    // Then it exits normally, releases its port, and leaves the other server alone
    assert!(server.child.wait().unwrap().success());
    assert!(std::net::TcpStream::connect(server.addr).is_err());
    assert!(std::net::TcpStream::connect(other.addr).is_ok());
    assert_eq!(check("status")["active"], false);
    assert_eq!(check("stop")["stopped"], json!([]));
}
