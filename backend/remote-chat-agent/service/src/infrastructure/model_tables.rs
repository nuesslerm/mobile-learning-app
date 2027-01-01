//! `ModelTables` from the sources: each subscription is asked through its own command line where its login is, the catalogue is models.dev.
use model_sources::{look_up, CommandLines, KeptFile, LookedUp, Prices, Shell};
use rca_ladder::entry::{entry_results, passed};
use rca_ladder::subscription::{subscriptions, Subscriptions};
use rca_ladder::table::ModelTable;
use rca_service_core::application::ports::models::{Freshness, Miss, Models, ModelTables};
use rca_service_core::application::ports::ActivityClock;
use rca_service_log as log;
use remote_chat_agent_core::application::ports::Commands;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;
use tokio::runtime::Handle;

const WITHIN: Duration = Duration::from_secs(60);
/// A program with its input given as the first word; what it says on standard error is its answer only when it fails.
const WITH_INPUT: &str = r#"input=$1; shift; said=$(mktemp); printf %s "$input" | "$@" 2>"$said"; code=$?; [ $code = 0 ] || tail -n 1 "$said"; rm -f "$said"; exit $code"#;

/// The command lines of the one-shot runs: the service's own machine, or the executor that answers its asks.
struct Logins {
    commands: Arc<dyn Commands>,
    runtime: Handle,
}

impl Shell for Logins {
    fn output(&self, program: &str, args: &[&str], input: &str) -> Result<String, String> {
        let words = [&["-c", WITH_INPUT, "sh", input, program], args].concat();
        self.runtime.block_on(self.commands.run("sh", &words, None, Some(WITHIN))).map(|out| out.stdout).map_err(|e| format!("{program}: {}", last_line(&e.message)))
    }
}

/// What a failed command says last; the lines before it repeat the command.
fn last_line(message: &str) -> &str {
    message.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or("no reason given")
}

pub struct LookedUpModels {
    held: Subscriptions,
    prices: Box<dyn Prices + Send + Sync>,
    logins: CommandLines<Logins>,
    kept: KeptFile,
    clock: Arc<dyn ActivityClock>,
    known: RwLock<Option<Arc<Models>>>,
    /// Held while the sources are asked, so that runs that start together ask once.
    asking: Mutex<()>,
}

impl LookedUpModels {
    /// `kept` is the file the last answer stays in; the calls come from blocking threads and wait on `runtime`.
    pub fn new(prices: Box<dyn Prices + Send + Sync>, commands: Arc<dyn Commands>, runtime: Handle, kept: PathBuf, clock: Arc<dyn ActivityClock>) -> Self {
        let logins = CommandLines(Logins { commands, runtime });
        LookedUpModels { held: subscriptions(), prices, logins, kept: KeptFile::new(kept), clock, known: RwLock::default(), asking: Mutex::default() }
    }

    /// What is known, unless no subscription had a model to offer: then the logins were out of reach, as before the executor connects.
    fn known(&self) -> Option<Arc<Models>> {
        self.known.read().unwrap_or_else(PoisonError::into_inner).clone().filter(|m| !m.rows.is_empty())
    }

    fn ask(&self, refresh: bool) -> Arc<Models> {
        let LookedUp { answer, misses } = look_up(&self.held.subscriptions, self.prices.as_ref(), &self.logins, &self.kept, self.clock.now_ms() as i64, refresh);
        for miss in &misses {
            log::warn!("models.source_missed", source = miss.source, why = miss.why);
        }
        let table = ModelTable::build(&self.held, &answer.offers, &answer.catalogue, &passed(&entry_results()));
        let models = Arc::new(Models {
            asked_at: answer.asked_at,
            ladder_file: table.ladders(&self.held),
            rows: table.rows,
            misses: misses.into_iter().map(|m| Miss { source: m.source, why: m.why }).collect(),
        });
        *self.known.write().unwrap_or_else(PoisonError::into_inner) = Some(models.clone());
        models
    }
}

impl ModelTables for LookedUpModels {
    fn models(&self, freshness: Freshness) -> Arc<Models> {
        if let Some(known) = self.known().filter(|_| freshness == Freshness::Known) {
            return known;
        }
        let _one_at_a_time = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        // another run may have asked while this one waited
        if let Some(known) = self.known().filter(|_| freshness == Freshness::Known) {
            return known;
        }
        let models = self.ask(freshness == Freshness::Now);
        if models.rows.is_empty() && freshness != Freshness::Now { self.ask(true) } else { models }
    }
}
