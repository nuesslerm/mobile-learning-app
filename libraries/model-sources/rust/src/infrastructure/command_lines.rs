//! Each subscription's own command line, asked for its models. None of these runs a model.
use crate::application::ports::Listing;
use rca_ladder::subscription::{Route, Subscription};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The first message a program sends `claude`; the answer lists the models of the login.
const INITIALIZE: &str = "{\"type\":\"control_request\",\"request_id\":\"models\",\"request\":{\"subtype\":\"initialize\"}}\n";
/// No settings, so no hook of the folder or the person runs.
const CLAUDE: [&str; 9] = ["-p", "--setting-sources", "", "--no-session-persistence", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"];

type Models = Result<BTreeSet<String>, String>;

/// Runs a program where the logins are, with `input` on its standard input, and answers its standard output or why there is none.
pub trait Shell: Sync {
    fn output(&self, program: &str, args: &[&str], input: &str) -> Result<String, String>;
}

pub struct CommandLines<S>(pub S);

impl<S: Shell> CommandLines<S> {
    fn opencode(&self) -> Result<String, String> {
        self.0.output("opencode", &["models"], "")
    }

    fn claude(&self) -> Models {
        named("claude", claude_models(&self.0.output("claude", &CLAUDE, INITIALIZE)?))
    }

    fn codex(&self) -> Models {
        named("codex", codex_models(&self.0.output("codex", &["debug", "models"], "")?))
    }
}

/// An empty list means a login that is gone or an output that changed, never a subscription without models.
fn named(source: &str, models: BTreeSet<String>) -> Models {
    if models.is_empty() {
        return Err(format!("{source}: listed no model"));
    }
    Ok(models)
}

fn of_provider(listed: &str, provider: &str) -> BTreeSet<String> {
    listed.lines().filter_map(|line| line.trim().strip_prefix(provider)?.strip_prefix('/')).map(str::to_string).collect()
}

fn claude_models(stream: &str) -> BTreeSet<String> {
    stream
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|message| message.pointer("/response/response/models")?.as_array().cloned())
        .flatten()
        .filter_map(|m| m["resolvedModel"].as_str().map(str::to_string))
        .collect()
}

fn codex_models(answer: &str) -> BTreeSet<String> {
    let listed = serde_json::from_str::<Value>(answer).unwrap_or_default();
    let models = listed["models"].as_array().into_iter().flatten();
    models.filter(|m| m["visibility"] == "list").filter_map(|m| m["slug"].as_str().map(str::to_string)).collect()
}

impl<S: Shell> Listing for CommandLines<S> {
    fn offers(&self, held: &[Subscription]) -> BTreeMap<String, Models> {
        let uses = |route: Route| held.iter().any(|s| s.route == route);
        let (opencode, claude, codex) = std::thread::scope(|scope| {
            let opencode = scope.spawn(|| uses(Route::Opencode).then(|| self.opencode()));
            let claude = scope.spawn(|| uses(Route::Claude).then(|| self.claude()));
            let codex = scope.spawn(|| uses(Route::Codex).then(|| self.codex()));
            (opencode.join().expect("asks opencode"), claude.join().expect("asks claude"), codex.join().expect("asks codex"))
        });
        let answer = |s: &Subscription| match s.route {
            Route::Opencode => opencode.clone().map(|listed| named(&s.provider, of_provider(&listed?, &s.provider))),
            Route::Claude => claude.clone(),
            Route::Codex => codex.clone(),
        };
        held.iter().filter_map(|s| Some((s.name.clone(), answer(s)?))).collect()
    }
}
