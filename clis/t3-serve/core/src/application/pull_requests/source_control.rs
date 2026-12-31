//! What the executor's machine is signed in to and how a person signs it in (the CLI's own device flow: t3 serve sees the one-time code
//! and the address, never a token), looking a repository up and publishing one.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Op};
use crate::application::pull_requests::hosted::failure;
use serde_json::{Value, json};
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

const PROVIDERS: [(&str, &str, &str); 2] = [("github", "GitHub CLI", "gh"), ("gitlab", "GitLab CLI", "glab")];

/// How long one `signInWait` holds the socket before it says the sign-in is still open.
const SIGN_IN_PATIENCE_MS: u64 = 60_000;

fn some(v: &str) -> Value {
    json!({"_tag": "Some", "value": v})
}

fn none() -> Value {
    json!({"_tag": "None"})
}

pub(crate) fn repository_error(provider: &str, operation: &str, e: &AgentError) -> QueryFailure {
    let detail = e.message();
    QueryFailure::Error(json!({"_tag": "SourceControlRepositoryError", "provider": provider, "operation": operation, "detail": if detail.is_empty() { "the executor refused without saying why".to_string() } else { detail }}))
}

/// The providers T3's registry holds; a provider outside it is refused before any host is asked.
const REGISTERED: [&str; 7] = ["github", "cursor-origin", "gitlab", "gitcafe", "forgejo", "bitbucket", "azure-devops"];

/// What T3 answers for a provider its registry does not hold: a fixed detail and the registry's own words as the cause.
pub(crate) fn unregistered(provider: &str, operation: &str, step: &str) -> Option<QueryFailure> {
    (!REGISTERED.contains(&provider)).then(|| {
        QueryFailure::Error(json!({
            "_tag": "SourceControlRepositoryError", "provider": provider, "operation": operation, "detail": "The source control operation could not be completed.",
            "cause": {"name": "SourceControlProviderError", "message": format!("Source control provider {provider} failed in {step}: No {provider} source control provider is registered.")},
        }))
    })
}

fn sign_in_error(provider: &str, host: &str, reason: &str, detail: &str) -> QueryFailure {
    QueryFailure::Error(json!({"_tag": "SourceControlSignInError", "provider": provider, "host": host, "reason": reason, "detail": detail}))
}

fn flow_key(provider: &str, host: &str) -> String {
    format!("sourceControl.flow:{provider}:{host}")
}

/// `owner/name` of a clone address (`https://host/owner/name.git`, `git@host:owner/name.git`) and the host it is on.
pub(crate) fn repository_of(remote: &str) -> Option<(String, String)> {
    let rest = remote.strip_prefix("https://").or_else(|| remote.strip_prefix("http://")).or_else(|| remote.strip_prefix("ssh://git@")).or_else(|| remote.strip_prefix("git@"))?;
    let (host, path) = rest.split_once(['/', ':'])?;
    let path = path.trim_matches('/').trim_end_matches(".git");
    (!host.is_empty() && path.contains('/')).then(|| (host.to_string(), path.to_string()))
}

pub(crate) fn host_of(provider: &str) -> String {
    if provider == "gitlab" { "gitlab.com" } else { "github.com" }.to_string()
}

/// `server.discoverSourceControl`: git and each provider's CLI on the executor's machine, and who it is signed in as.
pub struct DiscoverSourceControl;

impl Message for DiscoverSourceControl {
    type Output = Value;
    type Error = Infallible;
}

impl Handler<DiscoverSourceControl> for Core {
    fn handle(&mut self, DiscoverSourceControl: DiscoverSourceControl) -> Result<Value, Infallible> {
        let git = json!({"kind": "git", "implemented": true, "label": "Git", "executable": "git", "status": "available", "version": none(), "installHint": "Install git on the machine that runs the executor.", "detail": none()});
        let providers: Vec<Value> = PROVIDERS
            .iter()
            .map(|(kind, label, executable)| {
                let answer = self.hosted("sourceControl.discover", "", json!({"provider": kind}));
                let (status, auth) = match &answer {
                    Ok(answer) => {
                        let p = &answer["providers"][0];
                        let signed_in = p["signed_in"].as_bool().unwrap_or(false);
                        let host = p["host"].as_str().unwrap_or_default();
                        let account = p["account"].as_str();
                        let accounts = match (signed_in, account) {
                            (true, Some(account)) => json!([{"host": host, "account": account, "active": true, "authenticated": true}]),
                            _ => json!([]),
                        };
                        ("available", json!({"status": if signed_in { "authenticated" } else { "unauthenticated" }, "account": account.map_or_else(none, some), "host": if host.is_empty() { none() } else { some(host) }, "detail": none(), "accounts": accounts}))
                    }
                    Err(AgentError::Refused { code, message }) if code == "CLI_NOT_INSTALLED" => ("missing", json!({"status": "unknown", "account": none(), "host": none(), "detail": some(message)})),
                    Err(e) => ("available", json!({"status": "unknown", "account": none(), "host": none(), "detail": some(&e.message())})),
                };
                json!({"kind": kind, "label": label, "executable": executable, "status": status, "version": none(), "installHint": format!("Install the {label} ({executable}) on the machine that runs the executor and sign in."), "detail": none(), "auth": auth, "appSignIn": false})
            })
            .collect();
        Ok(json!({"versionControlSystems": [git], "sourceControlProviders": providers}))
    }
}

/// `sourceControl.lookupRepository`
pub struct LookUpRepository<'a>(pub &'a Value);

impl Message for LookUpRepository<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<LookUpRepository<'_>> for Core {
    fn handle(&mut self, LookUpRepository(payload): LookUpRepository<'_>) -> Result<Value, QueryFailure> {
        let (provider, repository) = (field(payload, "provider")?, field(payload, "repository")?);
        if let Some(refused) = unregistered(provider, "lookupRepository", "getRepositoryCloneUrls") {
            return Err(refused);
        }
        let root = payload["cwd"].as_str().unwrap_or_default();
        let answer = self.hosted("sourceControl.lookupRepository", root, json!({"provider": provider, "repo": repository})).map_err(|e| repository_error(provider, "lookupRepository", &e))?;
        let repo = &answer["repo"];
        Ok(json!({"provider": provider, "nameWithOwner": repo["slug"], "url": repo["url"], "sshUrl": repo["ssh_url"]}))
    }
}

/// `sourceControl.publishRepository`: the project's repository created on the host and pushed.
pub struct PublishRepository<'a>(pub &'a Value);

impl Message for PublishRepository<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<PublishRepository<'_>> for Core {
    fn handle(&mut self, PublishRepository(payload): PublishRepository<'_>) -> Result<Value, QueryFailure> {
        let (cwd, provider, repository) = (field(payload, "cwd")?, field(payload, "provider")?, field(payload, "repository")?);
        if let Some(refused) = unregistered(provider, "publishRepository", "createRepository") {
            return Err(refused);
        }
        let visibility = payload["visibility"].as_str().unwrap_or("private");
        let published = self.hosted("sourceControl.publishRepository", cwd, json!({"provider": provider, "repo": repository, "visibility": visibility})).map_err(|e| repository_error(provider, "publishRepository", &e))?;
        let branch = self.agent().run(&Op::GitStatus { root: cwd.into() }).ok().and_then(|s| s["branch"].as_str().map(str::to_string)).unwrap_or_else(|| "main".into());
        let url = published["url"].as_str().map_or_else(|| format!("https://{}/{repository}", host_of(provider)), str::to_string);
        Ok(json!({
            "repository": {"provider": provider, "nameWithOwner": repository, "url": url, "sshUrl": format!("git@{}:{repository}.git", host_of(provider))},
            "remoteName": payload["remoteName"].as_str().unwrap_or("origin"), "remoteUrl": url, "branch": branch, "status": "pushed",
        }))
    }
}

/// `sourceControl.appAccess`: whether the signed-in account reaches the repository.
pub struct ReadAppAccess<'a>(pub &'a Value);

impl Message for ReadAppAccess<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadAppAccess<'_>> for Core {
    fn handle(&mut self, ReadAppAccess(payload): ReadAppAccess<'_>) -> Result<Value, QueryFailure> {
        let (provider, repository) = (field(payload, "provider")?, field(payload, "repository")?);
        if !REGISTERED.contains(&provider) {
            return Ok(json!({"status": "signed-out"}));
        }
        let host = payload["host"].as_str().filter(|h| !["github.com", "gitlab.com"].contains(h));
        let mut params = json!({"provider": provider, "repo": repository});
        if let Some(host) = host {
            params["host"] = json!(host);
        }
        let answer = self.hosted("sourceControl.appAccess", "", params).map_err(|e| failure("appAccess", provider, &e))?;
        let status = if answer["status"]["signed_in"] != json!(true) {
            "signed-out"
        } else if answer["repo"].is_object() {
            "covered"
        } else {
            "not-covered"
        };
        Ok(json!({"status": status}))
    }
}

/// `sourceControl.signInStart`: the CLI's web sign-in begun; the code and the address come back, and the flow is remembered for the wait.
pub struct StartSignIn<'a>(pub &'a Value);

impl Message for StartSignIn<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<StartSignIn<'_>> for Core {
    fn handle(&mut self, StartSignIn(payload): StartSignIn<'_>) -> Result<Value, QueryFailure> {
        let (provider, host) = (field(payload, "provider")?, field(payload, "host")?);
        let prompt = self.hosted("sourceControl.signInStart", "", json!({"provider": provider, "host": host})).map_err(|e| sign_in_error(provider, host, if matches!(&e, AgentError::Refused { code, .. } if code == "CLI_NOT_INSTALLED") { "unsupported" } else { "failed" }, &e.message()))?;
        let (Some(flow), Some(code), Some(uri)) = (prompt["flow"].as_str(), prompt["user_code"].as_str(), prompt["verification_uri"].as_str()) else {
            return Err(sign_in_error(provider, host, "failed", "the executor answered a sign-in with no code or address"));
        };
        self.remember(&flow_key(provider, host), &json!(flow));
        Ok(json!({"userCode": code, "verificationUri": uri, "expiresAt": self.now_ms() + 15 * 60_000}))
    }
}

/// `sourceControl.signInWait`: holds the call for a while; a sign-in still open after it is told so.
pub struct AwaitSignIn<'a>(pub &'a Value);

impl Message for AwaitSignIn<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<AwaitSignIn<'_>> for Core {
    fn handle(&mut self, AwaitSignIn(payload): AwaitSignIn<'_>) -> Result<Value, QueryFailure> {
        let (provider, host) = (field(payload, "provider")?, field(payload, "host")?);
        let Some(flow) = self.recall(&flow_key(provider, host)).and_then(|f| f.as_str().map(str::to_string)) else {
            return Err(sign_in_error(provider, host, "not-started", "no sign-in was started for this host"));
        };
        let waited = self.hosted("sourceControl.signInWait", "", json!({"provider": provider, "flow": flow, "timeout_ms": SIGN_IN_PATIENCE_MS})).map_err(|e| sign_in_error(provider, host, "failed", &e.message()))?;
        match waited["state"].as_str() {
            Some("signed_in") => {
                self.remember(&flow_key(provider, host), &Value::Null);
                match waited["account"].as_str() {
                    Some(account) => Ok(json!({"account": account})),
                    None => Err(sign_in_error(provider, host, "failed", "the CLI signed in but named no account")),
                }
            }
            Some("failed") => {
                self.remember(&flow_key(provider, host), &Value::Null);
                Err(sign_in_error(provider, host, "failed", waited["message"].as_str().unwrap_or("the sign-in failed")))
            }
            _ => Err(sign_in_error(provider, host, "expired", "the sign-in is still waiting for approval; ask to wait again or start a new one")),
        }
    }
}

/// `sourceControl.signInCancel`
pub struct CancelSignIn<'a>(pub &'a Value);

impl Message for CancelSignIn<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<CancelSignIn<'_>> for Core {
    fn handle(&mut self, CancelSignIn(payload): CancelSignIn<'_>) -> Result<(), QueryFailure> {
        let (provider, host) = (field(payload, "provider")?, field(payload, "host")?);
        let Some(flow) = self.recall(&flow_key(provider, host)).and_then(|f| f.as_str().map(str::to_string)) else {
            return Err(sign_in_error(provider, host, "not-started", "no sign-in was started for this host"));
        };
        self.hosted("sourceControl.signInCancel", "", json!({"provider": provider, "flow": flow})).map_err(|e| sign_in_error(provider, host, "failed", &e.message()))?;
        self.remember(&flow_key(provider, host), &Value::Null);
        Ok(())
    }
}

impl Core {
    pub(crate) fn hosted(&self, method: &'static str, root: &str, params: Value) -> Result<Value, AgentError> {
        self.agent().run(&Op::Hosted { method, root: root.into(), params })
    }

    pub(crate) fn remember(&self, key: &str, value: &Value) {
        if let Err(e) = self.0.meta.set(key, &value.to_string()) {
            self.log("sourcecontrol.remember.failed", &[("key", key.to_string()), ("error", e.0)]);
        }
    }

    pub(crate) fn recall(&self, key: &str) -> Option<Value> {
        self.0.meta.get(key).ok().flatten().and_then(|t| serde_json::from_str(&t).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_clone_addresses_of_each_shape_when_read_then_the_host_and_repository_come_out_and_a_bare_word_is_none() {
        for (address, expected) in [
            ("https://github.com/octo/hello.git", Some(("github.com", "octo/hello"))),
            ("git@gitlab.example.com:grp/sub/proj.git", Some(("gitlab.example.com", "grp/sub/proj"))),
            ("ssh://git@github.com/octo/hello", Some(("github.com", "octo/hello"))),
            ("hello", None),
            ("https://github.com/", None),
        ] {
            assert_eq!(repository_of(address), expected.map(|(h, r)| (h.to_string(), r.to_string())), "{address}");
        }
    }
}
