//! The contract of the adapters: recorded answers of the three command lines and a pinned copy of the catalogue, behind the real adapters.
use model_sources::{look_up, CommandLines, KeptFile, LookedUp, ModelsDev, Shell};
use rca_ladder::subscription::{subscriptions, Subscriptions};
use rca_ladder::table::{ModelTable, Passed, JOB_TYPES};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const NOW: i64 = 1_798_764_000_000;
const HOUR: i64 = 60 * 60 * 1000;

/// The programs of one directory, before those of the machine.
struct Programs(String);

impl Shell for Programs {
    fn output(&self, program: &str, args: &[&str], input: &str) -> Result<String, String> {
        let mut command = Command::new(program);
        let mut child = command.args(args).env("PATH", &self.0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

struct World {
    dir: tempfile::TempDir,
    url: String,
    asked: Arc<AtomicUsize>,
    held: Subscriptions,
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

impl World {
    /// The catalogue on a local port and the three command lines as scripts that print what the real ones answered.
    fn new() -> Self {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api.json", server.server_addr());
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                count.fetch_add(1, Ordering::SeqCst);
                request.respond(tiny_http::Response::from_data(std::fs::read(fixture("catalogue.json")).unwrap())).unwrap();
            }
        });
        let world = World { dir: tempfile::tempdir().unwrap(), url, asked, held: subscriptions() };
        world.answers("opencode", &format!("[ \"$*\" = models ] && cat '{}'", fixture("opencode-models.txt").display()));
        world.answers("codex", &format!("[ \"$*\" = 'debug models' ] && cat '{}'", fixture("codex-models.json").display()));
        world.answers("claude", &format!("grep -q initialize && cat '{}'", fixture("claude-initialize.jsonl").display()));
        world
    }

    fn answers(&self, program: &str, script: &str) {
        let path = self.dir.path().join(program);
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn look_up(&self, now: i64, refresh: bool) -> LookedUp {
        let path = format!("{}:/usr/bin:/bin", self.dir.path().display());
        let kept = KeptFile::new(self.dir.path().join("kept/models.json"));
        look_up(&self.held.subscriptions, &ModelsDev::at(&self.url), &CommandLines(Programs(path)), &kept, now, refresh)
    }

    fn catalogue_reads(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

fn why(looked_up: &LookedUp, source: &str) -> Option<String> {
    looked_up.misses.iter().find(|m| m.source == source).map(|m| m.why.clone())
}

#[test]
fn given_every_source_answers_when_the_models_are_looked_up_then_the_table_holds_only_what_the_logins_offer_with_facts_and_prices() {
    // Given the three command lines and the catalogue
    let world = World::new();

    // When the models are looked up
    let found = world.look_up(NOW, false);
    assert_eq!(found.misses, []);
    let table = ModelTable::build(&world.held, &found.answer.offers, &found.answer.catalogue, &Passed::new());
    let row = |model: &str| table.rows.iter().find(|r| r.model == model);

    // Then a model the catalogue lists and the login does not offer is not in the table
    assert!(found.answer.catalogue.contains_key("opencode-go/glm-5.2"));
    assert!(row("opencode-go/glm-5.2").is_none());
    assert!(row("openai/codex-auto-review").is_none(), "codex hides it");

    // And an offered one carries its facts
    let glm = row("opencode-go/glm-5.4").unwrap().facts.clone().unwrap();
    assert_eq!((glm.image, glm.tools, glm.context), (true, true, 1_000_000));

    // And a plan that lists its models at zero shows what the maker asks for them
    let k3 = row("kimi-code-plan-global/k3").unwrap().facts.clone().unwrap().price.unwrap();
    assert_eq!((k3.input, k3.output, k3.cache_read), (3.0, 15.0, Some(0.3)));

    // And every subscription offers something a ladder may pick
    for s in &world.held.subscriptions {
        assert!(table.rows.iter().any(|r| r.subscription == s.name && r.automatic && r.facts.is_some()), "{}", s.name);
    }
    assert_eq!(table.ladders(&world.held).ladders.len(), JOB_TYPES.len());
}

#[test]
fn given_an_answer_of_today_when_the_models_are_looked_up_again_then_no_source_is_asked_until_the_day_is_over_or_a_refresh() {
    // Given one lookup
    let world = World::new();
    let first = world.look_up(NOW, false);

    // When it is repeated within the day
    // Then the kept answer is given
    assert_eq!(world.look_up(NOW + 23 * HOUR, false), first);
    assert_eq!(world.catalogue_reads(), 1);

    // And a refresh, or the next day, asks again
    world.look_up(NOW + HOUR, true);
    world.look_up(NOW + 26 * HOUR, false);
    assert_eq!(world.catalogue_reads(), 3);
}

#[test]
fn given_a_source_that_stops_answering_when_the_models_are_looked_up_then_its_last_answer_stands_and_it_is_asked_again_in_an_hour() {
    // Given a lookup that worked
    let mut world = World::new();
    let before = world.look_up(NOW, false).answer;

    // When the codex login is gone, claude lists nothing and the catalogue is down a day later
    world.answers("codex", "echo 'not logged in' >&2; exit 1");
    world.answers("claude", "cat > /dev/null");
    let working = std::mem::replace(&mut world.url, "http://127.0.0.1:9/api.json".into());
    let after = world.look_up(NOW + 25 * HOUR, false);

    // Then their last answers stand, and each says why it is missing
    assert_eq!((&after.answer.offers, &after.answer.catalogue), (&before.offers, &before.catalogue));
    assert!(why(&after, "codex").unwrap().contains("not logged in"));
    assert!(why(&after, "claude-max").unwrap().contains("listed no model"));
    assert!(why(&after, "catalogue").is_some());

    // And nobody asks for the rest of the hour, then everyone does
    world.url = working;
    assert_eq!(world.look_up(NOW + 25 * HOUR + HOUR / 2, false).misses, []);
    assert_eq!(world.catalogue_reads(), 1);
    world.look_up(NOW + 26 * HOUR, false);
    assert_eq!(world.catalogue_reads(), 2);
}
