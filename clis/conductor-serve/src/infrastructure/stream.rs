use super::state::{Track, TurnPresentation};
use crate::domain::wire::{command_approval, plan_state, question_request, NotificationOrder, TurnIdentity};
use agent_api_agent::{SubscribeParams, THREAD_SUBSCRIBE};
use agent_api_client::{Client, Config, Subscribe};
use agent_api_proto::thread_topic;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::mpsc::Sender;

pub enum RequestUpdate {
    Opened { key: String, method: &'static str, params: Value },
    Answered(String),
}

pub struct Delivery {
    pub track: Track,
    pub seq: u64,
    pub finished: bool,
    pub frames: Vec<Value>,
    pub requests: Vec<(u64, RequestUpdate)>,
}

pub fn follow(
    config: Config,
    track: Track,
    after: u64,
    presentation: TurnPresentation,
    output: Sender<Result<Delivery, String>>,
) {
    tokio::task::spawn_blocking(move || {
        if let Err(error) = read(config, track, after, &presentation, &output) {
            let _ = output.blocking_send(Err(error));
        }
    });
}

fn read(
    config: Config,
    track: Track,
    after: u64,
    presentation: &TurnPresentation,
    output: &Sender<Result<Delivery, String>>,
) -> Result<(), String> {
    if output.is_closed() {
        return Ok(());
    }
    let mut client = Client::connect(config).map_err(|e| e.to_string())?;
    let params = SubscribeParams {
        thread: track.thread.clone(),
        // Replay one event so a reconnect between reordered frames can reproduce their order.
        after_seq: after.saturating_sub(1),
    };
    client
        .subscribe(Subscribe::new(
            thread_topic(&track.thread),
            THREAD_SUBSCRIBE,
            params.to_value(),
            "after_seq",
        ))
        .map_err(|e| e.to_string())?;
    let identity = TurnIdentity {
        chat: &track.chat,
        turn: &track.turn,
        user_message: &track.user_message,
        config: presentation.config.as_ref(),
        provider_events: presentation.provider_events,
    };
    let mut ordering = NotificationOrder::default();
    let mut pending_terminal: Option<Delivery> = None;
    while !output.is_closed() {
        let Some(event) = client
            .next_event(Duration::from_millis(100))
            .map_err(|e| e.to_string())?
        else {
            continue;
        };
        if event.turn.as_deref() != Some(&track.rca_turn) {
            continue;
        }
        let finishes_turn = event.kind == "turn.finished";
        let mut terminal_status = identity.terminal_status(&event)?;
        let ordered = ordering.order(event);
        let final_sequence = ordered.iter().flatten().next_back().map(|event| event.seq);
        for event in ordered
            .into_iter()
            .flatten()
            .filter(|event| event.seq > after)
        {
            let finished = finishes_turn && final_sequence == Some(event.seq);
            let request = match event.kind.as_str() {
                "approval.requested" if presentation.provider_events => {
                    event.data["approval"].as_str().and_then(|approval| {
                        let args = &event.data["args"];
                        let tool = event.data["tool"].as_str()?;
                        if tool == "ExitPlanMode" && approval.starts_with("codex-plan:") {
                            let plan = args["plan"].as_str()?;
                            return Some(RequestUpdate::Opened { key: approval.into(), method: "exitPlanMode",
                                params: serde_json::json!({"sessionId":track.chat,"toolInput":{"plan":plan}}) });
                        }
                        let params = if presentation.config.as_ref().is_some_and(|config| config["provider"] == "claude") {
                            serde_json::json!({
                                "sessionId":track.chat,"toolUseId":approval,"toolName":tool,"toolInput":args
                            })
                        } else if tool == "command" {
                            command_approval(&track.chat, approval, args)?
                        } else {
                            return None;
                        };
                        Some(RequestUpdate::Opened { key: approval.into(), method: "toolApproval", params })
                    })
                }
                "input.requested" if presentation.provider_events => {
                    event.data["request"].as_str().and_then(|key| {
                        question_request(&track.chat, &event.data["questions"]).map(|params| {
                            RequestUpdate::Opened { key: key.into(), method: "askUserQuestion", params }
                        })
                    })
                }
                "approval.answered" => event.data["approval"].as_str()
                    .map(|key| RequestUpdate::Answered(key.into())),
                "input.answered" | "input.dismissed" => event.data["request"].as_str()
                    .map(|key| RequestUpdate::Answered(key.into())),
                _ => None,
            };
            let mut frames = match identity.interruption(&event)? {
                Some(frames) => Vec::from(frames),
                None => identity.project(&event)?.into_iter().collect(),
            };
            frames.extend(identity.working_status(&event)?.into_iter().flatten());
            if matches!(&request, Some(RequestUpdate::Answered(key)) if key.starts_with("codex-plan:")) {
                frames.push(plan_state(&track.chat, None));
            }
            if finished {
                frames.extend(terminal_status.take().into_iter().flatten());
            }
            let exposes_claude_retry = presentation.provider_events
                && event.kind == "turn.provider_event"
                && event.data["provider"] == "claudeAgent"
                && event.data["event"]["type"] == "result"
                && event.data["event"]["is_error"] == true;
            let mut delivery = Delivery {
                track: track.clone(),
                seq: event.seq,
                finished,
                frames,
                requests: request.into_iter().map(|request| (event.seq, request)).collect(),
            };
            // The error card exposes Retry. Deliver it only when the old turn has settled.
            if let Some(mut pending) = pending_terminal.take() {
                pending.frames.append(&mut delivery.frames);
                pending.requests.append(&mut delivery.requests);
                delivery.frames = pending.frames;
                delivery.requests = pending.requests;
                if !finished {
                    pending_terminal = Some(delivery);
                    continue;
                }
            } else if exposes_claude_retry && !finished {
                pending_terminal = Some(delivery);
                continue;
            }
            if output.blocking_send(Ok(delivery)).is_err() || finished {
                return Ok(());
            }
        }
    }
    Ok(())
}
