//! One checkout on the phone: its notes, branches, history, changes and pull request.
use crate::application::core::{Core, Refusal};
use crate::application::mobile::workspaces::public_row;
use crate::application::ports::{AgentError, NoteAction, Op};
use crate::domain::state::is_archived;
use serde::Deserialize;
use serde_json::{Value, json};
use t3_contracts::wire;
use use_case::blocking::{Handler, Message};

pub(crate) fn upstream(error: AgentError) -> Refusal {
    Refusal {
        status: 502,
        body: wire::host_error(&error.message()),
    }
}

fn is_oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BranchSwitch {
    checkout: String,
    branch: String,
}

fn branch_error(error: AgentError) -> Refusal {
    match &error {
        AgentError::Refused { code, .. } if code == "CHECKOUT_NOT_FOUND" || code == "NOT_FOUND" => Refusal::bare(404),
        AgentError::Refused { code, .. } if code == "INVALID_ARGS" => Refusal::bare(422),
        AgentError::Refused { code, message } if code == "CHANGED" => Refusal { status: 409, body: wire::host_error(message) },
        _ => upstream(error),
    }
}

pub struct EditCheckoutNote<'a> {
    pub auth: Option<&'a str>,
    pub checkout: &'a str,
    pub action: NoteAction,
}

impl Message for EditCheckoutNote<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<EditCheckoutNote<'_>> for Core {
    fn handle(&mut self, EditCheckoutNote { auth, checkout, action }: EditCheckoutNote<'_>) -> Result<Value, Refusal> {
        if matches!(action, NoteAction::Read { .. }) {
            self.scope_gate("mobile.checkoutNote", auth, "filesystem:read")?;
        } else {
            self.scope_gate("mobile.checkoutNote", auth, "filesystem:write")?;
        }
        if checkout.is_empty() {
            return Err(Refusal::bare(422));
        }
        if let NoteAction::Read { path } | NoteAction::Save { path, .. } = &action {
            if path.contains(['/', '\\', '\0']) || !path.to_ascii_lowercase().ends_with(".md") {
                return Err(Refusal::bare(422));
            }
        }
        if let NoteAction::Save { content, previous, .. } = &action {
            if content.len().max(previous.len()) > 256 * 1024 { return Err(Refusal::bare(413)); }
        }
        self.agent().run(&Op::CheckoutNote { checkout: checkout.into(), action }).map_err(branch_error)
    }
}

pub struct ReadCheckoutPullRequest<'a> {
    pub auth: Option<&'a str>,
    pub checkout: Option<&'a str>,
}

impl Message for ReadCheckoutPullRequest<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadCheckoutPullRequest<'_>> for Core {
    fn handle(&mut self, ReadCheckoutPullRequest { auth, checkout }: ReadCheckoutPullRequest<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.checkoutPullRequest", auth)?;
        let checkout = checkout.filter(|id| !id.is_empty()).ok_or_else(|| Refusal::bare(422))?;
        self.agent().run(&Op::CheckoutPullRequest { checkout: checkout.into(), link: None }).map_err(branch_error)
    }
}

pub struct LinkCheckoutPullRequest<'a> {
    pub auth: Option<&'a str>,
    pub body: Value,
}

impl Message for LinkCheckoutPullRequest<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<LinkCheckoutPullRequest<'_>> for Core {
    fn handle(&mut self, LinkCheckoutPullRequest { auth, body }: LinkCheckoutPullRequest<'_>) -> Result<Value, Refusal> {
        self.scope_gate("mobile.linkCheckoutPullRequest", auth, "orchestration:operate")?;
        let checkout = body["checkout"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| Refusal::bare(422))?;
        let number = body["number"].as_u64().filter(|n| *n > 0).ok_or_else(|| Refusal::bare(422))?;
        let _guard = self.held().workspace_edits.lock().unwrap_or_else(|p| p.into_inner());
        self.agent().run(&Op::CheckoutPullRequest { checkout: checkout.into(), link: Some(number) }).map_err(branch_error)
    }
}

pub struct ListCheckoutBranches<'a> {
    pub auth: Option<&'a str>,
    pub checkout: Option<&'a str>,
}

impl Message for ListCheckoutBranches<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ListCheckoutBranches<'_>> for Core {
    fn handle(&mut self, ListCheckoutBranches { auth, checkout }: ListCheckoutBranches<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.checkoutBranches", auth)?;
        let checkout = checkout.filter(|id| !id.is_empty()).ok_or_else(|| Refusal::bare(422))?;
        self.agent().run(&Op::CheckoutBranches { checkout: checkout.to_owned() }).map_err(branch_error)
    }
}

pub struct SwitchCheckoutBranch<'a> {
    pub auth: Option<&'a str>,
    pub body: Value,
}

impl Message for SwitchCheckoutBranch<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<SwitchCheckoutBranch<'_>> for Core {
    fn handle(&mut self, SwitchCheckoutBranch { auth, body }: SwitchCheckoutBranch<'_>) -> Result<Value, Refusal> {
        self.scope_gate("mobile.switchCheckoutBranch", auth, "orchestration:operate")?;
        let BranchSwitch { checkout, branch } = serde_json::from_value(body).map_err(|_| Refusal::bare(422))?;
        if branch.is_empty() || checkout.is_empty() {
            return Err(Refusal::bare(422));
        }
        self.agent().run(&Op::SwitchCheckoutBranch { checkout, branch }).map_err(branch_error)
    }
}

pub struct ReadCheckoutChanges<'a> {
    pub auth: Option<&'a str>,
    pub checkout: Option<&'a str>,
}

impl Message for ReadCheckoutChanges<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadCheckoutChanges<'_>> for Core {
    fn handle(&mut self, ReadCheckoutChanges { auth, checkout }: ReadCheckoutChanges<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.checkoutChanges", auth)?;
        let checkout = checkout.filter(|id| !id.is_empty()).ok_or_else(|| Refusal::bare(422))?;
        self.agent()
            .run(&Op::CheckoutChanges { checkout: checkout.into() })
            .map_err(|error| match &error {
                AgentError::Refused { code, .. } if code == "CHECKOUT_NOT_FOUND" => Refusal::bare(404),
                _ => upstream(error),
            })
    }
}

pub struct ReadCheckoutFile<'a> {
    pub auth: Option<&'a str>,
    pub checkout: Option<&'a str>,
    pub head: Option<&'a str>,
    pub base: Option<&'a str>,
    pub path: Option<&'a str>,
    pub old_path: Option<&'a str>,
}

impl Message for ReadCheckoutFile<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadCheckoutFile<'_>> for Core {
    fn handle(&mut self, ReadCheckoutFile { auth, checkout, head, base, path, old_path }: ReadCheckoutFile<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.checkoutFile", auth)?;
        let valid_path = |path: &str| !path.contains('\0') && path.split('/').all(|part| !matches!(part, "" | "." | ".."));
        let checkout = checkout.filter(|id| !id.is_empty()).ok_or_else(|| Refusal::bare(422))?;
        let head = head.filter(|id| is_oid(id)).ok_or_else(|| Refusal::bare(422))?;
        let path = path.filter(|path| valid_path(path)).ok_or_else(|| Refusal::bare(422))?;
        if base.is_some_and(|id| !is_oid(id)) || old_path.is_some_and(|path| !valid_path(path) || base.is_none()) {
            return Err(Refusal::bare(422));
        }
        self.agent()
            .run(&Op::CheckoutFile {
                checkout: checkout.into(),
                head: head.to_ascii_lowercase(),
                base: base.map(str::to_ascii_lowercase),
                path: path.into(),
                old_path: old_path.map(str::to_owned),
            })
            .map_err(|error| match &error {
                AgentError::Refused { code, .. } if code == "CHECKOUT_NOT_FOUND" || code == "FILE_NOT_FOUND" => Refusal::bare(404),
                _ => upstream(error),
            })
    }
}

pub struct ReadCheckoutCommit<'a> {
    pub auth: Option<&'a str>,
    pub checkout: Option<&'a str>,
    pub sha: Option<&'a str>,
}

impl Message for ReadCheckoutCommit<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadCheckoutCommit<'_>> for Core {
    fn handle(&mut self, ReadCheckoutCommit { auth, checkout, sha }: ReadCheckoutCommit<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.checkoutCommit", auth)?;
        let checkout = checkout.filter(|id| !id.is_empty()).ok_or_else(|| Refusal::bare(422))?;
        let sha = sha.filter(|sha| is_oid(sha)).ok_or_else(|| Refusal::bare(422))?;
        self.agent()
            .run(&Op::CheckoutCommit {
                checkout: checkout.into(),
                sha: sha.to_ascii_lowercase(),
            })
            .map_err(|error| match &error {
                AgentError::Refused { code, .. } if code == "CHECKOUT_NOT_FOUND" || code == "COMMIT_NOT_FOUND" => Refusal::bare(404),
                _ => upstream(error),
            })
    }
}

pub struct ReadCheckoutHistory<'a> {
    pub auth: Option<&'a str>,
    pub checkout: Option<&'a str>,
    pub head: Option<&'a str>,
    pub base: Option<&'a str>,
    pub offset: Option<&'a str>,
}

impl Message for ReadCheckoutHistory<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadCheckoutHistory<'_>> for Core {
    fn handle(&mut self, ReadCheckoutHistory { auth, checkout, head, base, offset }: ReadCheckoutHistory<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.checkoutHistory", auth)?;
        let checkout = checkout.filter(|id| !id.is_empty()).ok_or_else(|| Refusal::bare(422))?;
        let offset = offset.unwrap_or("0").parse::<u32>().map_err(|_| Refusal::bare(422))?;
        if (offset > 0 && head.is_none()) || head.is_some_and(|s| !is_oid(s)) || base.is_some_and(|s| !is_oid(s)) {
            return Err(Refusal::bare(422));
        }
        self.agent()
            .run(&Op::CheckoutHistory {
                checkout: checkout.into(),
                expected_head: head.map(str::to_ascii_lowercase),
                base: base.map(str::to_ascii_lowercase),
                offset,
            })
            .map_err(|error| match &error {
                AgentError::Refused { code, .. } if code == "CHECKOUT_NOT_FOUND" => Refusal::bare(404),
                AgentError::Refused { code, .. } if code == "CHECKOUT_HEAD_CHANGED" => Refusal::bare(409),
                _ => upstream(error),
            })
    }
}

pub struct ReadThreadCheckout<'a> {
    pub auth: Option<&'a str>,
    pub thread: &'a str,
    pub selected: Option<&'a str>,
}

impl Message for ReadThreadCheckout<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadThreadCheckout<'_>> for Core {
    fn handle(&mut self, ReadThreadCheckout { auth, thread, selected }: ReadThreadCheckout<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.threadCheckout", auth)?;
        let path = self.engine().read(|state| {
            state.threads.get(thread).filter(|shell| !is_archived(shell))
                .map(|shell| shell.get("worktreePath").and_then(Value::as_str).map(str::to_owned))
        }).ok_or_else(|| Refusal::bare(404))?;
        let result = self.agent().run(&Op::MobileThreadCheckout { thread: thread.into(), path, selected: selected.map(str::to_owned) })
            .map_err(|e| match &e {
                AgentError::NoThread => Refusal::bare(404),
                AgentError::Refused { code, .. } if code == "CHECKOUT_NOT_FOUND" => Refusal { status: 404, body: json!({"code": "CHECKOUT_NOT_FOUND"}) },
                _ => upstream(e),
            })?;
        let mut checkout = public_row(&result);
        if let Some(path) = result["path"].as_str() {
            checkout["directory"] = json!(path);
        }
        Ok(checkout)
    }
}
