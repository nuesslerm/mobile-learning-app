use serde_json::Value;
use std::io::{BufRead, BufReader};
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
    let dir = tempfile::tempdir().unwrap();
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
}
