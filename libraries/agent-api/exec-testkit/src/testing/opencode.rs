//! A real `opencode serve` on a free loopback port, for the rca service's `POST /runs` to talk to (`OPENCODE_SERVER_URL`): it finds `opencode`
//! on the `PATH`, gets the provider key through its own environment only (never argv or a file) and a home of its own, and is stopped when dropped.
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const BIND_ATTEMPTS: usize = 5;
const START_WAIT: Duration = Duration::from_secs(90);

pub struct OpencodeServer {
    child: Child,
    addr: SocketAddr,
    home: tempfile::TempDir,
}

/// The `serve` command: loopback only, the key and the config as environment variables of the child.
fn command(program: &Path, key: &str, config: &Path, inline: Option<&str>, home: &Path, port: u16) -> Command {
    let mut command = Command::new(program);
    command
        .args(["serve", "--hostname", "127.0.0.1", "--port", &port.to_string()])
        .env("HOME", home)
        .env("OPENCODE_API_KEY", key)
        .env("OPENCODE_CONFIG", config)
        .env("npm_config_cache", std::env::temp_dir().join("exec-testkit-opencode-npm-cache"))
        .current_dir(home)
        .env("PWD", home)
        .stdin(Stdio::null());
    if program == Path::new("opencode") {
        command.env("XDG_CONFIG_HOME", config_home());
    }
    if let Some(inline) = inline {
        command.env("OPENCODE_CONFIG_CONTENT", inline);
    }
    command
}

/// The inline config that sends the `opencode-go` provider (the first rung of the ladders) to `base_url`, with a key that is no secret.
fn scripted_config(base_url: &str) -> String {
    serde_json::json!({"provider": {"opencode-go": {"options": {"baseURL": base_url, "apiKey": SCRIPTED_KEY}}}}).to_string()
}

/// The environment that points any opencode (`opencode run` included) at the `FakeModel` of `base_url`, with the machine's seeded `config_home`.
pub fn scripted_env(base_url: &str) -> [(&'static str, String); 3] {
    [
        ("OPENCODE_API_KEY", SCRIPTED_KEY.to_string()),
        ("OPENCODE_CONFIG_CONTENT", scripted_config(base_url)),
        ("XDG_CONFIG_HOME", config_home().display().to_string()),
    ]
}

const SCRIPTED_KEY: &str = "scripted-not-a-secret";

const SEED_WAIT: Duration = Duration::from_secs(300);

/// The `XDG_CONFIG_HOME` every opencode of the `PATH` shares on this machine, one per opencode version, seeded once with the plugin
/// dependencies: with an empty one, opencode installs them in its own process before it answers, and grows to gigabytes doing it.
pub fn config_home() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let out = Command::new("opencode").arg("--version").output().unwrap_or_else(|e| panic!("opencode --version: {e}"));
        let version: String = String::from_utf8_lossy(&out.stdout).trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).collect();
        let root = std::env::temp_dir().join(format!("exec-testkit-opencode-{version}"));
        let config = root.join("config");
        seed(&root, &config);
        config
    })
}

fn seeded(config: &Path) -> bool {
    config.join(".seeded").is_file()
}

/// Seeds `config` under a lock file other test processes wait on; a lock older than the seed may take is left by a killed seeder.
fn seed(root: &Path, config: &Path) {
    std::fs::create_dir_all(config).expect("the shared opencode config directory");
    let lock = root.join("seed.lock");
    let deadline = Instant::now() + SEED_WAIT * 2;
    while !seeded(config) {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(_) => {
                let outcome = std::panic::catch_unwind(|| install(config));
                let _ = std::fs::remove_file(&lock);
                if let Err(panic) = outcome {
                    std::panic::resume_unwind(panic);
                }
            }
            Err(_) => {
                let age = std::fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
                if age.is_some_and(|age| age > SEED_WAIT) {
                    let _ = std::fs::remove_file(&lock);
                }
                assert!(Instant::now() < deadline, "{} was not seeded within {:?}", config.display(), SEED_WAIT * 2);
                waits::pace("another seeder holds the lock", Duration::from_millis(200));
            }
        }
    }
}

/// One `opencode run` against a `FakeModel` with `config` as its `XDG_CONFIG_HOME`: whatever it installs there is in once it has answered.
fn install(config: &Path) {
    let model = crate::testing::model::FakeModel::start();
    let home = tempfile::Builder::new().prefix("opencode-seed-").tempdir().expect("a home for the seeding opencode");
    let log = std::fs::File::create(home.path().join("opencode.log")).expect("a log file");
    let mut child = Command::new("opencode")
        .args(["run", "--print-logs", "--log-level", "DEBUG", "-m", "opencode-go/deepseek-v4.1-flash", "seed"])
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", config)
        .env("OPENCODE_API_KEY", SCRIPTED_KEY)
        .env("OPENCODE_CONFIG_CONTENT", scripted_config(&model.base_url()))
        .env("npm_config_cache", std::env::temp_dir().join("exec-testkit-opencode-npm-cache"))
        .current_dir(home.path())
        // opencode resolves its project directory from PWD, which `current_dir` leaves at the repository: its `.opencode` plugins would install over the network
        .env("PWD", home.path())
        .stdin(Stdio::null())
        .stdout(log.try_clone().expect("a log handle"))
        .stderr(log)
        .spawn()
        .unwrap_or_else(|e| panic!("opencode starts: {e}"));
    if waits::wait_until("seeding opencode ends", SEED_WAIT, || child.try_wait().ok().flatten()).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        panic!("seeding opencode did not end within {SEED_WAIT:?}:\n{}", std::fs::read_to_string(home.path().join("opencode.log")).unwrap_or_default());
    }
    std::fs::write(config.join(".seeded"), "").expect("the seed marker");
}

impl OpencodeServer {
    /// Starts the `opencode` of the `PATH`; returns once the server answers `GET /app`.
    pub fn start(key: &str, config: &Path) -> OpencodeServer {
        OpencodeServer::start_program(Path::new("opencode"), key, config)
    }

    /// `start` with the program named, so a test starts a stand-in.
    pub fn start_program(program: &Path, key: &str, config: &Path) -> OpencodeServer {
        OpencodeServer::start_with(program, key, config, None)
    }

    /// The `opencode` of the `PATH` with its `opencode-go` provider pointed at the `FakeModel` of `base_url`: no key and no network.
    pub fn start_scripted(base_url: &str, config: &Path) -> OpencodeServer {
        OpencodeServer::start_with(Path::new("opencode"), SCRIPTED_KEY, config, Some(&scripted_config(base_url)))
    }

    fn start_with(program: &Path, key: &str, config: &Path, inline: Option<&str>) -> OpencodeServer {
        for _ in 0..BIND_ATTEMPTS {
            match OpencodeServer::try_start(program, key, config, inline) {
                Ok(server) => return server,
                Err(log) if log.contains("EADDRINUSE") || log.contains("in use") => continue,
                Err(log) => panic!("{log}"),
            }
        }
        panic!("opencode serve could not bind a free port in {BIND_ATTEMPTS} attempts")
    }

    fn try_start(program: &Path, key: &str, config: &Path, inline: Option<&str>) -> Result<OpencodeServer, String> {
        let port = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a free port").port();
        let home = tempfile::Builder::new().prefix("opencode-home-").tempdir().expect("a home for opencode");
        let log = std::fs::File::create(home.path().join("opencode.log")).expect("a log file");
        let child = command(program, key, config, inline, home.path(), port).stdout(log.try_clone().expect("a log handle")).stderr(log).spawn().unwrap_or_else(|e| panic!("{} starts: {e}", program.display()));
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let mut server = OpencodeServer { child, addr, home };
        let answered = waits::wait_until("opencode serve answers", START_WAIT, || {
            if let Ok(Some(status)) = server.child.try_wait() {
                return Some(Err(format!("opencode serve ended with {status} before it answered:\n{}", server.logs())));
            }
            // any status counts: the server may sit behind a password
            crate::testing::service::http(addr, "GET", "/app", &[], "").is_ok().then_some(Ok(()))
        });
        match answered {
            Ok(Ok(())) => Ok(server),
            Ok(Err(ended)) => Err(ended),
            Err(_) => Err(format!("opencode serve did not answer within {START_WAIT:?}:\n{}", server.logs())),
        }
    }

    /// `http://127.0.0.1:<port>`, the value of the service's `OPENCODE_SERVER_URL`.
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn logs(&self) -> String {
        std::fs::read_to_string(self.home.path().join("opencode.log")).unwrap_or_default()
    }
}

impl Drop for OpencodeServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn given_a_key_and_a_config_when_started_with_a_stand_in_then_it_serves_app_on_loopback_and_the_key_is_only_in_the_childs_environment() {
        // Given a stand-in `opencode` that records its argv and environment, then serves on the port it was given
        let dir = tempfile::tempdir().unwrap();
        let stand_in = dir.path().join("opencode");
        let devserver = crate::testing::devserver::binary();
        std::fs::write(&stand_in, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{0}/argv'\nenv > '{0}/env'\nPORT=\"$5\" exec '{1}'\n", dir.path().display(), devserver.display())).unwrap();
        std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = dir.path().join("server-config.json");
        // When it is started with a key and a config
        let server = OpencodeServer::start_program(&stand_in, "sk-test-not-a-secret", &config);
        // Then it answers on a loopback URL
        assert!(server.url().starts_with("http://127.0.0.1:"), "{}", server.url());
        // And the argv names the loopback host and the port, and not the key
        let argv = std::fs::read_to_string(dir.path().join("argv")).unwrap();
        assert!(argv.starts_with("serve\n--hostname\n127.0.0.1\n--port\n"), "{argv}");
        assert!(argv.trim_end().ends_with(&server.url().rsplit(':').next().unwrap().to_string()), "{argv}");
        assert!(!argv.contains("sk-test-not-a-secret"));
        // And the child's environment holds the key and the config
        let env = std::fs::read_to_string(dir.path().join("env")).unwrap();
        assert!(env.lines().any(|l| l == "OPENCODE_API_KEY=sk-test-not-a-secret"), "{env}");
        assert!(env.lines().any(|l| l == format!("OPENCODE_CONFIG={}", config.display())), "{env}");
        // And no file the server keeps holds the key
        assert!(!server.logs().contains("sk-test-not-a-secret"));
    }
}
