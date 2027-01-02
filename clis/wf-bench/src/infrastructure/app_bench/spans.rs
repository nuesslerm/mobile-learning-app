//! The app's spans of one journey: the receiver of `wf --performance`, running on loopback while the journey does.
use ci_database::ci_db::Connection;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus, Stdio};

type Res<T> = Result<T, String>;

/// The app's spans of a journey, kept beside its recordings.
pub(super) struct Spans {
    receiver: Receiver,
    database: PathBuf,
}

impl Spans {
    pub(super) fn start(evidence: &Path, port: &str) -> Res<Self> {
        let port = port.parse().map_err(|_| format!("frames: --spans wants the port the app sends its spans to, got '{port}'"))?;
        let database = evidence.join("spans.sqlite");
        Ok(Self { receiver: Receiver::start(&database, port)?, database })
    }

    /// How many spans came; none means the app was built without the receiver's address.
    pub(super) fn finish(self) -> Res<Value> {
        let endpoint = self.receiver.endpoint.clone();
        self.receiver.stop()?;
        // raw-sql: the receiver's own database, which no store port covers
        let rows = Connection::open_read_only(&self.database)?.query("SELECT COUNT(*) AS spans FROM spans")?;
        let count = rows.first().and_then(|row| row["spans"].as_i64()).unwrap_or_default();
        let mut kept = json!({ "database": self.database, "count": count });
        if count == 0 {
            kept["next"] = json!(format!("build the app with EXPO_PUBLIC_TRACE_LOOPBACK_URL={endpoint} (10.0.2.2 for 127.0.0.1 on an Android emulator)"));
        }
        Ok(kept)
    }
}

/// The span receiver on loopback, running until `stop` or until it is dropped.
struct Receiver {
    child: Child,
    endpoint: String,
}

impl Receiver {
    /// Starts it with its spans in `database`; it ends at once when `port` is taken.
    fn start(database: &Path, port: u16) -> Res<Self> {
        let mut command = wf_kit::performance::runner();
        command.args(["--serve", "--port", &port.to_string(), "--db"]).arg(database).stdin(Stdio::null()).stdout(Stdio::piped());
        let mut child = waits::spawn(&mut command).map_err(|e| format!("cannot start the span receiver: {e}"))?;
        let mut line = String::new();
        let read = child.stdout.take().map(|out| BufReader::new(out).read_line(&mut line));
        let endpoint = serde_json::from_str::<Value>(&line).ok().and_then(|said| said["endpoint"].as_str().map(str::to_string));
        let mut receiver = Self { child, endpoint: endpoint.clone().unwrap_or_default() };
        if endpoint.is_none() {
            return Err(format!("the span receiver did not start on port {port}: {:?}, {:?}", receiver.end(), read));
        }
        Ok(receiver)
    }

    /// Ends it once it has stored what it took in.
    fn stop(mut self) -> Res<()> {
        let status = self.end()?;
        if status.success() { Ok(()) } else { Err(format!("the span receiver ended with {status}")) }
    }

    fn end(&mut self) -> Res<ExitStatus> {
        // a receiver that already ended has no process to signal; its status is still there to read
        let _ = nix::sys::signal::kill(nix::unistd::Pid::from_raw(self.child.id() as i32), nix::sys::signal::Signal::SIGTERM);
        self.child.wait().map_err(|e| format!("the span receiver: {e}"))
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.end();
        }
    }
}
