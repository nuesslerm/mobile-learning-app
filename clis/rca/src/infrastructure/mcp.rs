use agent_api_agent::{
    CreateParams, FinishReason, Role, StartParams, ThreadEvent, ThreadView, TranscriptItem,
    TranscriptResult, THREAD_CREATE, THREAD_SUBSCRIBE, THREAD_TRANSCRIPT, TURN_INTERRUPT,
    TURN_START,
};
use agent_api_client::{Client, Config, Subscribe};
use agent_api_proto::thread_topic;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::thread;
use std::time::{Duration, Instant};
use wf_kit::args::{parse_spec, Positional, Spec};

const START: &str = "rca_start_turn";
const FOLLOW: &str = "rca_follow_turn";
const INTERRUPT: &str = "rca_interrupt_turn";
const LATEST_PROTOCOL: &str = "2025-11-25";
const FOLLOW_LIMIT: Duration = Duration::from_secs(30 * 60);

pub(crate) fn run(args: &[String]) -> Option<i32> {
    let args = parse_spec(
        args,
        &Spec {
            values: &["url", "secret-env"],
            positional: Positional::None,
            ..Spec::NONE
        },
    )?;
    let Some(url) = args.val("url").filter(|url| url.starts_with("ws://")) else {
        wf_kit::wf_err!("wf rca mcp: --url needs a ws:// origin");
        return Some(2);
    };
    let Some(secret_env) = args.val("secret-env").filter(|name| !name.is_empty()) else {
        wf_kit::wf_err!("wf rca mcp: --secret-env needs the name of the environment variable holding the RCA device bearer");
        return Some(2);
    };
    let Some(bearer) = std::env::var(secret_env)
        .ok()
        .filter(|bearer| !bearer.trim().is_empty())
    else {
        wf_kit::wf_err!("wf rca mcp: the named environment variable needs an RCA device bearer");
        return Some(2);
    };
    serve(io::stdin().lock(), &Config::new(url, bearer));
    Some(0)
}

fn send(frame: Value) {
    let mut output = io::stdout().lock();
    if writeln!(output, "{frame}").is_ok() {
        let _ = output.flush();
    }
}

fn result(id: &Value, value: Value) {
    send(json!({"jsonrpc":"2.0","id":id,"result":value}));
}

fn error(id: &Value, code: i32, message: &str) {
    send(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}));
}

fn serve(input: impl BufRead, config: &Config) {
    for line in input.lines().map_while(Result::ok) {
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            error(&Value::Null, -32700, "Invalid JSON");
            continue;
        };
        let Some(id) = request.get("id") else {
            continue;
        };
        let params = &request["params"];
        match request["method"].as_str() {
            Some("initialize") => {
                let protocol = match params["protocolVersion"].as_str() {
                    Some(
                        version @ ("2024-11-05" | "2025-03-26" | "2025-06-18" | LATEST_PROTOCOL),
                    ) => version,
                    _ => LATEST_PROTOCOL,
                };
                result(
                    id,
                    json!({"protocolVersion":protocol,"capabilities":{"tools":{}},"serverInfo":{"name":"wf-rca","version":env!("CARGO_PKG_VERSION")}}),
                );
            }
            Some("ping") => result(id, json!({})),
            Some("tools/list") => result(id, tools()),
            Some("tools/call") => {
                let (id, params, config) = (id.clone(), params.clone(), config.clone());
                thread::spawn(move || {
                    let response = match call_tool(&config, &params) {
                        Ok((message, structured)) => json!({
                            "content":[{"type":"text","text":message}],
                            "isError":structured["reason"] == "failed",
                            "structuredContent":structured
                        }),
                        Err(why) => json!({"content":[{"type":"text","text":why}],"isError":true}),
                    };
                    result(&id, response);
                });
            }
            _ => error(id, -32601, "Method not found"),
        }
    }
}

fn tools() -> Value {
    let text = json!({"type":"string","minLength":1});
    let turn = json!({"thread":text,"turn":text});
    json!({"tools":[
        {
            "name":START,
            "description":"Start a turn in an attached RCA workspace. Omit thread to create one.",
            "inputSchema":{"type":"object","properties":{"thread":text,"workspace":text,"driver":text,"model":text,"prompt":text},"required":["workspace","driver","prompt"],"additionalProperties":false}
        },
        {
            "name":FOLLOW,
            "description":"Follow a turn and return its final text. Provide after_seq to resume progress from a prior subscription.",
            "inputSchema":{"type":"object","properties":{"thread":text,"turn":text,"after_seq":{"type":"integer","minimum":0}},"required":["thread","turn"],"additionalProperties":false}
        },
        {
            "name":INTERRUPT,
            "description":"Interrupt the named RCA turn.",
            "inputSchema":{"type":"object","properties":turn,"required":["thread","turn"],"additionalProperties":false}
        }
    ]})
}

fn call_tool(config: &Config, params: &Value) -> Result<(String, Value), String> {
    let arguments = &params["arguments"];
    let mut client = Client::connect(config.clone()).map_err(|why| why.to_string())?;
    match params["name"].as_str() {
        Some(START) => {
            let value = start(&mut client, arguments.clone())?;
            Ok((value.to_string(), value))
        }
        Some(FOLLOW) => follow(&mut client, arguments, &params["_meta"]["progressToken"]),
        Some(INTERRUPT) => {
            let (thread, turn) = turn(arguments)?;
            let value = client
                .call(TURN_INTERRUPT, json!({"thread":thread,"turn":turn}))
                .map_err(|why| why.to_string())?;
            Ok((value.to_string(), value))
        }
        _ => Err("Unknown RCA tool".into()),
    }
}

fn start(client: &mut Client, mut arguments: Value) -> Result<Value, String> {
    if !arguments.is_object() {
        return Err("Turn arguments must be an object".into());
    }
    let create_thread = arguments.get("thread").is_none();
    if create_thread {
        arguments["thread"] = json!("new");
    }
    let mut start = StartParams::parse(&arguments).map_err(|why| why.0)?;
    if create_thread {
        let create = CreateParams {
            workspace: Some(start.workspace.clone()),
            driver: Some(start.driver.clone()),
            model: start.model.clone(),
            ..Default::default()
        };
        let answer = client
            .call(THREAD_CREATE, create.to_value())
            .map_err(|why| why.to_string())?;
        start.thread = ThreadView::from_result(&answer)
            .map_err(|why| why.to_string())?
            .id;
    }
    client
        .call(TURN_START, start.to_value())
        .map_err(|why| why.to_string())
}

fn turn(arguments: &Value) -> Result<(&str, &str), String> {
    let thread = arguments["thread"]
        .as_str()
        .filter(|value| !value.trim().is_empty())
        .ok_or("thread is required")?;
    let turn = arguments["turn"]
        .as_str()
        .filter(|value| !value.trim().is_empty())
        .ok_or("turn is required")?;
    Ok((thread, turn))
}

fn follow(
    client: &mut Client,
    arguments: &Value,
    progress_token: &Value,
) -> Result<(String, Value), String> {
    let (thread, turn) = turn(arguments)?;
    let mut after_seq = arguments.get("after_seq").map_or(Ok(0), |value| {
        value
            .as_u64()
            .ok_or("after_seq must be a nonnegative integer")
    })?;
    let subscribe = Subscribe::new(
        thread_topic(thread),
        THREAD_SUBSCRIBE,
        json!({"thread":thread,"after_seq":after_seq}),
        "after_seq",
    );
    client.subscribe(subscribe).map_err(|why| why.to_string())?;
    let deadline = Instant::now() + FOLLOW_LIMIT;
    while Instant::now() < deadline {
        let event = client
            .next_event(Duration::from_secs(1))
            .map_err(|why| format!("RCA follow stopped at after_seq={after_seq}: {why}"))?;
        let Some(event) = event else { continue };
        after_seq = event.seq;
        if event.turn.as_deref() != Some(turn) {
            continue;
        }
        match ThreadEvent::from_event(&event) {
            Ok(ThreadEvent::TurnFinished { reason, .. }) => {
                return finished(client, thread, turn, after_seq, reason)
            }
            Ok(
                ThreadEvent::MessageDelta {
                    role: Role::Assistant,
                    text,
                    ..
                }
                | ThreadEvent::ToolOutput { data: text, .. },
            ) if progress_token.is_string() || progress_token.is_number() => {
                send(
                    json!({"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":progress_token,"progress":after_seq,"message":text}}),
                );
            }
            _ => {}
        }
    }
    Err(format!(
        "Turn still running; follow again with after_seq={after_seq}"
    ))
}

fn finished(
    client: &mut Client,
    thread: &str,
    turn: &str,
    last_seq: u64,
    reason: FinishReason,
) -> Result<(String, Value), String> {
    let answer = client
        .call(THREAD_TRANSCRIPT, json!({"thread":thread}))
        .map_err(|why| why.to_string())?;
    let transcript: TranscriptResult =
        serde_json::from_value(answer).map_err(|why| why.to_string())?;
    let text = transcript
        .items
        .into_iter()
        .filter_map(|item| match item {
            TranscriptItem::Message {
                turn: item_turn,
                role: Role::Assistant,
                text,
                ..
            } if item_turn.as_deref() == Some(turn) => Some(text),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let result =
        json!({"thread":thread,"turn":turn,"last_seq":last_seq,"reason":reason,"text":text});
    let message = if text.is_empty() {
        format!("RCA turn finished: {}", result["reason"])
    } else {
        text
    };
    Ok((message, result))
}
