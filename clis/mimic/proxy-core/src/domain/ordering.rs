//! When a recorded reply may go out. A socket whose replies name the request they answer is replayed by request: a live request
//! takes a recorded one and gets that one's replies, in recorded order, under the live id. Any other socket is a strict script.
use super::bindings::Bindings;
use super::conductor;
use super::interactions::{CHANNEL_CLOSE, CHANNEL_WS};
use super::matching::{envelopes, id_text, method, pick, reply_id, request_id, tag, without_id, Candidate, Key, Keys};
use super::mismatch::{nearest, Mismatch};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use mimic_core::cassette::{Dir, Interaction, StepKind};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const PING: &str = "Ping";
const PONG: &str = "Pong";
const INTERRUPT: &str = "Interrupt";

#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    Json(Value),
    Text(String),
    Binary(Vec<u8>),
}

pub struct Asked {
    pub method: String,
    pub key: Key,
    workspace_key: Option<Key>,
}

/// One recorded message, or the part of one that belongs to a single request.
pub struct Unit {
    pub step: usize,
    pub dir: Dir,
    pub payload: Payload,
    pub rid: Option<String>,
    pub asked: Option<Asked>,
    /// The forms of a client message that asks under no id.
    pub key: Option<Key>,
    pub tag: String,
    pub close: Option<Option<u16>>,
}

pub struct Script {
    pub interaction: usize,
    pub id: String,
    pub correlated: bool,
    pub units: Vec<Unit>,
    push_delays: HashMap<usize, (usize, u64)>,
    push_dependencies: HashMap<usize, Vec<usize>>,
    request_bindings: HashMap<usize, Vec<String>>,
    workspace_preflights: Vec<WorkspacePreflight>,
    outbox_reads: HashMap<usize, OutboxRead>,
    branch_reads: HashMap<usize, Vec<(usize, bool)>>,
    checkpoint_reads: HashMap<usize, CheckpointRead>,
}

struct WorkspacePreflight {
    insert: usize,
    probes: Vec<(usize, Key)>,
}

fn workspace_preflights(units: &[Unit], keys: &Keys) -> Vec<WorkspacePreflight> {
    let mut boundary = 0;
    units.iter().enumerate().filter_map(|(insert, unit)| {
        unit.asked.as_ref()?.workspace_key.as_ref()?;
        let Payload::Json(request) = &unit.payload else { return None };
        let workspace = conductor::WorkspaceIdentity::from_insert(request)?;
        let before = std::mem::replace(&mut boundary, insert + 1);
        let count = if workspace.is_fork() { 2 } else { 4 };
        let mut probes: Vec<_> = (before..insert).rev().filter_map(|at| {
            let unit = &units[at];
            unit.asked.as_ref()?;
            let Payload::Json(request) = &unit.payload else { return None };
            Some((at, request, conductor::WorkspaceRefProbe::from_invoke(request)?))
        }).take(count).collect();
        if probes.len() != count {
            return None;
        }
        probes.reverse();
        let repository = probes.first()?.2.repository;
        let mut recorded = Vec::new();
        for (index, (at, request, probe)) in probes.into_iter().enumerate() {
            let branch = if index < 2 { workspace.name } else { workspace.branch };
            if probe.repository != repository || probe.branch != branch || probe.origin != (index % 2 == 1) {
                return None;
            }
            let rid = units[at].rid.as_ref()?;
            let response = units[at + 1..insert].iter().find(|unit| unit.dir == Dir::S2c && unit.rid.as_ref() == Some(rid))?;
            let Payload::Json(response) = &response.payload else { return None };
            if response["ok"] != true || response["result"]["code"] != 1 || response["result"]["stdout"] != "" || response["result"]["stderr"] != "" {
                return None;
            }
            let mut masked = without_id(request);
            probe.mask(&mut masked)?;
            recorded.push((at, keys.frame(&masked)));
        }
        Some(WorkspacePreflight { insert, probes: recorded })
    }).collect()
}

fn unbound_push(unit: &Unit) -> bool {
    unit.dir == Dir::S2c && unit.rid.is_none() && unit.close.is_none()
}

fn gate_cancellation_pushes(units: &[Unit], delays: &mut HashMap<usize, (usize, u64)>) {
    let mut cancelled = HashMap::new();
    let mut aborted = HashSet::new();
    for (index, unit) in units.iter().enumerate() {
        let Payload::Json(value) = &unit.payload else { continue };
        if unit.asked.is_some() {
            if let Some((chat, _)) = conductor::cancel_target(value) {
                aborted.remove(&chat);
                cancelled.insert(chat, index);
            } else if let Some(chat) = conductor::query_chat(value) {
                cancelled.remove(&chat);
                aborted.remove(&chat);
            }
        } else if unbound_push(unit) {
            if let Some(chat) = conductor::user_abort_chat(value) {
                if let Some(cancel) = cancelled.get(&chat) {
                    aborted.insert(chat);
                    delays.entry(index).or_insert((*cancel, 0));
                }
            } else if let Some(chat) = conductor::idle_status_chat(value).filter(|chat| aborted.remove(chat)) {
                if let Some(cancel) = cancelled.remove(&chat) {
                    delays.entry(index).or_insert((cancel, 0));
                }
            }
        }
    }
}

fn gate_steering_echoes(units: &[Unit], dependencies: &mut HashMap<usize, Vec<usize>>) {
    let mut steering = HashMap::new();
    for (index, unit) in units.iter().enumerate() {
        let Payload::Json(value) = &unit.payload else { continue };
        if unit.asked.is_some() {
            if let Some(message) = conductor::steer_message(value) {
                steering.insert(message, index);
            }
        } else if unbound_push(unit) {
            if let Some(request) = conductor::echoed_user_message(value).and_then(|message| steering.get(&message)) {
                dependencies.entry(index).or_default().push(*request);
            }
        }
    }
}

fn gate_sidecar_actions(units: &[Unit], dependencies: &mut HashMap<usize, Vec<usize>>) {
    use conductor::SidecarBoundary::{Answer, PlanEntered, PlanRequest, Progress, Query, Request};
    let mut pending = HashMap::new();
    let mut prompts = HashMap::new();
    let mut answers = HashMap::new();
    let mut plans = HashMap::new();
    for (index, unit) in units.iter().enumerate() {
        let Payload::Json(value) = &unit.payload else { continue };
        match conductor::sidecar_boundary(value) {
            Some(Query(chat)) if unit.asked.is_some() => {
                answers.remove(&chat);
                prompts.insert(chat, index);
            }
            Some(Request(id, chat)) if unbound_push(unit) => {
                if let Some(request) = answers.get(&chat).or_else(|| prompts.get(&chat)) {
                    dependencies.entry(index).or_default().push(*request);
                }
                pending.insert(id, chat);
            }
            Some(Answer(id)) if unit.asked.is_some() => {
                if let Some(chat) = pending.remove(&id) {
                    answers.insert(chat, index);
                }
            }
            Some(Progress(chat)) if unbound_push(unit) => {
                if let Some(answer) = answers.get(&chat) {
                    dependencies.entry(index).or_default().push(*answer);
                }
            }
            Some(PlanRequest(chat)) if unit.asked.is_some() => {
                plans.insert(chat, index);
            }
            Some(PlanEntered(chat)) if unbound_push(unit) => {
                if let Some(request) = plans.get(&chat) {
                    dependencies.entry(index).or_default().push(*request);
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct OutboxRead {
    requires_inserts: Vec<usize>,
    replaced_by_insert: Option<usize>,
    requires_deletes: Vec<usize>,
    replaced_by_deletes: Vec<usize>,
    delivery_phase: Vec<(usize, bool)>,
}

fn outbox_delivery_phase(writes: &[(usize, Value)], request: usize, state: &Value) -> impl Iterator<Item = (usize, bool)> {
    let next = writes.partition_point(|(write, _)| *write < request);
    let previous = writes[..next].last().filter(|(_, observed)| observed == state);
    let supersedes = writes[next..].iter().find(|(_, observed)| observed != state);
    let previous = previous.map(|(write, _)| (*write, true));
    let supersedes = supersedes.map(|(write, _)| (*write, false));
    previous.into_iter().chain(supersedes)
}

fn outbox_reads(units: &[Unit]) -> HashMap<usize, OutboxRead> {
    let mut inserts = HashMap::new();
    let mut pending = HashMap::new();
    let mut pending_deletes = HashMap::new();
    let mut pending_updates = HashMap::new();
    let mut updates: HashMap<(&str, &str), Vec<(usize, Value)>> = HashMap::new();
    let mut pause_reads = Vec::new();
    let mut deleted = HashMap::new();
    let mut snapshots = Vec::new();
    let mut visible_inserts: HashMap<&str, HashSet<usize>> = HashMap::new();
    for (index, unit) in units.iter().enumerate() {
        let Payload::Json(value) = &unit.payload else { continue };
        let Some(id) = unit.rid.as_deref() else { continue };
        if unit.asked.is_some() {
            if let Some(keys) = conductor::inserted_outbox_message(value) {
                inserts.entry(keys).or_insert(index);
            }
            if let Some(chat) = conductor::outbox_snapshot_chat(value) {
                pending.insert(id, (index, chat, false));
            } else if let Some(chat) = conductor::outbox_pause_chat(value) {
                pending.insert(id, (index, chat, true));
            }
            if let Some((message, field, contents)) = conductor::updated_outbox_field(value) {
                pending_updates.insert(id, ((field, message), contents.clone(), index));
            } else if let Some((chat, state)) = conductor::updated_outbox_pause(value) {
                pending_updates.insert(id, (("paused_at", chat), json!(state), index));
            }
            if let Some(message) = conductor::deleted_outbox_message(value) {
                pending_deletes.insert(id, (message, index));
            }
        } else if conductor::kind(value) == Some("response") {
            if let Some((message, request)) = pending_deletes.remove(id).filter(|_| value["ok"] == true) {
                deleted.entry(message).or_insert(request);
            }
            if let Some((message, state, request)) = pending_updates.remove(id).filter(|_| value["ok"] == true) {
                updates.entry(message).or_default().push((request, state));
            }
            let Some((request, chat, paused)) = pending.remove(id) else { continue };
            let Some(rows) = value["result"].as_array().filter(|_| value["ok"] == true) else { continue };
            if paused {
                let state = if rows.iter().any(|row| !row["paused_at"].is_null()) { "paused" } else { "active" };
                pause_reads.push((request, chat, state));
                continue;
            }
            let requires_inserts: Vec<_> = rows.iter().filter_map(|row| {
                let message = row["message_id"].as_str()?;
                inserts.get(&(chat, message)).copied()
            }).collect();
            if rows.is_empty() || !requires_inserts.is_empty() {
                visible_inserts.entry(chat).or_default().extend(&requires_inserts);
                snapshots.push((request, chat, requires_inserts, rows));
            }
        }
    }
    let deletes_by_insert: HashMap<_, _> = inserts.into_iter().filter_map(|((_, message), insert)| {
        let delete = *deleted.get(message)?;
        (delete > insert).then_some((insert, delete))
    }).collect();
    for writes in updates.values_mut() {
        writes.sort_unstable_by_key(|(index, _)| *index);
    }
    snapshots.into_iter().map(|(request, chat, requires_inserts, rows)| {
        let inserts = &visible_inserts[chat];
        let replaced_by_insert = inserts.iter().copied()
            .filter(|insert| *insert > request && !requires_inserts.contains(insert)).min();
        let requires_deletes = inserts.iter().filter_map(|insert| deletes_by_insert.get(insert).copied())
            .filter(|delete| *delete < request).collect();
        let replaced_by_deletes = requires_inserts.iter()
            .filter_map(|insert| deletes_by_insert.get(insert).copied()).collect();
        let delivery_phase = rows.iter().flat_map(|row| {
            ["state", "mode", "delivery_payload", "queue_order"].into_iter().filter_map(|field| {
                let contents = row.get(field)?;
                let writes = updates.get(&(field, row["message_id"].as_str()?))?;
                Some(outbox_delivery_phase(writes, request, contents))
            }).flatten()
        }).collect();
        (request, OutboxRead { requires_inserts, replaced_by_insert, requires_deletes, replaced_by_deletes, delivery_phase })
    }).chain(pause_reads.into_iter().filter_map(|(request, chat, state)| {
        let writes = updates.get(&("paused_at", chat))?;
        let delivery_phase = outbox_delivery_phase(writes, request, &json!(state)).collect();
        Some((request, OutboxRead { delivery_phase, ..OutboxRead::default() }))
    })).collect()
}

fn branch_reads(units: &[Unit]) -> HashMap<usize, Vec<(usize, bool)>> {
    let mut pending_renames = HashMap::new();
    let mut pending_probes = HashMap::new();
    let mut renames: HashMap<&str, Vec<(usize, &str, &str)>> = HashMap::new();
    let mut probes = Vec::new();
    for (index, unit) in units.iter().enumerate() {
        let Payload::Json(value) = &unit.payload else { continue };
        let Some(id) = unit.rid.as_deref() else { continue };
        if unit.asked.is_some() {
            if let Some((directory, before, after)) = conductor::workspace_branch_change(value) {
                pending_renames.insert(id, (directory, index, before, after));
            }
            if let Some(directory) = conductor::workspace_branch_probe(value) {
                pending_probes.insert(id, (directory, index));
            }
        } else if conductor::kind(value) == Some("response") {
            let rename = pending_renames.remove(id);
            let probe = pending_probes.remove(id);
            if value["ok"] != true || value["result"]["code"] != 0 { continue; }
            if let Some((directory, request, before, after)) = rename {
                renames.entry(directory).or_default().push((request, before, after));
            }
            if let Some((directory, request)) = probe {
                if let Some(branch) = value["result"]["stdout"].as_str() {
                    probes.push((directory, request, branch.trim_end()));
                }
            }
        }
    }
    probes.into_iter().filter_map(|(directory, request, branch)| {
        let changes = renames.get(directory)?;
        let previous = changes.iter().filter(|(index, _, _)| *index < request).max_by_key(|(index, _, _)| *index)
            .filter(|(_, _, after)| *after == branch).map(|(index, _, _)| (*index, true));
        let next = changes.iter().filter(|(index, _, _)| *index > request).min_by_key(|(index, _, _)| *index)
            .filter(|(_, before, _)| *before == branch).map(|(index, _, _)| (*index, false));
        Some((request, previous.into_iter().chain(next).collect()))
    }).collect()
}

struct CheckpointRead {
    creation: usize,
    after_creation: bool,
    after_restore: Option<usize>,
}

fn checkpoint_reads(units: &[Unit]) -> HashMap<usize, CheckpointRead> {
    let mut created = HashMap::new();
    let mut pending = HashMap::new();
    let mut pending_restores = HashMap::new();
    let mut restores = Vec::new();
    let mut probes = Vec::new();
    let mut found = HashMap::new();
    for (index, unit) in units.iter().enumerate() {
        let Payload::Json(value) = &unit.payload else { continue };
        if unbound_push(unit) {
            if let Some(checkpoint) = conductor::end_checkpoint_created(value) {
                created.entry(checkpoint).or_insert(index);
            }
            continue;
        }
        let Some(id) = unit.rid.as_deref() else { continue };
        if unit.asked.is_some() {
            if let Some(reference) = conductor::end_checkpoint_ref_probe(value) {
                pending.insert(id, (index, reference));
            } else if let Some((destination, reference)) = conductor::restore_end_checkpoint(value) {
                pending_restores.insert(id, (destination, reference, index));
            }
        } else if conductor::kind(value) == Some("response") {
            let result = &value["result"];
            let code = result["code"].as_i64();
            if let Some(restore) = pending_restores.remove(id) {
                if value["ok"] == true && code == Some(0) {
                    restores.push(restore);
                }
                continue;
            }
            let Some((request, reference)) = pending.remove(id) else { continue };
            if value["ok"] != true || !matches!(code, Some(0 | 1)) || result["stdout"] != "" || result["stderr"] != "" {
                continue;
            }
            let present = code == Some(0);
            if present && created.get(reference.1).is_some_and(|creation| *creation < request) {
                found.entry(reference).or_insert(request);
            }
            probes.push((request, reference, present));
        }
    }
    probes.into_iter().filter_map(|(request, reference, present)| {
        let creation = *created.get(reference.1)?;
        let first_present = *found.get(&reference)?;
        let after_restore = if !present && first_present < request {
            restores.iter().filter(|(destination, restored, step)| {
                *destination != reference.0 && *restored == reference.1 && (first_present..request).contains(step)
            }).map(|(_, _, step)| *step).max()
        } else {
            None
        };
        Some((request, CheckpointRead { creation, after_creation: request > creation, after_restore }))
    }).collect()
}

fn unit(step: usize, dir: Dir, payload: Payload) -> Unit {
    Unit { step, dir, payload, rid: None, asked: None, key: None, tag: String::new(), close: None }
}

impl Script {
    pub fn of(interaction: usize, it: &Interaction, keys: &Keys) -> Script {
        let frames: Vec<_> = it.steps.iter().enumerate().filter(|(_, s)| matches!(s.channel.as_deref(), Some(CHANNEL_WS) | Some(CHANNEL_CLOSE))).collect();
        let json_of = |dir: Dir| frames.iter().filter(move |(_, s)| s.dir == dir && s.kind == StepKind::Json && s.channel.as_deref() == Some(CHANNEL_WS)).flat_map(|(_, s)| envelopes(&s.payload));
        let asked: HashSet<String> = json_of(Dir::C2s).filter_map(request_id).collect();
        let mut channels = HashMap::new();
        let mut sidecars = HashMap::new();
        for invoke in json_of(Dir::C2s) {
            let Some(request) = request_id(invoke) else { continue };
            for channel in conductor::channel_ids(invoke) {
                channels.entry(channel).and_modify(|owner| *owner = None).or_insert_with(|| Some(request.clone()));
            }
            if let Some(sidecar) = conductor::sidecar_request_id(invoke) {
                sidecars.entry(sidecar).and_modify(|owner| *owner = None).or_insert(Some(request));
            }
        }
        let belongs = |reply: &Value| {
            if let Some(channel) = conductor::channel_id(reply) {
                return channels.get(&channel).cloned().flatten();
            }
            if let Some(sidecar) = conductor::sidecar_reply_id(reply) {
                return sidecars.get(&sidecar).cloned().flatten();
            }
            reply_id(reply).filter(|id| asked.contains(id))
        };
        let correlated = json_of(Dir::S2c).any(|reply| belongs(reply).is_some());
        let workspace_inserts: HashSet<_> = it.input["workspaceInserts"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
        let mut units = Vec::new();
        for (n, step) in frames {
            if step.channel.as_deref() == Some(CHANNEL_CLOSE) {
                if step.payload["tcp"] != true {
                    let code = step.payload["code"].as_u64().and_then(|c| u16::try_from(c).ok());
                    units.push(Unit { close: Some(code), ..unit(n, step.dir, Payload::Text(String::new())) });
                }
                continue;
            }
            match step.kind {
                StepKind::Binary => units.push(unit(n, step.dir, Payload::Binary(STANDARD.decode(step.payload.as_str().unwrap_or_default()).unwrap_or_default()))),
                StepKind::Json if correlated && step.dir == Dir::C2s => units.extend(envelopes(&step.payload).into_iter().filter(|e| tag(e) != PING).map(|e| asking(n, e, keys, workspace_inserts.contains(&(n as u64))))),
                StepKind::Json if correlated => units.extend(answering(n, &step.payload, &belongs)),
                StepKind::Json => units.push(Unit { key: Some(keys.frame(&step.payload)), ..unit(n, step.dir, Payload::Json(step.payload.clone())) }),
                _ => units.push(unit(n, step.dir, Payload::Text(step.payload.as_str().unwrap_or_default().to_string()))),
            }
        }
        let unit_at_step: HashMap<_, _> = units.iter().enumerate()
            .filter(|(_, unit)| unit.asked.is_some() || unbound_push(unit))
            .map(|(index, unit)| (unit.step as u64, index)).collect();
        let mut push_delays = it.input["pushDelays"].as_array().into_iter().flatten().filter_map(|delay| {
            let step = delay["step"].as_u64()?;
            let after = delay["afterStep"].as_u64()?;
            let ms = delay["ms"].as_u64()?;
            let target = *unit_at_step.get(&step)?;
            let source = *unit_at_step.get(&after)?;
            if after >= step || !unbound_push(&units[target]) { return None; }
            Some((target, (source, ms)))
        }).collect();
        gate_cancellation_pushes(&units, &mut push_delays);
        let mut push_dependencies = it.input["pushDependencies"].as_array().into_iter().flatten().filter_map(|gate| {
            let at = *unit_at_step.get(&gate["step"].as_u64()?)?;
            if !unbound_push(&units[at]) { return None; }
            let requests = gate["requestSteps"].as_array()?.iter().map(|step| {
                let request = *unit_at_step.get(&step.as_u64()?)?;
                (request < at && units[request].asked.is_some()).then_some(request)
            }).collect::<Option<Vec<_>>>()?;
            (!requests.is_empty()).then_some((at, requests))
        }).collect();
        gate_steering_echoes(&units, &mut push_dependencies);
        gate_sidecar_actions(&units, &mut push_dependencies);
        let mut request_bindings: HashMap<usize, Vec<String>> = HashMap::new();
        for binding in it.input["requestBindings"].as_array().into_iter().flatten() {
            let (Some(step), Some(path)) = (binding["step"].as_u64(), binding["path"].as_str()) else { continue };
            if let Some(unit) = unit_at_step.get(&step).filter(|unit| units[**unit].asked.is_some()) {
                request_bindings.entry(*unit).or_default().push(path.to_string());
            }
        }
        // Early socket recordings did not mark the query that issued the live turn ID.
        if it.input.get("requestBindings").is_none() {
            for (index, unit) in units.iter().enumerate() {
                if unit.asked.is_some() && matches!(&unit.payload, Payload::Json(p) if conductor::query_turn(p).is_some()) {
                    request_bindings.insert(index, vec!["/args/line".to_string()]);
                }
            }
        }
        let workspace_preflights = workspace_preflights(&units, keys);
        let outbox_reads = outbox_reads(&units);
        let branch_reads = branch_reads(&units);
        let checkpoint_reads = checkpoint_reads(&units);
        Script { interaction, id: it.id.clone(), correlated, units, push_delays, push_dependencies, request_bindings, workspace_preflights, outbox_reads, branch_reads, checkpoint_reads }
    }
}

fn workspace_key(envelope: &Value, keys: &Keys) -> Option<Key> {
    let workspace = conductor::WorkspaceIdentity::from_insert(envelope)?;
    let mut normalized = without_id(envelope);
    workspace.mask(&mut normalized);
    Some(keys.frame(&normalized))
}

fn asking(step: usize, envelope: &Value, keys: &Keys, allow_workspace_identity: bool) -> Unit {
    let base = Unit { tag: tag(envelope).to_string(), ..unit(step, Dir::C2s, Payload::Json(envelope.clone())) };
    if let Some(id) = request_id(envelope) {
        let fork = conductor::WorkspaceIdentity::from_insert(envelope).is_some_and(|workspace| workspace.is_fork());
        let workspace_key = (allow_workspace_identity || fork).then(|| workspace_key(envelope, keys)).flatten();
        return Unit { rid: Some(id), asked: Some(Asked { method: method(envelope), key: keys.frame(&without_id(envelope)), workspace_key }), ..base };
    }
    match reply_id(envelope) {
        Some(id) => Unit { rid: Some(id), ..base },
        None => Unit { key: Some(keys.frame(envelope)), ..base },
    }
}

/// A server message as one unit when all of it answers one request, else one unit per envelope.
fn answering(step: usize, message: &Value, rid: &impl Fn(&Value) -> Option<String>) -> Vec<Unit> {
    let kept: Vec<&Value> = envelopes(message).into_iter().filter(|e| tag(e) != PONG).collect();
    let Some(first) = kept.first() else { return Vec::new() };
    let whole = kept.len() == envelopes(message).len();
    if whole && kept.iter().all(|e| rid(e) == rid(first)) {
        return vec![Unit { rid: rid(first), tag: tag(first).to_string(), ..unit(step, Dir::S2c, Payload::Json(message.clone())) }];
    }
    kept.iter().map(|e| Unit { rid: rid(e), tag: tag(e).to_string(), ..unit(step, Dir::S2c, Payload::Json((*e).clone())) }).collect()
}

fn rebind(payload: &Payload, recorded: &str, live: &Value, channels: &[(i64, i64)], sidecar: Option<(i64, i64)>) -> Payload {
    let Payload::Json(value) = payload else { return payload.clone() };
    let mut value = value.clone();
    let fix = |envelope: &mut Value| {
        if let Some(id) = conductor::channel_id(envelope) {
            if let Some((_, target)) = channels.iter().find(|(recorded, _)| *recorded == id) {
                envelope["id"] = json!(target);
            }
            return;
        }
        if let Some((recorded, live)) = sidecar {
            conductor::rebind_sidecar_reply(envelope, recorded, live);
        }
        if let Some(fields) = envelope.as_object_mut() {
            for name in ["requestId", "id"] {
                if fields.get(name).and_then(id_text).as_deref() == Some(recorded) {
                    fields.insert(name.to_string(), live.clone());
                }
            }
        }
    };
    match &mut value {
        Value::Array(items) => items.iter_mut().for_each(fix),
        other => fix(other),
    }
    Payload::Json(value)
}

#[derive(Debug, PartialEq)]
pub enum Out {
    Send(Payload),
    Close(Option<u16>),
    Miss(Mismatch),
}

/// A recorded reply that could go out next: recordings of this socket before those borrowed from a peer, then recorded order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Next {
    foreign: bool,
    unit: usize,
    binding: Option<usize>,
}

struct Binding {
    script: usize,
    rid: String,
    live: Value,
    channels: Vec<(i64, i64)>,
    sidecar: Option<(i64, i64)>,
    history_ids: Bindings,
    asked_at: usize,
    units: Vec<usize>,
    next: usize,
}

/// One live socket: which recording it plays and how far each of its requests has been answered.
pub struct Session {
    pub script: usize,
    /// Other recordings of the same route, searched when this one has no such request.
    pub peers: Vec<usize>,
    pub label: String,
    pub matched: u32,
    pub reused: u32,
    cursor: usize,
    bindings: Vec<Binding>,
    satisfied: HashMap<usize, u64>,
    used: HashSet<(usize, usize)>,
    pushed: HashMap<usize, u64>,
    pub(crate) request_values: Bindings,
    chat_creation: HashMap<String, (String, String)>,
    workspace_requests: Bindings,
    pending_workspaces: HashMap<(usize, usize), PendingWorkspace>,
    last_client_ms: u64,
}

#[derive(Default)]
struct PendingWorkspace {
    next: usize,
    name: String,
    branch: String,
}

impl PendingWorkspace {
    fn expects(&self, probe: &conductor::WorkspaceRefProbe<'_>) -> bool {
        probe.origin == (self.next % 2 == 1) && match self.next {
            0 => !probe.branch.contains('/'),
            1 => probe.branch == self.name,
            2 => probe.branch.split_once('/').is_some_and(|(name, suffix)|
                name == self.name && suffix.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())),
            3 => probe.branch == self.branch,
            _ => false,
        }
    }

    fn accept(&mut self, probe: &conductor::WorkspaceRefProbe<'_>) {
        match self.next {
            0 => self.name = probe.branch.to_owned(),
            2 => self.branch = probe.branch.to_owned(),
            _ => {}
        }
        self.next += 1;
    }
}

impl Session {
    pub fn new(script: usize, peers: Vec<usize>, label: String, now_ms: u64) -> Session {
        Session { script, peers, label, matched: 0, reused: 0, cursor: 0, bindings: Vec::new(), satisfied: HashMap::new(), used: HashSet::new(), pushed: HashMap::new(), request_values: Bindings::default(), chat_creation: HashMap::new(), workspace_requests: Bindings::default(), pending_workspaces: HashMap::new(), last_client_ms: now_ms }
    }

    fn miss(&self, what: &str, reason: &str, received: &Value, near: Option<(&Script, &Unit, &Value)>) -> Out {
        let near = near.map(|(script, unit, expected)| nearest(&script.id, script.interaction + 1, Some(unit.step), expected, received));
        Out::Miss(Mismatch::new("ws", what, Some(self.label.clone()), reason, received, near))
    }

    /// What a client message does: binds its requests to recorded ones, or reports the one the recording does not have.
    pub fn client(&mut self, scripts: &[Script], message: &Payload, keys: &Keys, now_ms: u64) -> Vec<Out> {
        self.last_client_ms = now_ms;
        let own = &scripts[self.script];
        if !own.correlated {
            return self.scripted(own, message, keys);
        }
        let Payload::Json(value) = message else {
            let known = own.units.iter().any(|u| u.dir == Dir::C2s && u.payload == *message);
            return if known { Vec::new() } else { vec![self.miss("<frame>", "the recording has no such frame", &json!({"kind": "not json"}), None)] };
        };
        let mut out = Vec::new();
        for envelope in envelopes(value) {
            if tag(envelope) == PING {
                out.push(Out::Send(Payload::Json(json!({"_tag": PONG}))));
            } else if request_id(envelope).is_some() {
                out.extend(self.ask(scripts, envelope, keys));
            } else if envelope.get("requestId").is_some() {
                if tag(envelope) == INTERRUPT {
                    self.interrupt(scripts, &envelope["requestId"]);
                }
            } else {
                let key = keys.frame(envelope);
                let known = own.units.iter().filter_map(|u| u.key.as_ref()).any(|have| have.strict == key.strict || have.loose == key.loose);
                if !known {
                    out.push(self.miss(tag(envelope), "the recording has no such message", &key.shown, None));
                }
            }
        }
        out
    }

    fn ask(&mut self, scripts: &[Script], envelope: &Value, keys: &Keys) -> Option<Out> {
        let wanted = method(envelope);
        let probe = conductor::WorkspaceRefProbe::from_invoke(envelope);
        let normalized = if self.workspace_requests.is_empty() {
            without_id(envelope)
        } else {
            let mut bound = self.workspace_requests.value(envelope);
            conductor::bind_query_workspace_name(&mut bound, &self.workspace_requests);
            conductor::bind_workspace_branch_tail(envelope, &mut bound, &self.workspace_requests);
            if let Some(probe) = &probe {
                probe.bind_renamed_ref(&mut bound, &self.workspace_requests);
            }
            without_id(&bound)
        };
        let key = keys.frame(&normalized);
        let order: Vec<usize> = std::iter::once(self.script).chain(self.peers.iter().copied()).collect();
        let recorded: Vec<(usize, usize, &Asked)> = order
            .iter()
            .flat_map(|s| scripts[*s].units.iter().enumerate().filter_map(move |(u, unit)| unit.asked.as_ref().map(|a| (*s, u, a))))
            .filter(|(_, _, a)| a.method == wanted)
            .collect();
        let workspace = conductor::WorkspaceIdentity::from_insert(envelope);
        let inserted_chat = conductor::inserted_chat(envelope);
        let cancel_target = conductor::cancel_target(envelope);
        let outbox_chat = conductor::outbox_snapshot_chat(envelope).or_else(|| conductor::outbox_pause_chat(envelope));
        let preflight_candidate = probe.as_ref().and_then(|probe| {
            let mut masked = normalized.clone();
            probe.mask(&mut masked)?;
            let probe_key = keys.frame(&masked);
            let empty = PendingWorkspace::default();
            recorded.iter().enumerate().find_map(|(at, (s, u, _))| {
                let preflight = scripts[*s].workspace_preflights.iter().find(|group| group.probes.iter().any(|(unit, _)| unit == u))?;
                let pending = self.pending_workspaces.get(&(*s, preflight.insert)).unwrap_or(&empty);
                let (expected, key) = preflight.probes.get(pending.next)?;
                (*expected == *u && pending.expects(probe)
                    && (key.strict == probe_key.strict || key.loose == probe_key.loose))
                    .then_some((at, *s, preflight.insert))
            })
        });
        let candidates: Vec<Candidate> = recorded.iter().enumerate().filter_map(|(at, (s, u, asked))| {
            let used = self.used.contains(&(*s, *u));
            let payload = &scripts[*s].units[*u].payload;
            if let Some(chat) = outbox_chat {
                let Payload::Json(recorded) = payload else { return None };
                let recorded_chat = conductor::outbox_snapshot_chat(recorded).or_else(|| conductor::outbox_pause_chat(recorded))?;
                if self.request_values.text(recorded_chat) != chat {
                    return None;
                }
            }
            if scripts[*s].outbox_reads.get(u).is_some_and(|read| {
                read.requires_inserts.iter().any(|write| !self.used.contains(&(*s, *write)))
                    || read.replaced_by_insert.is_some_and(|write| self.used.contains(&(*s, write)))
                    || read.requires_deletes.iter().any(|write| !self.used.contains(&(*s, *write)))
                    || read.replaced_by_deletes.iter().any(|write| self.used.contains(&(*s, *write)))
                    || read.delivery_phase.iter().any(|(write, required)| self.used.contains(&(*s, *write)) != *required)
            }) {
                return None;
            }
            if scripts[*s].branch_reads.get(u).is_some_and(|phase| {
                phase.iter().any(|(write, required)| self.used.contains(&(*s, *write)) != *required)
            }) {
                return None;
            }
            if *s == self.script && scripts[*s].checkpoint_reads.get(u).is_some_and(|read| {
                self.pushed.contains_key(&read.creation) != read.after_creation
                    || read.after_restore.is_some_and(|restore| !self.used.contains(&(*s, restore)))
            }) {
                return None;
            }
            if scripts[*s].workspace_preflights.iter().any(|group| group.probes.iter().any(|(at, _)| at == u)) {
                return None;
            }
            if !used && asked.workspace_key.is_some() {
                let Payload::Json(recorded) = payload else { return None };
                let recorded = conductor::WorkspaceIdentity::from_insert(recorded)?;
                let live = workspace.as_ref()?;
                if !recorded.accepts_branch(live, &self.workspace_requests) {
                    return None;
                }
                if let Some(group) = scripts[*s].workspace_preflights.iter().find(|group| group.insert == *u) {
                    let pending = self.pending_workspaces.get(&(*s, *u))?;
                    if pending.next != group.probes.len() || pending.name != live.name
                        || (!live.is_fork() && pending.branch != live.branch)
                    {
                        return None;
                    }
                } else if recorded.is_fork() {
                    return None;
                }
            }
            if let Some((chat, turn)) = &cancel_target {
                let Payload::Json(request) = payload else { return None };
                let (recorded_chat, recorded_turn) = conductor::cancel_target(request)?;
                if self.request_values.text(&recorded_chat) != *chat
                    || recorded_turn.map(|id| self.request_values.text(&id)) != *turn {
                    return None;
                }
            }
            if let Some(chat) = inserted_chat.filter(|_| used) {
                let Payload::Json(request) = payload else { return None };
                if self.request_values.text(conductor::inserted_chat(request)?) != chat {
                    return None;
                }
            }
            if used && asked.workspace_key.is_some() {
                let Payload::Json(request) = payload else { return None };
                let recorded = conductor::WorkspaceIdentity::from_insert(request)?;
                if !recorded.agrees_with(workspace.as_ref()?, &self.request_values) {
                    return None;
                }
            }
            Some(Candidate { at, key: &asked.key, used })
        }).collect();
        let exact = preflight_candidate.and_then(|_| candidates.iter()
            .find(|candidate| !candidate.used && candidate.key.strict == key.strict));
        let chosen = exact.map(|candidate| (candidate.at, false)).or_else(|| {
            preflight_candidate.map(|(at, _, _)| (at, false))
        }).or_else(|| pick(&candidates, &key)).or_else(|| {
            let key = workspace_key(envelope, keys)?;
            let alternatives: Vec<_> = candidates.iter().filter(|candidate| !candidate.used).filter_map(|candidate| {
                Some(Candidate { at: candidate.at, key: recorded[candidate.at].2.workspace_key.as_ref()?, used: false })
            }).collect();
            pick(&alternatives, &key)
        });
        let Some((at, reused)) = chosen else {
            let what = if wanted.is_empty() { "<no method>" } else { wanted.as_str() };
            return Some(match recorded.first() {
                Some((s, u, a)) => self.miss(what, "no recorded request of this method has this payload", &key.shown, Some((&scripts[*s], &scripts[*s].units[*u], &a.key.shown))),
                None => self.miss(what, "the recording has no request of this method", &key.shown, None),
            });
        };
        if let (Some((_, script, insert)), Some(probe)) = (preflight_candidate.filter(|(candidate, _, _)| *candidate == at), probe.as_ref()) {
            self.pending_workspaces.entry((script, insert)).or_default().accept(probe);
        }
        let (script, asked_at, asked) = recorded[at];
        let rid = scripts[script].units[asked_at].rid.clone().unwrap_or_default();
        let later = scripts[script].units.iter().enumerate().skip(asked_at + 1);
        let units = later.take_while(|(_, u)| !(u.asked.is_some() && u.rid.as_deref() == Some(rid.as_str()))).filter(|(_, u)| u.dir == Dir::S2c && u.rid.as_deref() == Some(rid.as_str())).map(|(i, _)| i).collect();
        self.used.insert((script, asked_at));
        if script == self.script {
            self.satisfied.entry(asked_at).or_insert(self.last_client_ms);
        }
        self.matched += 1;
        self.reused += u32::from(reused);
        let mut history_ids = Bindings::default();
        let (channels, sidecar) = match &scripts[script].units[asked_at].payload {
            Payload::Json(recorded) => {
                if let (Some((recorded_sql, from)), Some((live_sql, to))) = (
                    conductor::history_lookup_values(recorded),
                    conductor::history_lookup_values(envelope),
                ) {
                    if recorded_sql == live_sql {
                        history_ids.learn(&from, &to);
                        if history_ids.value(&from) != to {
                            history_ids = Bindings::default();
                        }
                    }
                }
                if let (Some(from), Some(to)) = (conductor::inserted_chat(recorded), inserted_chat) {
                    self.request_values.bind(from, to);
                    if let Some((recorded, live)) = conductor::inserted_chat_creation(recorded)
                        .zip(conductor::inserted_chat_creation(envelope))
                    {
                        self.chat_creation.entry(from.into()).or_insert_with(|| (recorded.into(), live.into()));
                    }
                }
                if asked.workspace_key.is_some() {
                    if let (Some(from), Some(to)) = (conductor::WorkspaceIdentity::from_insert(recorded), workspace) {
                        from.bind(&to, &mut self.request_values);
                        to.bind(&from, &mut self.workspace_requests);
                    }
                }
                if let (Some(from), Some(to)) = (
                    conductor::renamed_workspace_branch(recorded),
                    conductor::renamed_workspace_branch(envelope),
                ) {
                    self.workspace_requests.bind(to, from);
                    self.request_values.bind(from, to);
                }
                if let (Some(from), Some(to)) = (
                    conductor::artifact_comment_ids(recorded),
                    conductor::artifact_comment_ids(envelope),
                ) {
                    if from.len() == to.len() {
                        for (recorded, live) in from.iter().zip(&to) {
                            self.request_values.bind(recorded, live);
                        }
                    }
                }
                for path in scripts[script].request_bindings.get(&asked_at).into_iter().flatten() {
                    if let (Some(from), Some(to)) = (recorded.pointer(path), envelope.pointer(path)) {
                        self.request_values.learn(from, to);
                    }
                }
                (
                    conductor::channel_ids(recorded).into_iter().zip(conductor::channel_ids(envelope)).collect(),
                    conductor::sidecar_request_id(recorded).zip(conductor::sidecar_request_id(envelope)),
                )
            },
            _ => (Vec::new(), None),
        };
        self.bindings.push(Binding { script, rid, live: envelope["id"].clone(), channels, sidecar, history_ids, asked_at, units, next: 0 });
        None
    }

    /// The client stopped a request: what the recording sent after its own interrupt still goes out, nothing before it.
    fn interrupt(&mut self, scripts: &[Script], live: &Value) {
        let Some(binding) = self.bindings.iter_mut().rev().find(|b| b.live == *live) else { return };
        let units = &scripts[binding.script].units;
        let recorded = units.iter().enumerate().skip(binding.asked_at + 1).find(|(_, u)| u.dir == Dir::C2s && u.tag == INTERRUPT && u.rid.as_deref() == Some(binding.rid.as_str()));
        binding.next = match recorded {
            Some((at, _)) => binding.units.iter().position(|u| *u > at).unwrap_or(binding.units.len()),
            None => binding.units.len(),
        };
    }

    fn open(&self, own: &Script, asked_at: Option<usize>, upto: usize, quiet: bool) -> bool {
        quiet || own.units[..upto].iter().enumerate().all(|(i, u)| u.asked.is_none() || asked_at.is_some_and(|a| i <= a) || self.satisfied.contains_key(&i))
    }

    /// The recorded replies that may go out now, in recorded order. A reply recorded after other requests waits until the client
    /// has made them too, or has been quiet for `settle_ms`.
    pub fn due(&mut self, scripts: &[Script], now_ms: u64, settle_ms: u64) -> Vec<Out> {
        let own = &scripts[self.script];
        let mut out = Vec::new();
        if !own.correlated {
            while let Some(next) = own.units.get(self.cursor).filter(|u| u.dir == Dir::S2c) {
                out.push(next.close.map_or_else(|| Out::Send(next.payload.clone()), Out::Close));
                self.cursor += 1;
            }
            return out;
        }
        let quiet = now_ms.saturating_sub(self.last_client_ms) >= settle_ms;
        loop {
            let answers = self.bindings.iter().enumerate().filter_map(|(at, binding)| {
                let unit = *binding.units.get(binding.next)?;
                let foreign = binding.script != self.script;
                (foreign || self.open(own, Some(binding.asked_at), unit, quiet)).then_some(Next { foreign, unit, binding: Some(at) })
            });
            let unasked = own.units.iter().enumerate().find(|(i, u)| unbound_push(u) && !self.pushed.contains_key(i));
            let pushed = unasked.filter(|(unit, _)| {
                let delay = own.push_delays.get(unit);
                let ready = own.push_dependencies.get(unit).map_or_else(
                    || delay.is_some_and(|(after, _)| own.units[*after].asked.is_some()) || self.open(own, None, *unit, quiet),
                    |requests| requests.iter().all(|request| self.satisfied.contains_key(request)),
                );
                ready && delay.is_none_or(|(after, delay)| {
                    self.satisfied.get(after).or_else(|| self.pushed.get(after))
                        .is_some_and(|started| now_ms.saturating_sub(*started) >= *delay)
                })
            }).map(|(unit, _)| Next { foreign: false, unit, binding: None });
            // two bindings of one recording tie on the unit: the one that asked first has the lower index and goes first
            let Some(Next { unit: next, binding, .. }) = answers.chain(pushed).min() else { break };
            match binding {
                Some(at) => {
                    let binding = &mut self.bindings[at];
                    let mut payload = rebind(&scripts[binding.script].units[next].payload, &binding.rid, &binding.live, &binding.channels, binding.sidecar);
                    binding.next += 1;
                    if let Payload::Json(value) = &mut payload {
                        conductor::project_history_ids(value, &binding.history_ids);
                        if matches!(&scripts[binding.script].units[binding.asked_at].payload,
                            Payload::Json(request) if conductor::is_chat_row_read(request))
                        {
                            conductor::project_chat_creation(value, &self.chat_creation);
                        }
                    }
                    out.push(Out::Send(self.project(payload)));
                }
                None => {
                    self.pushed.insert(next, now_ms);
                    out.push(Out::Send(self.project(own.units[next].payload.clone())));
                }
            }
        }
        out
    }

    fn project(&self, payload: Payload) -> Payload {
        match payload {
            Payload::Json(value) if !self.request_values.is_empty() => Payload::Json(self.request_values.value(&value)),
            other => other,
        }
    }

    fn scripted(&mut self, own: &Script, message: &Payload, keys: &Keys) -> Vec<Out> {
        let expected = own.units.get(self.cursor).filter(|u| u.dir == Dir::C2s && u.close.is_none());
        let (same, shown) = match (expected, message) {
            (Some(unit), Payload::Json(value)) => {
                let key = keys.frame(value);
                (unit.key.as_ref().is_some_and(|have| have.strict == key.strict || have.loose == key.loose), key.shown)
            }
            (Some(unit), other) => (unit.payload == *other, json!({"kind": "not json"})),
            (None, Payload::Json(value)) => (false, keys.frame(value).shown),
            (None, _) => (false, json!({"kind": "not json"})),
        };
        if same {
            self.cursor += 1;
            self.matched += 1;
            return Vec::new();
        }
        let near = expected.and_then(|unit| unit.key.as_ref().map(|key| (own, unit, &key.shown)));
        let reason = if expected.is_some() { "the recording expects another message here" } else { "the recording expects no message here" };
        vec![self.miss("<frame>", reason, &shown, near)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::interactions::{interactions, interactions_with_timing};
    use crate::domain::traffic::Event;
    use mimic_core::rules::{Rule, RuleSet};

    fn frame(direction: Dir, value: Value) -> Event {
        Event::WsFrame { connection: 1, direction, opcode: 1, data: value.to_string().into_bytes() }
    }

    fn script(frames: Vec<Event>) -> (Vec<Script>, Keys) {
        let keys = Keys::new(&RuleSet::new(vec![Rule::UuidOrdinal]), &[], Default::default()).expect("rules compile");
        let mut events = vec![Event::WsOpen { connection: 1, target: "/ws".into(), status: 101 }];
        events.extend(frames);
        let its = interactions(&events);
        (vec![Script::of(0, &its[0], &keys)], keys)
    }

    fn ask(id: &str, method: &str, payload: Value) -> Value {
        json!({"_tag": "Request", "id": id, "tag": method, "payload": payload})
    }

    fn chunk(id: &str, text: &str) -> Value {
        json!({"_tag": "Chunk", "requestId": id, "values": [text]})
    }

    fn exit(id: &str) -> Value {
        json!({"_tag": "Exit", "requestId": id})
    }

    fn sent(out: &[Out]) -> Vec<Value> {
        out.iter().filter_map(|o| if let Out::Send(Payload::Json(v)) = o { Some(v.clone()) } else { None }).collect()
    }

    #[test]
    fn workspace_creation_keeps_base_branch_and_replays_the_live_identity() {
        // Given a workspace insert and a subsequent read with a generated directory, ref and path.
        let insert = |id, name: &str, suffix, base| json!({
            "type":"invoke","id":id,"cmd":"plugin:sql|execute","args":{
                "query":"INSERT INTO workspaces (local_id, id, project_id, directory_name, workspace_name, active_session_id, branch, placeholder_branch_name, state, derived_status, initialization_parent_branch, intended_target_branch, hosting_server_url, workspace_path) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                "values":["workspace","workspace","project",name,null,null,format!("{name}/{suffix}"),format!("{name}/{suffix}"),"creating","creating",base,base,"/",format!("/fixture/workspaces/{name}")]
            }
        });
        let read = |id, path| json!({"type":"invoke","id":id,"cmd":"plugin:sql|select","args":{"query":"SELECT * FROM workspaces WHERE workspace_path = ?","values":[path]}});
        let reply = |id, value| json!({"type":"response","id":id,"ok":true,"result":value});
        let query = |id, name, prompt| {
            let line = json!({"jsonrpc":"2.0","id":9,"method":"query","params":{"type":"query","id":"fixture-chat",
                "prompt":prompt,"options":{"conductorEnv":{"CONDUCTOR_WORKSPACE_NAME":name}}}});
            json!({"type":"invoke","id":id,"cmd":"rpc_to_sidecar","args":{"line":line.to_string()}})
        };
        let show_ref = |id, directory: &str, reference: &str| {
            let command = format!("cd \"{directory}\" && git -c core.quotePath=false show-ref --verify --quiet '{reference}'");
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command",
                "args":{"resourceCommand":command,"command":command}})
        };
        let pr_status = |id, directory: &str, branch: &str| {
            let resource = format!("cd '{directory}' && '/fixture/bin/gh' pr list --head '{branch}' --state all --json state");
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command",
                "args":{"resourceCommand":resource,"command":format!("export PATH='/bin' && {resource}")}})
        };
        let rename = |id, directory: &str, old: &str, new: &str| {
            let resource = format!(r#"cd "{directory}" && git branch -m '{old}' '{new}'"#);
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command",
                "args":{"resourceCommand":resource,"command":resource}})
        };
        let save_branch = |id, branch| json!({"type":"invoke","id":id,"cmd":"plugin:sql|execute",
            "args":{"query":"UPDATE workspaces SET branch = ? WHERE local_id = ?","values":[branch,"workspace"]}});
        let steps = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            frame(Dir::C2s, insert(1, "minnetonka", "voum3", "fixture-target")),
            frame(Dir::S2c, reply(1, json!([1,1]))),
            frame(Dir::C2s, read(2, "/fixture/workspaces/minnetonka")),
            frame(Dir::S2c, reply(2, json!([{"directory_name":"minnetonka","branch":"minnetonka/voum3","workspace_path":"/fixture/workspaces/minnetonka","initialization_parent_branch":"fixture-target"}]))),
            frame(Dir::C2s, query(3, "minnetonka", "Keep minnetonka in the prompt")),
            frame(Dir::S2c, reply(3, json!(null))),
            frame(Dir::C2s, show_ref(4, "/fixture/workspaces/minnetonka", "refs/heads/minnetonka/held-turn")),
            frame(Dir::S2c, reply(4, json!({"code":1,"stdout":"","stderr":""}))),
            frame(Dir::C2s, pr_status(5, "/fixture/workspaces/minnetonka", "minnetonka/mapper-stream-fixture")),
            frame(Dir::S2c, reply(5, json!({"code":0,"stdout":"[]","stderr":""}))),
            frame(Dir::C2s, rename(6, "/fixture/workspaces/minnetonka", "minnetonka/voum3", "minnetonka/mapper-stream-fixture")),
            frame(Dir::S2c, reply(6, json!({"code":0,"stdout":"","stderr":""}))),
            frame(Dir::C2s, save_branch(7, "minnetonka/mapper-stream-fixture")),
            frame(Dir::S2c, reply(7, json!([1,1]))),
        ];
        let keys = Keys::new(&RuleSet::new(vec![]), &[], Default::default()).expect("rules");
        let mut cassette = interactions(&steps).pop().expect("socket");
        cassette.input["workspaceInserts"] = json!([1]);
        let scripts = [Script::of(0, &cassette, &keys)];
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        // When the client supplies a different generated name and ref in the right repository.
        let mut inconsistent = insert(10, "thimphu", "pdni2", "fixture-target");
        inconsistent["args"]["values"][7] = json!("elsewhere/pdni2");
        assert!(matches!(live.client(&scripts, &Payload::Json(inconsistent), &keys, 90).as_slice(), [Out::Miss(_)]));
        assert!(matches!(live.client(&scripts, &Payload::Json(insert(10, "thimphu", "pdni2", "other-target")), &keys, 90).as_slice(), [Out::Miss(_)]));
        assert!(live.client(&scripts, &Payload::Json(insert(10, "thimphu", "pdni2", "fixture-target")), &keys, 100).is_empty());
        live.due(&scripts, 100, 300);
        assert!(live.client(&scripts, &Payload::Json(read(20, "/fixture/workspaces/thimphu")), &keys, 110).is_empty());

        // Then the follow-up read uses the live identity and retains the pinned base.
        assert_eq!(sent(&live.due(&scripts, 110, 300)), [reply(20, json!([{
            "directory_name":"thimphu","branch":"thimphu/pdni2","workspace_path":"/fixture/workspaces/thimphu","initialization_parent_branch":"fixture-target"
        }]))]);
        let changed_prompt = query(29, "thimphu", "Keep thimphu in the prompt");
        assert!(matches!(live.client(&scripts, &Payload::Json(changed_prompt), &keys, 111).as_slice(), [Out::Miss(_)]));
        let unrelated_name = query(28, "wellington", "Keep minnetonka in the prompt");
        assert!(matches!(live.client(&scripts, &Payload::Json(unrelated_name), &keys, 112).as_slice(), [Out::Miss(_)]));
        let same_turn = query(27, "thimphu", "Keep minnetonka in the prompt");
        assert!(live.client(&scripts, &Payload::Json(same_turn), &keys, 113).is_empty());
        assert_eq!(sent(&live.due(&scripts, 113, 300)), [reply(27, json!(null))]);
        let same_ref = show_ref(26, "/fixture/workspaces/thimphu", "refs/heads/thimphu/held-turn");
        assert!(live.client(&scripts, &Payload::Json(same_ref), &keys, 114).is_empty());
        assert_eq!(sent(&live.due(&scripts, 114, 300)), [reply(26, json!({"code":1,"stdout":"","stderr":""}))]);
        let changed_suffix = show_ref(25, "/fixture/workspaces/thimphu", "refs/heads/thimphu/other-turn");
        let other_path = show_ref(24, "/fixture/else/thimphu", "refs/heads/thimphu/held-turn");
        for wrong in [changed_suffix, other_path] {
            assert!(matches!(live.client(&scripts, &Payload::Json(wrong), &keys, 115).as_slice(), [Out::Miss(_)]));
        }
        for wrong in [
            pr_status(21, "/fixture/workspaces/thimphu", "thimphu/other-turn"),
            pr_status(22, "/fixture/else/thimphu", "thimphu/mapper-stream-fixture"),
        ] {
            assert!(matches!(live.client(&scripts, &Payload::Json(wrong), &keys, 116).as_slice(), [Out::Miss(_)]));
        }
        let wrong_rename = rename(19, "/fixture/workspaces/thimphu", "thimphu/unrelated", "thimphu/mapper-stream-fixture");
        assert!(matches!(live.client(&scripts, &Payload::Json(wrong_rename), &keys, 116).as_slice(), [Out::Miss(_)]));
        let same_pr = pr_status(23, "/fixture/workspaces/thimphu", "thimphu/mapper-stream-fixture");
        assert!(live.client(&scripts, &Payload::Json(same_pr), &keys, 117).is_empty());
        assert_eq!(sent(&live.due(&scripts, 117, 300)), [reply(23, json!({"code":0,"stdout":"[]","stderr":""}))]);
        let same_rename = rename(18, "/fixture/workspaces/thimphu", "thimphu/pdni2", "thimphu/mapper-stream-fixture");
        assert!(live.client(&scripts, &Payload::Json(same_rename), &keys, 118).is_empty());
        assert_eq!(sent(&live.due(&scripts, 118, 300)), [reply(18, json!({"code":0,"stdout":"","stderr":""}))]);
        assert!(live.client(&scripts, &Payload::Json(save_branch(17, "thimphu/mapper-stream-fixture")), &keys, 119).is_empty());
        assert_eq!(sent(&live.due(&scripts, 119, 300)), [reply(17, json!([1,1]))]);
        assert!(live.client(&scripts, &Payload::Json(insert(30, "thimphu", "pdni2", "fixture-target")), &keys, 120).is_empty());
        assert!(matches!(live.client(&scripts, &Payload::Json(insert(31, "wellington", "abcd1", "fixture-target")), &keys, 130).as_slice(), [Out::Miss(_)]));
        assert!(matches!(live.client(&scripts, &Payload::Json(insert(32, "minnetonka", "voum3", "fixture-target")), &keys, 140).as_slice(), [Out::Miss(_)]));
    }

    #[test]
    fn workspace_creation_replays_the_four_preflight_probes_for_the_same_live_identity() {
        // Given a workspace was created after checking the short and qualified refs locally and on origin.
        let probe = |id, repo, namespace, branch| {
            let command = format!(r#"cd "{repo}" && git -c core.quotePath=false show-ref --verify --quiet '{namespace}{branch}'"#);
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command","args":{"command":command,"resourceCommand":command,"shell":"/bin/zsh","noRcs":true}})
        };
        let insert = |id, name: &str, branch: &str| json!({
            "type":"invoke","id":id,"cmd":"plugin:sql|execute","args":{
                "query":"INSERT INTO workspaces (local_id, id, project_id, directory_name, workspace_name, active_session_id, branch, placeholder_branch_name, state, derived_status, initialization_parent_branch, intended_target_branch, hosting_server_url, workspace_path) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                "values":["workspace","workspace","project",name,null,null,branch,branch,"creating","creating","fixture-target","fixture-target","/",format!("/fixture/workspaces/{name}")]
            }
        });
        let absent = |id| json!({"type":"response","id":id,"ok":true,"result":{"code":1,"stdout":"","stderr":""}});
        let mut steps = vec![Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 }];
        let repo = "/fixture/repo";
        let namespaces = ["refs/heads/", "refs/remotes/origin/", "refs/heads/", "refs/remotes/origin/"];
        let present = |id| json!({"type":"response","id":id,"ok":true,"result":{"code":0,"stdout":"","stderr":""}});
        steps.push(frame(Dir::C2s, probe(0, repo, namespaces[0], "release")));
        steps.push(frame(Dir::S2c, present(0)));
        for (i, namespace) in namespaces.into_iter().enumerate() {
            let id = i + 1;
            let branch = if i < 2 { "bangkok" } else { "bangkok/600u4" };
            steps.push(frame(Dir::C2s, probe(id, repo, namespace, branch)));
            steps.push(frame(Dir::S2c, absent(id)));
        }
        steps.push(frame(Dir::C2s, insert(5, "bangkok", "bangkok/600u4")));
        steps.push(frame(Dir::S2c, json!({"type":"response","id":5,"ok":true,"result":[1,1]})));
        let keys = Keys::new(&RuleSet::new(vec![]), &[], Default::default()).expect("rules");
        let cassette = interactions_with_timing(&steps, &vec![0; steps.len()]).pop().expect("socket");
        let scripts = [Script::of(0, &cassette, &keys)];
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let ask = |live: &mut Session, request| live.client(&scripts, &Payload::Json(request), &keys, 100);

        // When the renderer generates a different name in that repository.
        assert!(ask(&mut live, probe(7, repo, namespaces[0], "release")).is_empty());
        assert_eq!(sent(&live.due(&scripts, 100, 300)), [present(7)]);
        assert!(matches!(ask(&mut live, probe(6, "/fixture/other", namespaces[0], "thimphu")).as_slice(), [Out::Miss(_)]));
        assert!(ask(&mut live, probe(10, repo, namespaces[0], "thimphu")).is_empty());
        assert_eq!(sent(&live.due(&scripts, 100, 300)), [absent(10)]);
        assert!(matches!(ask(&mut live, probe(11, repo, namespaces[1], "elsewhere")).as_slice(), [Out::Miss(_)]));
        assert!(matches!(ask(&mut live, insert(11, "thimphu", "thimphu/pdni2")).as_slice(), [Out::Miss(_)]));
        for (i, branch) in ["thimphu", "thimphu/pdni2", "thimphu/pdni2"].into_iter().enumerate() {
            let id = 12 + i;
            assert!(ask(&mut live, probe(id, repo, namespaces[i + 1], branch)).is_empty());
            assert_eq!(sent(&live.due(&scripts, 100, 300)), [absent(id)]);
        }

        // Then the only insert accepted is the one whose refs were just checked.
        assert!(matches!(ask(&mut live, insert(20, "thimphu", "thimphu/other")).as_slice(), [Out::Miss(_)]));
        assert!(ask(&mut live, insert(21, "thimphu", "thimphu/pdni2")).is_empty());
        assert_eq!(sent(&live.due(&scripts, 100, 300)), [json!({"type":"response","id":21,"ok":true,"result":[1,1]})]);
        assert!(matches!(ask(&mut live, probe(22, repo, namespaces[0], "elsewhere")).as_slice(), [Out::Miss(_)]));
    }

    #[test]
    fn given_a_workspace_fork_when_the_destination_name_changes_then_the_source_branch_is_preserved() {
        // Given a fork that checked its destination name in the repository before inserting the workspace.
        let probe = |id, namespace, name| {
            let command = format!(r#"cd "/fixture/repository" && git -c core.quotePath=false show-ref --verify --quiet '{namespace}{name}'"#);
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command","args":{"command":command,"resourceCommand":command}})
        };
        let insert = |id, name: &str, branch| json!({"type":"invoke","id":id,"cmd":"plugin:sql|execute","args":{
            "query":"INSERT INTO workspaces (local_id, id, project_id, directory_name, workspace_name, active_session_id, branch, placeholder_branch_name, state, derived_status, initialization_parent_branch, intended_target_branch, hosting_server_url, workspace_path) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            "values":["workspace","workspace","project",name,null,null,branch,null,"creating","creating",null,"fixture-target","/",format!("/fixture/workspaces/{name}")]
        }});
        let reply = |id, result| json!({"type":"response","id":id,"ok":true,"result":result});
        let missing = || json!({"code":1,"stdout":"","stderr":""});
        let local = "refs/heads/";
        let origin = "refs/remotes/origin/";
        let steps = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            frame(Dir::C2s, probe(1, local, "recorded")),
            frame(Dir::S2c, reply(1, missing())),
            frame(Dir::C2s, probe(2, origin, "recorded")),
            frame(Dir::S2c, reply(2, missing())),
            frame(Dir::C2s, insert(3, "recorded", "source/fixture-fork-v2")),
            frame(Dir::S2c, reply(3, json!([1,1]))),
        ];
        let keys = Keys::new(&RuleSet::new(vec![]), &[], Default::default()).expect("rules");
        let cassette = interactions_with_timing(&steps, &[0; 7]).pop().expect("socket");
        let scripts = [Script::of(0, &cassette, &keys)];
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let ask = |live: &mut Session, request| live.client(&scripts, &Payload::Json(request), &keys, 100);

        // When the new name is checked locally and on origin.
        assert!(ask(&mut live, probe(10, local, "destination")).is_empty());
        assert_eq!(sent(&live.due(&scripts, 100, 300)), [reply(10, missing())]);
        assert!(matches!(ask(&mut live, insert(11, "destination", "source/fixture-fork-v2")).as_slice(), [Out::Miss(_)]));
        assert!(ask(&mut live, probe(12, origin, "destination")).is_empty());
        assert_eq!(sent(&live.due(&scripts, 100, 300)), [reply(12, missing())]);

        // Then the same branch is accepted only for the checked destination.
        for wrong in [
            insert(13, "other", "source/fixture-fork-v2"),
            insert(14, "destination", "source/unrelated"),
        ] {
            assert!(matches!(ask(&mut live, wrong).as_slice(), [Out::Miss(_)]));
        }
        assert!(ask(&mut live, insert(15, "destination", "source/fixture-fork-v2")).is_empty());
        assert_eq!(sent(&live.due(&scripts, 100, 300)), [reply(15, json!([1,1]))]);
    }

    #[test]
    fn given_extra_outbox_reads_when_replaying_then_the_pending_row_only_appears_after_send() {
        let chat = "24b71d45-3f93-4c97-9435-c76d41472a52";
        let message = "cdbe0010-9f21-4634-ae7a-d38af363a4b2";
        let next_message = "87e9588c-89e2-4962-810d-37a635d66971";
        let read = |id| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|select", "args":{
            "query":"SELECT * FROM session_messages_outbox WHERE session_id = ? ORDER BY COALESCE(queue_order, 0) ASC, created_at ASC, message_id ASC",
            "values":[chat]
        }});
        let insert = |id, message_id, order| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|execute", "args":{
            "query":"INSERT OR IGNORE INTO session_messages_outbox (message_id, session_id, queue_order) VALUES (?, ?, ?)",
            "values":[message_id, chat, order]
        }});
        let row = |id, order| json!({"message_id":id,"session_id":chat,"queue_order":order,"state":"ready"});
        let ready = json!([row(message, 1)]);
        let both = json!([row(message, 1), row(next_message, 2)]);
        let reversed = json!([row(next_message, 0), row(message, 1)]);
        let reorder = |id| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|execute", "args":{
            "query":"UPDATE session_messages_outbox SET queue_order = ? WHERE message_id = ?",
            "values":[0,next_message]
        }});
        let reply = |id, result: Value| json!({"type":"response", "id":id, "ok":true, "result":result});
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, read(1)),
            frame(Dir::S2c, reply(1, json!([]))),
            frame(Dir::C2s, insert(2, message, 1)),
            frame(Dir::S2c, reply(2, json!([1,1]))),
            frame(Dir::C2s, read(3)),
            frame(Dir::S2c, reply(3, ready.clone())),
            frame(Dir::C2s, read(4)), frame(Dir::S2c, reply(4, ready.clone())),
            frame(Dir::C2s, insert(5, next_message, 2)), frame(Dir::S2c, reply(5, json!([1,1]))),
            frame(Dir::C2s, read(6)), frame(Dir::S2c, reply(6, both.clone())),
            frame(Dir::C2s, read(7)), frame(Dir::S2c, reply(7, both.clone())),
            frame(Dir::C2s, reorder(8)), frame(Dir::S2c, reply(8, json!([1,1]))),
            frame(Dir::C2s, read(9)), frame(Dir::S2c, reply(9, reversed.clone())),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let request = |session: &mut Session, payload| {
            assert!(session.client(&scripts, &Payload::Json(payload), &keys, 100).is_empty());
            sent(&session.due(&scripts, 100, 300))
        };

        assert_eq!(request(&mut live, read(11)), [reply(11, json!([]))]);
        assert_eq!(request(&mut live, read(12)), [reply(12, json!([]))]);
        assert_eq!(request(&mut live, insert(13, message, 1)), [reply(13, json!([1,1]))]);
        assert_eq!(request(&mut live, read(14)), [reply(14, ready.clone())]);
        assert_eq!(request(&mut live, insert(15, next_message, 2)), [reply(15, json!([1,1]))]);
        assert_eq!(request(&mut live, read(16)), [reply(16, both)]);
        assert_eq!(request(&mut live, reorder(17)), [reply(17, json!([1,1]))]);
        assert_eq!(request(&mut live, read(18)), [reply(18, reversed)]);

        // If a faster client queues the message before its first read, the previously empty snapshot is stale.
        let mut live = Session::new(0, Vec::new(), "c2".into(), 0);
        assert_eq!(request(&mut live, insert(21, message, 1)), [reply(21, json!([1,1]))]);
        assert_eq!(request(&mut live, read(22)), [reply(22, ready)]);
    }

    #[test]
    fn given_a_paused_queue_when_replaying_then_the_pause_stays_visible_until_resume() {
        // Given a queue whose pause is cleared later by the renderer.
        let chat = "24b71d45-3f93-4c97-9435-c76d41472a52";
        let read = |id| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|select", "args":{
            "query":"SELECT paused_at FROM session_messages_outbox_state WHERE session_id = ?", "values":[chat]
        }});
        let write = |id, paused: Value| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|execute", "args":{
            "query":"INSERT OR REPLACE INTO session_messages_outbox_state (session_id, paused_at, updated_at) VALUES (?, ?, ?)",
            "values":[chat, paused, "2026-12-04T11:00:00Z"]
        }});
        let reply = |id, result| json!({"type":"response", "id":id, "ok":true, "result":result});
        let paused = json!("2026-12-04T11:00:00Z");
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, read(1)), frame(Dir::S2c, reply(1, json!([]))),
            frame(Dir::C2s, write(2, paused.clone())), frame(Dir::S2c, reply(2, json!([1, 1]))),
            frame(Dir::C2s, read(3)), frame(Dir::S2c, reply(3, json!([{"paused_at":paused}]))),
            frame(Dir::C2s, write(4, Value::Null)), frame(Dir::S2c, reply(4, json!([1, 2]))),
            frame(Dir::C2s, read(5)), frame(Dir::S2c, reply(5, json!([{"paused_at":null}]))),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let mut request = |payload| {
            assert!(live.client(&scripts, &Payload::Json(payload), &keys, 100).is_empty());
            sent(&live.due(&scripts, 400, 300))
        };
        // When the renderer probes while it is still paused.
        assert_eq!(request(read(11)), [reply(11, json!([]))]);
        assert_eq!(request(write(12, paused.clone())), [reply(12, json!([1, 1]))]);
        for id in [13, 14] {
            assert_eq!(request(read(id)), [reply(id, json!([{"paused_at":paused}]))]);
        }
        // Then only the resume write clears the pause.
        assert_eq!(request(write(15, Value::Null)), [reply(15, json!([1, 2]))]);
        assert_eq!(request(read(16)), [reply(16, json!([{"paused_at":null}]))]);
    }

    #[test]
    fn given_a_workspace_rename_when_replaying_then_the_branch_probe_follows_the_rename() {
        // Given a Git branch probe before and after a recorded rename.
        let shell = |id, operation: &str| {
            let command = format!("cd \"/fixture/workspaces/macau\" && {operation}");
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command","args":{"command":command,"resourceCommand":command}})
        };
        let read = |id| shell(id, "git -c core.quotePath=false branch --show-current");
        let rename = |id| shell(id, "git branch -m 'macau/czyt2' 'macau/held-turn-start'");
        let reply = |id, stdout| json!({"type":"response","id":id,"ok":true,"result":{"code":0,"stdout":stdout}});
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, read(1)), frame(Dir::S2c, reply(1, "macau/czyt2\n")),
            frame(Dir::C2s, rename(2)), frame(Dir::S2c, reply(2, "")),
            frame(Dir::C2s, read(3)), frame(Dir::S2c, reply(3, "macau/held-turn-start\n")),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let mut request = |payload| {
            assert!(live.client(&scripts, &Payload::Json(payload), &keys, 100).is_empty());
            sent(&live.due(&scripts, 400, 300))
        };
        // When the renderer probes twice before renaming.
        assert_eq!(request(read(11)), [reply(11, "macau/czyt2\n")]);
        assert_eq!(request(read(12)), [reply(12, "macau/czyt2\n")]);
        // Then the renamed branch remains current on subsequent reads.
        assert_eq!(request(rename(13)), [reply(13, "")]);
        assert_eq!(request(read(14)), [reply(14, "macau/held-turn-start\n")]);
        assert_eq!(request(read(15)), [reply(15, "macau/held-turn-start\n")]);
    }

    #[test]
    fn given_a_queued_message_when_replaying_then_reads_follow_its_delivery_state() {
        // Given a message that is queued, sent, and put back in the queue.
        let chat = "24b71d45-3f93-4c97-9435-c76d41472a52";
        let message = "cdbe0010-9f21-4634-ae7a-d38af363a4b2";
        let read = |id| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|select", "args":{
            "query":"SELECT * FROM session_messages_outbox WHERE session_id = ? ORDER BY COALESCE(queue_order, 0) ASC, created_at ASC, message_id ASC",
            "values":[chat]
        }});
        let insert = json!({"type":"invoke", "id":1, "cmd":"plugin:sql|execute", "args":{
            "query":"INSERT OR IGNORE INTO session_messages_outbox (message_id, session_id) VALUES (?, ?)",
            "values":[message, chat]
        }});
        let update = |id, state| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|execute", "args":{
            "query": if state == "ready" {
                "UPDATE session_messages_outbox SET state = ?, send_attempt_count = ?, next_send_attempt_at = ?, last_error = ? WHERE message_id = ?"
            } else {
                "UPDATE session_messages_outbox SET state = ? WHERE message_id = ?"
            },
            "values": if state == "ready" { json!([state, 0, null, null, message]) } else { json!([state, message]) }
        }});
        let sibling = "87e9588c-89e2-4962-810d-37a635d66971";
        let mut sibling_read = read(7);
        sibling_read["args"]["values"][0] = json!(sibling);
        let row = |state| json!([{"message_id":message,"session_id":chat,"state":state}]);
        let reply = |id, result: Value| json!({"type":"response", "id":id, "ok":true, "result":result});
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, insert.clone()), frame(Dir::S2c, reply(1, json!([1, 1]))),
            frame(Dir::C2s, read(2)), frame(Dir::S2c, reply(2, row("ready"))),
            frame(Dir::C2s, update(3, "sending")), frame(Dir::S2c, reply(3, json!([1, 1]))),
            frame(Dir::C2s, read(4)), frame(Dir::S2c, reply(4, row("sending"))),
            frame(Dir::C2s, update(5, "ready")), frame(Dir::S2c, reply(5, json!([1, 1]))),
            frame(Dir::C2s, read(6)), frame(Dir::S2c, reply(6, row("ready"))),
            frame(Dir::C2s, sibling_read.clone()), frame(Dir::S2c, reply(7, json!([]))),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let mut request = |payload| {
            assert!(live.client(&scripts, &Payload::Json(payload), &keys, 100).is_empty());
            sent(&live.due(&scripts, 400, 300))
        };
        assert_eq!(request(insert), [reply(1, json!([1, 1]))]);

        // When the renderer reads twice before it writes, both reads still see the ready message.
        for id in [21, 22] {
            assert_eq!(request(read(id)), [reply(id, row("ready"))]);
        }
        // Then each chat sees only its own queue and each write advances its state.
        assert_eq!(request(sibling_read), [reply(7, json!([]))]);
        assert_eq!(request(update(23, "sending")), [reply(23, json!([1, 1]))]);
        assert_eq!(request(read(24)), [reply(24, row("sending"))]);
        assert_eq!(request(update(25, "ready")), [reply(25, json!([1, 1]))]);
        assert_eq!(request(read(26)), [reply(26, row("ready"))]);
    }

    #[test]
    fn given_a_delivered_message_when_reopening_its_chat_then_a_stale_outbox_snapshot_cannot_resurrect_it() {
        // Given
        let chat = "24b71d45-3f93-4c97-9435-c76d41472a52";
        let message = "cdbe0010-9f21-4634-ae7a-d38af363a4b2";
        let read = |id| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|select", "args":{
            "query":"SELECT * FROM session_messages_outbox WHERE session_id = ? ORDER BY COALESCE(queue_order, 0) ASC, created_at ASC, message_id ASC",
            "values":[chat]
        }});
        let insert = |id| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|execute", "args":{
            "query":"INSERT OR IGNORE INTO session_messages_outbox (message_id, session_id, queue_order) VALUES (?, ?, ?)",
            "values":[message, chat, 1]
        }});
        let delete = |id| json!({"type":"invoke", "id":id, "cmd":"plugin:sql|execute", "args":{
            "query":"DELETE FROM session_messages_outbox WHERE message_id = ?", "values":[message]
        }});
        let ready = json!([{"message_id":message,"session_id":chat,"queue_order":1,"state":"ready"}]);
        let reply = |id, result: Value| json!({"type":"response", "id":id, "ok":true, "result":result});
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, insert(1)), frame(Dir::S2c, reply(1, json!([1, 1]))),
            frame(Dir::C2s, read(2)), frame(Dir::S2c, reply(2, ready.clone())),
            frame(Dir::C2s, read(3)), frame(Dir::S2c, reply(3, ready.clone())),
            frame(Dir::C2s, delete(4)), frame(Dir::S2c, reply(4, json!([1, 1]))),
            frame(Dir::C2s, read(5)), frame(Dir::S2c, reply(5, json!([]))),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let request = |session: &mut Session, payload| {
            assert!(session.client(&scripts, &Payload::Json(payload), &keys, 100).is_empty());
            sent(&session.due(&scripts, 100, 300))
        };

        // When
        assert_eq!(request(&mut live, insert(11)), [reply(11, json!([1, 1]))]);
        assert_eq!(request(&mut live, read(12)), [reply(12, ready)]);
        assert_eq!(request(&mut live, delete(13)), [reply(13, json!([1, 1]))]);

        // Then
        assert_eq!(request(&mut live, read(14)), [reply(14, json!([]))]);
        assert_eq!(request(&mut live, read(15)), [reply(15, json!([]))]);
    }

    #[test]
    fn given_a_checkpoint_notification_when_the_first_probe_follows_it_then_replay_returns_the_existing_ref() {
        // Given a recorded checkpoint probe failed before creation and succeeded afterward.
        let checkpoint = "session-24b71d45-3f93-4c97-9435-c76d41472a52-turn-cdbe0010-9f21-4634-ae7a-d38af363a4b2-end";
        let probe = |id, repository| {
            let command = format!(r#"cd "{repository}" && git -c core.quotePath=false show-ref --verify --quiet 'refs/conductor-checkpoints/{checkpoint}'"#);
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command","args":{"command":command,"resourceCommand":command}})
        };
        let reply = |id, code| json!({"type":"response","id":id,"ok":true,"result":{"code":code,"stdout":"","stderr":""}});
        let restore = |id| {
            let command = format!("cd '/fixture/workspaces/destination' && '/fixture/bin/checkpointer.sh' restore '{checkpoint}'");
            json!({"type":"invoke","id":id,"cmd":"execute_shell_command","args":{"command":command,"resourceCommand":command}})
        };
        let line = json!({"jsonrpc":"2.0","method":"sessionEventNotification","params":{
            "id":"24b71d45-3f93-4c97-9435-c76d41472a52","event":{"type":"checkpointCreated","checkpointType":"end","checkpointId":checkpoint}
        }});
        let created = json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":line.to_string()}});
        let repo = "/fixture/workspaces/source";
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, probe(1, repo)),
            frame(Dir::S2c, reply(1, 1)),
            frame(Dir::S2c, created.clone()),
            frame(Dir::C2s, probe(2, repo)),
            frame(Dir::S2c, reply(2, 0)),
            frame(Dir::C2s, restore(4)),
            frame(Dir::S2c, reply(4, 0)),
            frame(Dir::C2s, probe(3, repo)),
            frame(Dir::S2c, reply(3, 1)),
        ]);

        // When the renderer probes during the turn, it sees the absent ref.
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        assert!(live.client(&scripts, &Payload::Json(probe(10, repo)), &keys, 100).is_empty());
        assert!(sent(&live.due(&scripts, 100, 300)).contains(&reply(10, 1)));

        // When the first probe follows the notification instead, it sees the created checkpoint.
        let mut live = Session::new(0, Vec::new(), "c2".into(), 0);
        assert_eq!(sent(&live.due(&scripts, 400, 300)), [created]);
        assert!(live.client(&scripts, &Payload::Json(probe(20, repo)), &keys, 410).is_empty());
        assert_eq!(sent(&live.due(&scripts, 710, 300)), [reply(20, 0)]);

        // A second probe before the destination restore still sees the existing source checkpoint.
        assert!(live.client(&scripts, &Payload::Json(probe(21, repo)), &keys, 720).is_empty());
        assert_eq!(sent(&live.due(&scripts, 1020, 300)), [reply(21, 0)]);

        // Then the recorded missing result is available after the restore.
        assert!(live.client(&scripts, &Payload::Json(restore(22)), &keys, 1030).is_empty());
        assert_eq!(sent(&live.due(&scripts, 1330, 300)), [reply(22, 0)]);
        assert!(live.client(&scripts, &Payload::Json(probe(23, repo)), &keys, 1340).is_empty());
        assert_eq!(sent(&live.due(&scripts, 1640, 300)), [reply(23, 1)]);
    }

    #[test]
    fn replays_the_inserted_message_under_the_live_id() {
        // Given an outbox insert followed by a read of the message it inserted.
        let recorded = "24b71d45-3f93-4c97-9435-c76d41472a52";
        let live_id = "cdbe0010-9f21-4634-ae7a-d38af363a4b2";
        let ask = |id, cmd, query, message_id| {
            json!({"type":"invoke","id":id,"cmd":cmd,"args":{"query":query,"values":[message_id]}})
        };
        let insert = |id, message_id| ask(id, "plugin:sql|execute", "INSERT OR IGNORE INTO session_messages_outbox", message_id);
        let read = |id, message_id| ask(id, "plugin:sql|select", "SELECT * FROM session_messages_outbox WHERE message_id = ?", message_id);
        let reply = |id, message_id| json!({"type":"response","id":id,"ok":true,"result":[{"message_id":message_id}]});
        let steps = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            frame(Dir::C2s, insert(1, recorded)),
            frame(Dir::S2c, json!({"type":"response","id":1,"ok":true,"result":[1,1]})),
            frame(Dir::C2s, read(2, recorded)),
            frame(Dir::S2c, reply(2, recorded)),
        ];
        let rules = RuleSet::new(vec![Rule::UuidOrdinal]);
        let keys = Keys::new(&rules, &[], Default::default()).expect("rules");
        let mut cassette = interactions(&steps).pop().expect("socket");
        cassette.input["requestBindings"] = json!([{"step":1,"path":"/args/values/0"}]);
        let scripts = [Script::of(0, &cassette, &keys)];
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        // When a new client sends the same message with its own id and reads it back.
        assert!(live.client(&scripts, &Payload::Json(insert(10, live_id)), &keys, 100).is_empty());
        live.due(&scripts, 100, 300);
        assert!(live.client(&scripts, &Payload::Json(read(20, live_id)), &keys, 110).is_empty());

        // Then the response identifies the live message, as a real database would.
        assert_eq!(sent(&live.due(&scripts, 110, 300)), [reply(20, live_id)]);
    }

    #[test]
    fn replayed_history_lookup_uses_the_ids_supplied_after_reconnect() {
        let recorded = [
            "917230e1-9c38-400a-a37b-c6599a868926",
            "917230e1-9c38-400a-a37b-c6599a868927",
            "917230e1-9c38-400a-a37b-c6599a868928",
        ];
        let live = [
            "818120b2-0d49-411b-b48c-d7600b979a37",
            "818120b2-0d49-411b-b48c-d7600b979a38",
            "818120b2-0d49-411b-b48c-d7600b979a39",
        ];
        let unrelated = "719230b3-1e50-422c-c59d-e8711b089b48";
        let lookup = |id, [message, turn, chat]: [&str; 3]| {
            let identities = json!([{"id":message,"turnId":turn}]).to_string();
            json!({"type":"invoke","id":id,"cmd":"plugin:sql|select","args":{
                "query":"WITH requested_ids AS MATERIALIZED (SELECT value FROM json_each(?)) SELECT * FROM session_messages",
                "values":[identities,chat,chat,chat,chat,chat,chat,chat]
            }})
        };
        let reply = |id, [message, turn, chat]: [&str; 3]| {
            json!({"type":"response","id":id,"ok":true,"result":[
                {"id":message,"turn_id":turn,"session_id":chat,"role":"user","content":"Fixture prompt."},
                {"id":unrelated,"role":"assistant","content":format!("Fixture text mentions {}.", recorded[0])}
            ]})
        };
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, lookup(1, recorded)),
            frame(Dir::S2c, reply(1, recorded)),
        ]);
        let mut reconnected = Session::new(0, Vec::new(), "c2".into(), 0);

        assert!(reconnected.client(&scripts, &Payload::Json(lookup(20, live)), &keys, 100).is_empty());
        assert_eq!(sent(&reconnected.due(&scripts, 100, 300)), [reply(20, live)]);
    }

    #[test]
    fn cancels_the_chat_created_by_this_replay() {
        // Given a recording that inserts a new chat and cancels it.
        let recorded_id = "24b71d45-3f93-4c97-9435-c76d41472a52";
        let live_id = "cdbe0010-9f21-4634-ae7a-d38af363a4b2";
        let other_id = "ee42100c-1995-45a5-be3b-be06ce338b77";
        let insert = |id, chat| json!({
            "type": "invoke", "id": id, "cmd": "plugin:sql|execute",
            "args": {"query": "INSERT INTO sessions (id, workspace_id, status, agent_type) VALUES (?, ?, 'idle', 'codex')", "values": [chat, "workspace"]}
        });
        let cancel = |id, chat, traceparent| {
            let line = json!({"jsonrpc":"2.0", "method":"cancel", "params":{
                "type":"cancel", "id":chat, "agentType":"codex", "cwd":"/fixture/workspace",
                "traceparent":traceparent, "expectsTerminalResponse":false, "compressLogsAfterStop":true
            }}).to_string();
            json!({"type":"invoke", "id":id, "cmd":"rpc_to_sidecar", "args":{"agent":"codex","line":line}})
        };
        let reply = |id| json!({"type":"response", "id":id, "ok":true});
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, insert(1, recorded_id)), frame(Dir::S2c, reply(1)),
            frame(Dir::C2s, cancel(2, recorded_id, "00-15151515151515151515151515151515-4242424242424242-01")),
            frame(Dir::S2c, reply(2)),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);
        let trace = "00-34343434343434343434343434343434-5656565656565656-01";

        // When the renderer inserts and cancels its generated chat under a new trace.
        assert!(matches!(live.client(&scripts, &Payload::Json(cancel(8, live_id, trace)), &keys, 90).as_slice(), [Out::Miss(_)]));
        assert!(live.client(&scripts, &Payload::Json(insert(10, live_id)), &keys, 100).is_empty());
        assert_eq!(sent(&live.due(&scripts, 100, 300)), [reply(10)]);
        assert!(live.client(&scripts, &Payload::Json(cancel(20, live_id, trace)), &keys, 110).is_empty());

        // Then only the corresponding chat receives the recorded cancellation response.
        assert_eq!(sent(&live.due(&scripts, 110, 300)), [reply(20)]);
        assert!(matches!(live.client(&scripts, &Payload::Json(cancel(30, other_id, trace)), &keys, 120).as_slice(), [Out::Miss(_)]));
        assert!(matches!(live.client(&scripts, &Payload::Json(cancel(31, recorded_id, trace)), &keys, 130).as_slice(), [Out::Miss(_)]));
    }

    #[test]
    fn replay_reads_the_live_creation_time_for_a_newly_inserted_chat() {
        // Given a recorded chat insertion and read of the empty chat.
        let recorded_chat = "00000000-0000-4000-8000-000000000101";
        let live_chat = "00000000-0000-4000-8000-000000000202";
        let recorded_time = "2026-12-04T02:57:53.144Z";
        let live_time = "2026-12-04T03:02:24.358Z";
        let insert = |id, chat, created| json!({"type":"invoke","id":id,"cmd":"plugin:sql|execute","args":{
            "db":"sqlite:conductor.db",
            "query":"INSERT INTO sessions (id, workspace_id, status, claude_session_id, last_user_message_at, last_message_at, agent_type, model, acp_config, permission_mode, codex_thinking_level, agent_personality, fast_mode, claude_effort_level, feed_offset, created_at, updated_at) SELECT ?, ?, 'idle', NULL, NULL, NULL, ?, ?, ?, ?, ?, ?, ?, ?, -1, ?, ? WHERE ? OR EXISTS (SELECT 1 FROM workspaces WHERE local_id = ?)",
            "values":[chat,"workspace","codex","gpt-5.6-sol",null,"default","high","pragmatic",0,"high",created,created,0,"workspace"]
        }});
        let read = |id, chat| json!({"type":"invoke","id":id,"cmd":"plugin:sql|select","args":{
            "db":"sqlite:conductor.db","query":"SELECT * FROM sessions WHERE (id = ?)","values":[chat]
        }});
        let other_chat = "00000000-0000-4000-8000-000000000303";
        let read_batch = |id, chat| json!({"type":"invoke","id":id,"cmd":"plugin:sql|select","args":{
            "db":"sqlite:conductor.db","query":"SELECT * FROM sessions WHERE (id IN (?,?))","values":[chat,other_chat]
        }});
        let refreshed = |id, chat, created| json!({"type":"response","id":id,"ok":true,"result":[
            {"id":chat,"workspace_id":"workspace","created_at":created,"updated_at":"2026-12-04T02:58:00Z",
             "last_message_at":"2026-12-04T02:58:00Z","title":"Codex"},
            {"id":other_chat,"workspace_id":"workspace","created_at":recorded_time,"updated_at":recorded_time,
             "last_message_at":null,"title":"Other"}
        ]});
        let ack = |id| json!({"type":"response","id":id,"ok":true,"result":[1,1]});
        let reply = |id, chat, created| json!({"type":"response","id":id,"ok":true,"result":[{
            "id":chat,"workspace_id":"workspace","created_at":created,"updated_at":created,
            "last_message_at":null,"closed_at":null,"title":recorded_time
        }]});
        let keys = Keys::new(&RuleSet::new(vec![
            Rule::UuidOrdinal, Rule::Timestamp { keys: vec![], placeholder: "<ts>".into() }
        ]), &[], Default::default()).expect("rules");
        let frames = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            frame(Dir::C2s, insert(1, recorded_chat, recorded_time)),
            frame(Dir::S2c, ack(1)),
            frame(Dir::C2s, read(2, recorded_chat)),
            frame(Dir::S2c, reply(2, recorded_chat, recorded_time)),
            frame(Dir::C2s, read_batch(3, recorded_chat)),
            frame(Dir::S2c, refreshed(3, recorded_chat, recorded_time)),
        ];
        let cassette = interactions(&frames).pop().expect("socket");
        let scripts = [Script::of(0, &cassette, &keys)];
        let mut session = Session::new(0, Vec::new(), "desktop".into(), 0);

        // When the live renderer inserts the corresponding chat and asks for its row.
        assert!(session.client(&scripts, &Payload::Json(insert(20, live_chat, live_time)), &keys, 100).is_empty());
        assert_eq!(sent(&session.due(&scripts, 100, 300)), [ack(20)]);
        assert!(session.client(&scripts, &Payload::Json(read(21, live_chat)), &keys, 200).is_empty());

        // Then the chat is dated in the live clock while its title is unmodified.
        assert_eq!(sent(&session.due(&scripts, 200, 300)), [reply(21, live_chat, live_time)]);

        // When the renderer later refreshes multiple sessions after sending a message,
        // the new order survives and the pre-existing chat keeps its recorded date.
        assert!(session.client(&scripts, &Payload::Json(read_batch(22, live_chat)), &keys, 300).is_empty());
        assert_eq!(sent(&session.due(&scripts, 300, 300)), [refreshed(22, live_chat, live_time)]);
    }

    #[test]
    fn given_a_chat_turn_when_cancelling_then_the_request_must_name_that_turn() {
        // Given a recorded chat query and its cancellation, including a cassette predating request bindings.
        let recorded = "24b71d45-3f93-4c97-9435-c76d41472a52";
        let live_id = "cdbe0010-9f21-4634-ae7a-d38af363a4b2";
        let invoke = |id, method, params| {
            let line = json!({"jsonrpc":"2.0","method":method,"params":params}).to_string();
            json!({"type":"invoke","id":id,"cmd":"rpc_to_sidecar","args":{"line":line}})
        };
        let query = |id, turn| invoke(id, "query", json!({"type":"query","id":"chat","options":{"turnId":turn}}));
        let cancel = |id, turn| invoke(id, "cancel", json!({"type":"cancel","id":"chat","turnId":turn}));
        let reply = |id| json!({"type":"response","id":id,"ok":true});
        let frames = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            frame(Dir::C2s, query(1, recorded)), frame(Dir::S2c, reply(1)),
            frame(Dir::C2s, cancel(2, recorded)), frame(Dir::S2c, reply(2)),
        ];
        let keys = Keys::new(&RuleSet::new(vec![Rule::UuidOrdinal]), &[], Default::default()).expect("rules");
        let mut cassette = interactions(&frames).pop().expect("socket");
        for legacy in [false, true] {
            if legacy { cassette.input.as_object_mut().unwrap().remove("requestBindings"); }
            let scripts = [Script::of(0, &cassette, &keys)];
            let mut session = Session::new(0, Vec::new(), "c1".into(), 0);

            // When the live client starts the query with its own turn ID.
            assert!(session.client(&scripts, &Payload::Json(query(10, live_id)), &keys, 100).is_empty());

            // Then even the original cassette ID is stale. The active turn can still be cancelled.
            assert!(matches!(session.client(&scripts, &Payload::Json(cancel(20, recorded)), &keys, 110).as_slice(), [Out::Miss(_)]));
            assert!(session.client(&scripts, &Payload::Json(cancel(21, live_id)), &keys, 120).is_empty());
        }
    }

    #[test]
    fn a_push_waits_for_all_declared_requests_instead_of_unrelated_traffic() {
        // Given a push caused by a write and an acknowledgment, with unrelated traffic between them.
        let invoke = |id, command| json!({"type":"invoke","id":id,"cmd":command,"args":{}});
        let reply = |id| json!({"type":"response","id":id,"ok":true});
        let output = json!({"type":"event","event":"data","payload":{"text":"fixture output"}});
        let steps = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            frame(Dir::C2s, invoke(1, "write")), frame(Dir::S2c, reply(1)),
            frame(Dir::C2s, invoke(2, "status")), frame(Dir::S2c, reply(2)),
            frame(Dir::C2s, invoke(3, "ack")), frame(Dir::S2c, reply(3)),
            frame(Dir::S2c, output.clone()),
        ];
        let keys = Keys::new(&RuleSet::new(vec![]), &[], Default::default()).expect("rules");
        let mut cassette = interactions(&steps).pop().expect("socket");
        cassette.input["pushDependencies"] = json!([{"step":7,"requestSteps":[1,5]}]);
        let scripts = [Script::of(0, &cassette, &keys)];
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        // When the acknowledgment arrives before the write.
        live.client(&scripts, &Payload::Json(invoke(13, "ack")), &keys, 100);
        assert!(sent(&live.due(&scripts, 1000, 300)).iter().all(|value| *value != output));
        live.client(&scripts, &Payload::Json(invoke(11, "write")), &keys, 1100);

        // Then the output is released as soon as both causes match, while status is still pending.
        assert_eq!(sent(&live.due(&scripts, 1100, 300)), [reply(11), output]);
    }

    #[test]
    fn waits_between_recorded_turn_items_without_blocking_requested_replies() {
        // Given two pushes separated by 2.5 seconds in the recording.
        let first = json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":"first item"}});
        let second = json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":"second item"}});
        let response = |id| json!({"type":"response","id":id,"ok":true});
        let invoke = |id, command| json!({"type":"invoke","id":id,"cmd":command,"args":{}});
        let steps = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            frame(Dir::C2s, invoke(1, "start")), frame(Dir::S2c, response(1)),
            frame(Dir::S2c, first.clone()), frame(Dir::S2c, second.clone()),
            frame(Dir::C2s, invoke(2, "status")), frame(Dir::S2c, response(2)),
        ];
        let keys = Keys::new(&RuleSet::new(vec![]), &[], Default::default()).expect("rules");
        let mut cassette = interactions(&steps).pop().expect("socket");
        cassette.input["pushDelays"] = json!([
            {"step":3,"afterStep":1,"ms":100},
            {"step":4,"afterStep":3,"ms":2500},
        ]);
        let scripts = [Script::of(0, &cassette, &keys)];
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        // When the renderer stays idle, neither push can precede its request.
        assert!(live.due(&scripts, 3000, 300).is_empty());
        live.client(&scripts, &Payload::Json(invoke(10, "start")), &keys, 3100);
        assert_eq!(sent(&live.due(&scripts, 3100, 300)), [response(10)]);
        live.client(&scripts, &Payload::Json(invoke(20, "status")), &keys, 3105);
        assert_eq!(sent(&live.due(&scripts, 3105, 300)), [response(20)]);
        assert!(live.due(&scripts, 3199, 300).is_empty());
        assert_eq!(sent(&live.due(&scripts, 3200, 300)), [first]);

        // Then the second push is only released at its recorded interval.
        assert!(live.due(&scripts, 5699, 300).is_empty());
        assert_eq!(sent(&live.due(&scripts, 5700, 300)), [second]);
    }

    #[test]
    fn replay_keeps_cancellation_notifications_behind_stop_even_when_idle() {
        let request = |id, name, params: Value| json!({
            "type":"invoke","id":id,"cmd":"rpc_to_sidecar",
            "args":{"line":json!({"jsonrpc":"2.0","method":name,"params":params}).to_string()}
        });
        let reply = |id| json!({"type":"response","id":id,"ok":true,"result":null});
        let event = |name, params: Value| json!({
            "type":"event","event":"rpc_from_sidecar",
            "payload":{"line":json!({"jsonrpc":"2.0","method":name,"params":params}).to_string()}
        });
        let query = |id| request(id, "query", json!({"type":"query","id":"chat-a","options":{"turnId":"turn-a"}}));
        let cancel = |id| request(id, "cancel", json!({"type":"cancel","id":"chat-a","turnId":"turn-a"}));
        let partial = event("sessionEventNotification", json!({"id":"chat-a","event":{"turnId":"turn-a","type":"agent"}}));
        let state = event("sessionStateNotification", json!({"id":"chat-a","updatedLiveState":{"error":"aborted by user"}}));
        let terminal = event("queryError", json!({"id":"chat-a","error":"aborted by user"}));
        let idle = event("sessionStatusNotification", json!({"id":"chat-a","status":"idle"}));
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, query(1)), frame(Dir::S2c, reply(1)), frame(Dir::S2c, partial.clone()),
            frame(Dir::C2s, cancel(2)), frame(Dir::S2c, reply(2)),
            frame(Dir::C2s, json!({"type":"invoke","id":3,"cmd":"unrelated_read","args":{}})),
            frame(Dir::S2c, reply(3)), frame(Dir::S2c, state.clone()),
            frame(Dir::S2c, terminal.clone()), frame(Dir::S2c, idle.clone()),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        assert!(live.client(&scripts, &Payload::Json(query(10)), &keys, 100).is_empty());
        assert_eq!(sent(&live.due(&scripts, 3000, 300)), [reply(10), partial]);

        assert!(live.client(&scripts, &Payload::Json(cancel(20)), &keys, 3100).is_empty());
        assert_eq!(sent(&live.due(&scripts, 3100, 300)), [reply(20), state, terminal, idle]);
    }

    #[test]
    fn replay_waits_for_each_chat_prompt_and_its_tool_decision() {
        let invoke = |id, frame: Value| json!({"type":"invoke","id":id,"cmd":"rpc_to_sidecar",
            "args":{"line":frame.to_string()}});
        let push = |frame: Value| json!({"type":"event","event":"rpc_from_sidecar",
            "payload":{"line":frame.to_string()}});
        let prompt = |id, turn| invoke(id, json!({"jsonrpc":"2.0","method":"query",
            "params":{"type":"query","id":"chat","options":{"turnId":turn}}}));
        let ask = |id, method| push(json!({"jsonrpc":"2.0","id":id,"method":method,
            "params":{"sessionId":"chat"}}));
        let answer = |id, request, result: Value| invoke(id, json!({"jsonrpc":"2.0","id":request,"result":result}));
        let completed = |turn| push(json!({"jsonrpc":"2.0","method":"sessionEventNotification",
            "params":{"id":"chat","event":{"turnId":turn,"type":"agent"}}}));
        let reply = |id| json!({"type":"response","id":id,"ok":true,"result":null});
        let approval = ask(40, "toolApproval");
        let question = ask(41, "askUserQuestion");
        let enter_plan = |id| invoke(id, json!({"jsonrpc":"2.0","method":"updatePermissionMode",
            "params":{"type":"update_permission_mode","id":"chat","permissionMode":"plan"}}));
        let plan_state = push(json!({"jsonrpc":"2.0","method":"sessionStateNotification",
            "params":{"id":"chat","updatedConfig":{"collaborationMode":"plan"}}}));
        let plan_entered = push(json!({"jsonrpc":"2.0","method":"enterPlanModeNotification","params":{"id":"chat"}}));
        let first = completed("one");
        let second = completed("two");
        let approval_answer = json!({"decision":"allow"});
        let question_answer = json!({"answers":["B"],"cancelled":false});
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, prompt(1, "one")), frame(Dir::S2c, reply(1)), frame(Dir::S2c, approval.clone()),
            frame(Dir::C2s, answer(2, 40, approval_answer.clone())), frame(Dir::S2c, reply(2)), frame(Dir::S2c, first.clone()),
            frame(Dir::C2s, enter_plan(5)), frame(Dir::S2c, reply(5)),
            frame(Dir::S2c, plan_state.clone()), frame(Dir::S2c, plan_entered.clone()),
            frame(Dir::C2s, prompt(3, "two")), frame(Dir::S2c, reply(3)), frame(Dir::S2c, question.clone()),
            frame(Dir::C2s, answer(4, 41, question_answer.clone())), frame(Dir::S2c, reply(4)), frame(Dir::S2c, second.clone()),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        assert!(live.due(&scripts, 3000, 300).is_empty());
        for (now, request, expected) in [
            (3100, prompt(10, "one"), vec![reply(10), approval]),
            (7100, answer(20, 40, approval_answer), vec![reply(20), first]),
            (9100, enter_plan(50), vec![reply(50), plan_state, plan_entered]),
            (11100, prompt(30, "two"), vec![reply(30), question]),
            (15100, answer(40, 41, question_answer), vec![reply(40), second]),
        ] {
            assert!(live.client(&scripts, &Payload::Json(request), &keys, now).is_empty());
            assert_eq!(sent(&live.due(&scripts, now + 1000, 300)), expected);
        }
    }

    #[test]
    fn given_a_queued_edit_when_the_client_is_idle_then_its_echo_waits_for_the_steer() {
        let steer = json!({"type":"invoke","id":1,"cmd":"rpc_to_sidecar","args":{
            "line":json!({"jsonrpc":"2.0","method":"steer","params":{
                "type":"query","id":"chat-a","prompt":"Revised.","options":{"userMessageId":"message-a"}
            }}).to_string()
        }});
        let reply = json!({"type":"response","id":1,"ok":true,"result":null});
        let echo = json!({"type":"event","event":"rpc_from_sidecar","payload":{
            "line":json!({"jsonrpc":"2.0","method":"sessionEventNotification","params":{
                "id":"chat-a","event":{"id":"message-a","turnId":"held-turn","type":"userMessage"}
            }}).to_string()
        }});
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, steer.clone()), frame(Dir::S2c, reply.clone()), frame(Dir::S2c, echo.clone()),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        assert!(live.due(&scripts, 5000, 300).is_empty());
        assert!(live.client(&scripts, &Payload::Json(steer), &keys, 6000).is_empty());
        assert_eq!(sent(&live.due(&scripts, 6000, 300)), [reply, echo]);
    }

    #[test]
    fn conductor_replays_an_invoke_and_its_channel_under_live_ids() {
        // Given Conductor's bootstrap recording with a subscription channel and a separate response.
        let invoke = |id, channel: &str| json!({
            "type": "invoke", "id": id, "cmd": "chat.history",
            "args": {"chatId": "fixture-chat", "onMessage": channel},
        });
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, invoke(8, "__CHANNEL__:12")),
            frame(Dir::S2c, json!({"type": "channel", "id": 12, "index": 0, "payload": {"text": "Fixture reply"}})),
            frame(Dir::S2c, json!({"type": "response", "id": 8, "ok": true, "result": null})),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        // When the renderer asks for the same history with different invoke and channel IDs.
        let out = live.client(&scripts, &Payload::Json(invoke(40, "__CHANNEL__:57")), &keys, 1);
        assert!(out.is_empty(), "{out:?}");

        // Then both frames use their respective live IDs and preserve the recorded order.
        assert_eq!(sent(&live.due(&scripts, 1, 300)), vec![
            json!({"type": "channel", "id": 57, "index": 0, "payload": {"text": "Fixture reply"}}),
            json!({"type": "response", "id": 40, "ok": true, "result": null}),
        ]);
    }

    #[test]
    fn conductor_replays_a_sidecar_reply_with_the_live_inner_id() {
        // Given a native invoke acknowledgement, a sidecar reply, and an unsolicited event.
        let request = |outer, inner| json!({
            "type": "invoke", "id": outer, "cmd": "rpc_to_sidecar",
            "args": {"line": json!({"jsonrpc":"2.0", "id":inner, "method":"remoteControlStop", "params":{}}).to_string()},
        });
        let ack = |outer| json!({"type":"response", "id":outer, "ok":true, "result":null});
        let event = |message: Value| json!({"type":"event", "event":"rpc_from_sidecar", "payload":{"line":message.to_string()}});
        let reply = |inner| event(json!({"jsonrpc":"2.0", "id":inner, "result":{"stopped":true}}));
        let unsolicited = event(json!({"jsonrpc":"2.0", "method":"notice", "params":{}}));
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, request(2, 10)),
            frame(Dir::S2c, ack(2)),
            frame(Dir::S2c, reply(10)),
            frame(Dir::S2c, unsolicited.clone()),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        // When replay receives the request under independent invoke and sidecar IDs.
        let out = live.client(&scripts, &Payload::Json(request(40, 57)), &keys, 1);
        assert!(out.is_empty(), "{out:?}");

        // Then only the corresponding acknowledgement and response IDs change.
        assert_eq!(sent(&live.due(&scripts, 1, 300)), [ack(40), reply(57), unsolicited]);
    }

    #[test]
    fn conductor_reopens_a_recorded_artifact_comment_using_the_live_comment_id() {
        // Given a comment registered in a recorded write and retrieved by a later read.
        let recorded_id = "00000000-0000-4000-8000-000000000101";
        let live_id = "00000000-0000-4000-8000-000000000202";
        let unrelated = "00000000-0000-4000-8000-000000000303";
        let rpc = |outer, inner, method: &str, params: Value| json!({
            "type":"invoke","id":outer,"cmd":"rpc_to_sidecar",
            "args":{"line":json!({"jsonrpc":"2.0","id":inner,"method":method,"params":params}).to_string()},
        });
        let write = |outer, inner, id: &str| rpc(outer, inner, "artifactsSetVersionComments",
            json!({"artifactId":"fixture","version":2,"comments":[{"id":id,"comment":"One"}]}));
        let read = |outer, inner| rpc(outer, inner, "artifactsReadComments", json!({"artifactId":"fixture"}));
        let ack = |outer| json!({"type":"response","id":outer,"ok":true,"result":null});
        let reply = |inner, id: &str| json!({
            "type":"event","event":"rpc_from_sidecar",
            "payload":{"line":json!({"jsonrpc":"2.0","id":inner,"result":{"comments":[
                {"id":id,"comment":"One"},{"id":unrelated,"comment":"Keep"}
            ]}}).to_string()},
        });
        let (scripts, keys) = script(vec![
            frame(Dir::C2s, write(2, 10, recorded_id)),
            frame(Dir::S2c, ack(2)),
            frame(Dir::C2s, read(3, 11)),
            frame(Dir::S2c, ack(3)),
            frame(Dir::S2c, reply(11, recorded_id)),
        ]);
        let mut live = Session::new(0, Vec::new(), "c1".into(), 0);

        // When the renderer creates its own ID and opens the comment from its attachment.
        assert!(live.client(&scripts, &Payload::Json(write(40, 57, live_id)), &keys, 1).is_empty());
        assert_eq!(sent(&live.due(&scripts, 1, 300)), [ack(40)]);
        assert!(live.client(&scripts, &Payload::Json(read(41, 58)), &keys, 2).is_empty());

        // Then the reply points to the live comment and keeps the unrelated comment unchanged.
        assert_eq!(sent(&live.due(&scripts, 2, 300)), [ack(41), reply(58, live_id)]);
    }

    fn recorded() -> (Vec<Script>, Keys) {
        script(vec![
            frame(Dir::C2s, ask("1", "subscribe", json!({"thread": "t"}))),
            frame(Dir::S2c, chunk("1", "first")),
            frame(Dir::C2s, ask("2", "send", json!({"text": "hi"}))),
            frame(Dir::S2c, exit("2")),
            frame(Dir::S2c, chunk("1", "pushed after send")),
            frame(Dir::S2c, exit("1")),
        ])
    }

    #[test]
    fn given_a_second_run_with_other_request_ids_when_it_asks_then_the_recorded_replies_come_back_under_its_own_ids() {
        // Given
        let (scripts, keys) = recorded();
        let mut session = Session::new(0, Vec::new(), "c1".into(), 0);

        // When
        let mut out = session.client(&scripts, &Payload::Json(ask("41", "subscribe", json!({"thread": "t"}))), &keys, 0);
        out.extend(session.due(&scripts, 0, 300));
        out.extend(session.client(&scripts, &Payload::Json(ask("42", "send", json!({"text": "hi"}))), &keys, 1));
        out.extend(session.due(&scripts, 1, 300));

        // Then
        assert_eq!(sent(&out), [chunk("41", "first"), exit("42"), chunk("41", "pushed after send"), exit("41")]);
    }

    #[test]
    fn given_a_reply_recorded_after_another_request_when_the_client_has_not_made_it_then_the_reply_waits_until_the_client_is_quiet() {
        // Given
        let (scripts, keys) = recorded();
        let mut session = Session::new(0, Vec::new(), "c1".into(), 0);
        session.client(&scripts, &Payload::Json(ask("7", "subscribe", json!({"thread": "t"}))), &keys, 0);

        // When
        let at_once = session.due(&scripts, 10, 300);
        let once_quiet = session.due(&scripts, 400, 300);

        // Then
        assert_eq!(sent(&at_once), [chunk("7", "first")]);
        assert_eq!(sent(&once_quiet), [chunk("7", "pushed after send"), exit("7")]);
    }

    #[test]
    fn given_a_request_the_recording_does_not_have_when_it_arrives_then_the_mismatch_names_the_method_and_the_nearest_recording() {
        // Given
        let (scripts, keys) = recorded();
        let mut session = Session::new(0, Vec::new(), "c9".into(), 0);

        // When
        let changed = session.client(&scripts, &Payload::Json(ask("1", "send", json!({"text": "bye"}))), &keys, 0);
        let unknown = session.client(&scripts, &Payload::Json(ask("2", "delete", json!({}))), &keys, 0);

        // Then
        let Out::Miss(first) = &changed[0] else { panic!("{changed:?}") };
        assert_eq!((first.what.as_str(), first.connection.as_deref()), ("send", Some("c9")));
        let near = first.nearest.as_ref().expect("a nearest recording");
        assert_eq!((near.cassette.as_str(), near.step, near.diff[0].path.as_str()), ("interactions.jsonl:1", Some(3), "payload.text"));
        let Out::Miss(second) = &unknown[0] else { panic!("{unknown:?}") };
        assert_eq!((second.reason.as_str(), second.nearest.is_none()), ("the recording has no request of this method", true));
    }

    #[test]
    fn given_the_same_request_again_when_its_recording_is_used_up_then_it_is_answered_again_and_counted_as_reused() {
        // Given
        let (scripts, keys) = recorded();
        let mut session = Session::new(0, Vec::new(), "c1".into(), 0);
        let send = |id: &str| Payload::Json(ask(id, "send", json!({"text": "hi"})));

        // When
        session.client(&scripts, &send("1"), &keys, 0);
        session.client(&scripts, &send("2"), &keys, 0);
        let out = session.due(&scripts, 1000, 300);

        // Then
        assert_eq!(sent(&out), [exit("1"), exit("2")]);
        assert_eq!((session.matched, session.reused), (2, 1));
    }

    #[test]
    fn given_a_ping_and_an_interrupt_when_they_arrive_then_the_ping_is_answered_and_the_stream_stops() {
        // Given
        let (scripts, keys) = recorded();
        let mut session = Session::new(0, Vec::new(), "c1".into(), 0);
        session.client(&scripts, &Payload::Json(ask("5", "subscribe", json!({"thread": "t"}))), &keys, 0);

        // When
        let pong = session.client(&scripts, &Payload::Json(json!({"_tag": "Ping"})), &keys, 0);
        session.client(&scripts, &Payload::Json(json!({"_tag": "Interrupt", "requestId": "5"})), &keys, 0);
        let after = session.due(&scripts, 1000, 300);

        // Then
        assert_eq!(sent(&pong), [json!({"_tag": "Pong"})]);
        assert_eq!(sent(&after), Vec::<Value>::new());
    }

    #[test]
    fn given_a_socket_whose_replies_name_no_request_when_replayed_then_it_is_a_strict_script() {
        // Given
        let (scripts, keys) = script(vec![frame(Dir::S2c, json!({"hello": 1})), frame(Dir::C2s, json!({"say": "a"})), frame(Dir::S2c, json!({"said": "a"}))]);
        let mut session = Session::new(0, Vec::new(), "c1".into(), 0);

        // When
        let hello = session.due(&scripts, 0, 300);
        let wrong = session.client(&scripts, &Payload::Json(json!({"say": "b"})), &keys, 0);
        let right = session.client(&scripts, &Payload::Json(json!({"say": "a"})), &keys, 0);
        let reply = session.due(&scripts, 0, 300);

        // Then
        assert_eq!(sent(&hello), [json!({"hello": 1})]);
        assert!(matches!(wrong[0], Out::Miss(_)) && right.is_empty());
        assert_eq!(sent(&reply), [json!({"said": "a"})]);
    }
}
