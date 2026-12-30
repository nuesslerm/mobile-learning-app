use crate::infrastructure::{
    rca::Rca,
    state::{Store, Track},
    stream,
};
use crate::application::mapper::{Mapped, Mapper};
use crate::application::ports::{State as MapperState, Write};
use crate::domain::{
    operation::{classify, Operation},
    setup::CheckoutScript,
};
use agent_api_client::{Client, Config};
use axum::{
    body::Bytes,
    extract::{
        ws::{Message, WebSocket},
        State, WebSocketUpgrade,
    },
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet, VecDeque}, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    net::TcpStream,
    sync::{mpsc, Semaphore},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message as NativeMessage},
    MaybeTlsStream, WebSocketStream,
};
use tracing::Instrument;

pub struct Settings {
    pub native: SocketAddr,
    pub native_bearer: Option<HeaderValue>,
    pub rca: Config,
    pub database: PathBuf,
    pub project: String,
    pub repository: String,
}

struct Gateway {
    settings: Settings,
    session: Arc<Semaphore>,
}

pub fn router(settings: Settings) -> Result<Router, String> {
    Store::open(&settings.database)?;
    let shared = Arc::new(Gateway {
        settings,
        session: Arc::new(Semaphore::new(1)),
    });
    Ok(Router::new()
        .route("/v1/health", get(native_http))
        .route("/v1/shutdown", post(native_http))
        .route("/v1/events", get(upgrade))
        .with_state(shared))
}

async fn native_http(
    State(gateway): State<Arc<Gateway>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut request = cli_http::Request::new(
        method.as_str(),
        &format!("http://{}{}", gateway.settings.native, uri.path()),
    )
    .via(cli_http::Via::Direct)
    .body(body.to_vec());
    for (name, value) in [
        (header::AUTHORIZATION, gateway.authorization(&headers)),
        (
            header::CONTENT_TYPE,
            headers.get(header::CONTENT_TYPE).cloned(),
        ),
    ] {
        if let Some(value) = value.as_ref().and_then(|v| v.to_str().ok()) {
            request = request.header(name.as_str(), value);
        }
    }
    match tokio::task::spawn_blocking(move || request.send()).await {
        Ok(Ok(reply)) => {
            let mut response = Response::builder()
                .status(StatusCode::from_u16(reply.status).unwrap_or(StatusCode::BAD_GATEWAY));
            if let Some(content_type) = reply.header("content-type") {
                response = response.header(header::CONTENT_TYPE, content_type);
            }
            response
                .body(reply.body.into())
                .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
        }
        _ => StatusCode::BAD_GATEWAY.into_response(),
    }
}

type Native = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn upgrade(
    State(gateway): State<Arc<Gateway>>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let Ok(permit) = gateway.session.clone().try_acquire_owned() else {
        return StatusCode::CONFLICT.into_response();
    };
    let Ok(mut request) =
        format!("ws://{}/v1/events", gateway.settings.native).into_client_request()
    else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    if let Some(auth) = gateway.authorization(&headers) {
        request.headers_mut().insert(header::AUTHORIZATION, auth);
    }
    let upstream = tokio::time::timeout(Duration::from_secs(5), connect_async(request).instrument(tracing::info_span!("socket.connect", network.peer.address = %gateway.settings.native))).await;
    let Ok(Ok((native, _))) = upstream else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    upgrade.on_upgrade(move |socket| async move {
        let _permit = permit;
        if let Err(error) = relay(gateway, socket, native).await {
            tracing::warn!(%error, "conductor.gateway.disconnected");
        }
    })
}

enum Action {
    Forward,
    ForwardSetup(Value),
    Reply(Value),
    SidecarReply(i64, Value),
    Follow(Track),
    AfterDecline(Track),
}

impl Gateway {
    fn authorization(&self, headers: &HeaderMap) -> Option<HeaderValue> {
        self.settings
            .native_bearer
            .clone()
            .or_else(|| headers.get(header::AUTHORIZATION).cloned())
    }

    fn invoke(&self, frame: &Value) -> Result<Action, String> {
        let operation = classify(frame)?;
        if matches!(operation, Operation::Native) {
            if let Some(script) = CheckoutScript::parse(frame) {
                let store = Store::open(&self.settings.database)?;
                if let Some(head) = store.checkout_head(
                    &self.settings.repository,
                    script.path,
                    script.branch,
                    script.head,
                )? {
                    let verified = script.verify_checkout(frame, &head).ok_or("Invalid RCA checkout commit")?;
                    return Ok(Action::ForwardSetup(verified));
                }
            }
            return Ok(Action::Forward);
        }
        let mut store = Store::open(&self.settings.database)?;
        let native_fallback = match &operation {
            Operation::RenameChat { chat, .. } => Some(*chat),
            Operation::Cancel { chat, .. } | Operation::Steer { chat, .. }
            | Operation::ContextUsage { chat, .. } => Some(chat.as_str()),
            _ => None,
        };
        if let Some(chat) = native_fallback {
            if store.result(Write::Chat, chat)?.is_none() {
                return Ok(Action::Forward);
            }
        }
        let turn = if let Operation::Turn {
            chat,
            turn,
            user_message,
            ..
        } = &operation
        {
            if let Some(track) = store
                .tracks()?
                .into_iter()
                .find(|track| track.chat == *chat && track.turn != *turn)
            {
                if store.plan_declined(&track)? {
                    return Ok(Action::AfterDecline(track));
                }
                return Err("The last Conductor turn is still being delivered".into());
            }
            Some((chat.clone(), turn.clone(), user_message.clone()))
        } else {
            None
        };
        let mut agent =
            Rca(Client::connect(self.settings.rca.clone()).map_err(|error| error.to_string())?);
        let mut mapper = Mapper {
            agent: &mut agent,
            state: &mut store,
            project: &self.settings.project,
            repository: &self.settings.repository,
        };
        match mapper.handle(operation)? {
            Mapped::Forward => Ok(Action::Forward),
            Mapped::Reply(result) => Ok(Action::Reply(result)),
            Mapped::SidecarReply(id, result) => Ok(Action::SidecarReply(id, result)),
            Mapped::Turn { thread, rca_turn } => {
                let (chat, turn, user_message) = turn.ok_or("Missing Conductor turn identity")?;
                let track = Track {
                    chat,
                    turn,
                    user_message,
                    thread,
                    rca_turn,
                };
                if store.track(&track)? {
                    Ok(Action::Follow(track))
                } else {
                    Ok(Action::Reply(Value::Null))
                }
            }
        }
    }
}

fn start(
    gateway: &Gateway,
    store: &Store,
    track: Track,
    active: &mut HashSet<(String, String)>,
    tx: &mpsc::Sender<Result<stream::Delivery, String>>,
) -> Result<(), String> {
    let cursor = store.cursor(&track.chat)?;
    if active.insert((track.chat.clone(), track.turn.clone())) {
        let presentation = store.turn_presentation(&track.turn)?;
        stream::follow(
            gateway.settings.rca.clone(),
            track,
            cursor,
            presentation,
            tx.clone(),
        );
    }
    Ok(())
}

async fn relay(
    gateway: Arc<Gateway>,
    mut socket: WebSocket,
    mut native: Native,
) -> Result<(), String> {
    let mut store = Store::open(&gateway.settings.database)?;
    let (tx, mut rx) = mpsc::channel(32);
    let mut active = HashSet::new();
    let mut deferred = HashMap::new();
    let mut ready = VecDeque::new();
    for track in store.tracks()? {
        start(&gateway, &store, track, &mut active, &tx)?;
    }
    for request in store.pending_requests()? {
        send(&mut socket, request).await?;
    }
    loop {
        tokio::select! {
            incoming = async {
                match ready.pop_front() {
                    Some(message) => Some(Ok(message)),
                    None => socket.recv().await,
                }
            } => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let value: Value = serde_json::from_str(text.as_str()).map_err(error)?;
                    let id = value["id"].clone();
                    let endpoint = gateway.clone();
                    let result = tokio::task::spawn_blocking(move || endpoint.invoke(&value)).await.map_err(error)?;
                    match result {
                        Ok(Action::Forward) => native.send(NativeMessage::Text(text.to_string().into())).await.map_err(error)?,
                        Ok(Action::ForwardSetup(frame)) => native.send(NativeMessage::Text(frame.to_string().into())).await.map_err(error)?,
                        Ok(Action::Reply(result)) => send(&mut socket, json!({"type":"response","id":id,"ok":true,"result":result})).await?,
                        Ok(Action::SidecarReply(rpc_id, result)) => {
                            send(&mut socket, json!({"type":"response","id":id,"ok":true,"result":null})).await?;
                            let line = json!({"jsonrpc":"2.0","id":rpc_id,"result":result}).to_string();
                            send(&mut socket, json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":line}})).await?;
                        }
                        Ok(Action::Follow(track)) => {
                            send(&mut socket, json!({"type":"response","id":id,"ok":true,"result":null})).await?;
                            start(&gateway, &store, track, &mut active, &tx)?;
                        }
                        Ok(Action::AfterDecline(track)) => {
                            let key = (track.chat, track.turn);
                            match deferred.entry(key) {
                                std::collections::hash_map::Entry::Vacant(slot) => { slot.insert(Message::Text(text)); }
                                std::collections::hash_map::Entry::Occupied(_) => {
                                    send(&mut socket, json!({"type":"response","id":id,"ok":false,
                                        "error":"Conductor plan feedback is already waiting for delivery"})).await?;
                                }
                            }
                        }
                        Err(message) => send(&mut socket, json!({"type":"response","id":id,"ok":false,"error":message})).await?,
                    }
                }
                Some(Ok(Message::Binary(bytes))) => native.send(NativeMessage::Binary(bytes)).await.map_err(error)?,
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Err(err)) => return Err(error(err)),
                _ => break,
            },
            incoming = native.next() => match incoming {
                Some(Ok(NativeMessage::Text(text))) => socket.send(Message::Text(text.to_string().into())).await.map_err(error)?,
                Some(Ok(NativeMessage::Binary(bytes))) => socket.send(Message::Binary(bytes)).await.map_err(error)?,
                Some(Ok(NativeMessage::Ping(_) | NativeMessage::Pong(_) | NativeMessage::Frame(_))) => {}
                Some(Err(err)) => return Err(error(err)),
                _ => break,
            },
            Some(delivery) = rx.recv() => {
                let delivery = delivery?;
                if delivery.seq > store.cursor(&delivery.track.chat)? {
                    for (seq, request) in delivery.requests {
                        match request {
                            stream::RequestUpdate::Opened { key, method, params } => {
                                if let Some(frame) = store.open_request(&delivery.track, seq, &key, method, &params)? {
                                    if method == "exitPlanMode" {
                                        let plan = params["toolInput"]["plan"].as_str().ok_or("Missing Codex proposal")?;
                                        send(&mut socket, crate::domain::wire::plan_state(&delivery.track.chat, Some(plan))).await?;
                                    }
                                    send(&mut socket, frame).await?;
                                }
                            }
                            stream::RequestUpdate::Answered(key) => {
                                store.close_request(&delivery.track, &key)?;
                            }
                        }
                    }
                    for frame in delivery.frames { send(&mut socket, frame).await?; }
                    store.delivered(&delivery.track, delivery.seq, delivery.finished)?;
                }
                if delivery.finished {
                    let key = (delivery.track.chat, delivery.track.turn);
                    active.remove(&key);
                    ready.extend(deferred.remove(&key));
                }
            }
        }
    }
    native.close(None).await.map_err(error)
}

async fn send(socket: &mut WebSocket, message: Value) -> Result<(), String> {
    socket
        .send(Message::Text(message.to_string().into()))
        .await
        .map_err(error)
}

fn error(value: impl std::fmt::Display) -> String {
    value.to_string()
}
