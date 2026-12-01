use super::state::{Track, TurnPresentation};
use crate::domain::wire::{NotificationOrder, TurnIdentity};
use agent_api_agent::{SubscribeParams, THREAD_SUBSCRIBE};
use agent_api_client::{Client, Config, Subscribe};
use agent_api_proto::thread_topic;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::mpsc::Sender;

pub struct Delivery {
    pub track: Track,
    pub seq: u64,
    pub finished: bool,
    pub frames: Vec<Value>,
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
        let ordered = ordering.order(event);
        let final_sequence = ordered.iter().flatten().next_back().map(|event| event.seq);
        for event in ordered
            .into_iter()
            .flatten()
            .filter(|event| event.seq > after)
        {
            let finished = finishes_turn && final_sequence == Some(event.seq);
            let frames = match identity.interruption(&event)? {
                Some(frames) => Vec::from(frames),
                None => identity.project(&event)?.into_iter().collect(),
            };
            if output
                .blocking_send(Ok(Delivery {
                    track: track.clone(),
                    seq: event.seq,
                    finished,
                    frames,
                }))
                .is_err()
                || finished
            {
                return Ok(());
            }
        }
    }
    Ok(())
}
