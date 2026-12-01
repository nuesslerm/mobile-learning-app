use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::thread;
use tungstenite::handshake::server::{Request, Response};
use tungstenite::{accept_hdr, Message, WebSocket};

#[allow(clippy::result_large_err)] // tungstenite fixes the callback's error type
fn connection(listener: &TcpListener) -> WebSocket<TcpStream> {
    let (stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    accept_hdr(stream, |request: &Request, response: Response| {
        assert_eq!(request.uri().path(), "/agent/v1/socket");
        assert_eq!(request.headers()["authorization"], "Bearer device-test");
        Ok(response)
    })
    .unwrap()
}

fn request(socket: &mut WebSocket<TcpStream>, method: &str) -> Value {
    let request: Value = serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(request["method"], method);
    request
}

fn reply(socket: &mut WebSocket<TcpStream>, request: &Value, result: Value) {
    socket
        .send(Message::Text(
            json!({"id":request["id"],"result":result})
                .to_string()
                .into(),
        ))
        .unwrap();
}

fn event(socket: &mut WebSocket<TcpStream>, seq: u64, event: Value) {
    let mut event = event.as_object().unwrap().clone();
    event.extend([
        ("seq".to_string(), json!(seq)),
        ("thread".to_string(), json!("t")),
        ("turn".to_string(), json!("u")),
    ]);
    socket
        .send(Message::Text(json!({"event":event}).to_string().into()))
        .unwrap();
}

#[test]
fn the_mcp_client_starts_follows_and_interrupts_an_authenticated_rca_turn() {
    // Given a device bearer and an RCA socket that drops once during a subscribed turn
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let upstream = thread::spawn(move || {
        let mut start = connection(&listener);
        let turn = request(&mut start, "turn.start");
        assert_eq!(turn["params"]["workspace"], "mac");
        assert_eq!(turn["params"]["prompt"], "write the fixture");
        reply(&mut start, &turn, json!({"thread":"t","turn":"u"}));
        drop(start);

        let mut first = connection(&listener);
        let subscribe = request(&mut first, "thread.subscribe");
        assert_eq!(subscribe["params"]["after_seq"], 0);
        reply(
            &mut first,
            &subscribe,
            json!({"topic":"thread/t","after_seq":0,"last_seq":0}),
        );
        event(
            &mut first,
            4,
            json!({"type":"message.delta","role":"assistant","text":"First"}),
        );
        drop(first);

        let mut resumed = connection(&listener);
        let subscribe = request(&mut resumed, "thread.subscribe");
        assert_eq!(subscribe["params"]["after_seq"], 4);
        reply(
            &mut resumed,
            &subscribe,
            json!({"topic":"thread/t","after_seq":4,"last_seq":6}),
        );
        event(
            &mut resumed,
            4,
            json!({"type":"message.delta","role":"assistant","text":"First"}),
        );
        event(
            &mut resumed,
            5,
            json!({"type":"tool.output","call":"fixture","stream":"stdout","data":"file created"}),
        );
        event(
            &mut resumed,
            6,
            json!({"type":"turn.finished","reason":"completed"}),
        );
        let transcript = request(&mut resumed, "thread.transcript");
        reply(
            &mut resumed,
            &transcript,
            json!({"thread":"t","last_seq":6,"items":[{"kind":"message","seq":4,"turn":"u","role":"assistant","text":"First"}]}),
        );
        drop(resumed);

        let mut stop = connection(&listener);
        let interrupt = request(&mut stop, "turn.interrupt");
        assert_eq!(interrupt["params"], json!({"thread":"t","turn":"u"}));
        reply(&mut stop, &interrupt, json!({"thread":"t","turn":"u"}));
    });
    let binary = std::env::var("WF_BIN").unwrap_or_else(|_| env!("CARGO_BIN_EXE_rca").to_string());
    let mut child = Command::new(binary)
        .args([
            "rca",
            "mcp",
            "--url",
            &url,
            "--secret-env",
            "RCA_MCP_BEARER",
        ])
        .env("RCA_MCP_BEARER", "device-test")
        .env("WF_USAGE", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());

    fn send(input: &mut impl Write, id: u64, method: &str, params: Value) {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
        )
        .unwrap();
    }

    fn receive(output: &mut impl BufRead) -> Value {
        let mut line = String::new();
        assert_ne!(
            output.read_line(&mut line).unwrap(),
            0,
            "MCP server closed stdout"
        );
        serde_json::from_str(&line).unwrap()
    }

    // When the client starts the turn, follows its live output, and sends an interrupt
    send(
        &mut input,
        1,
        "initialize",
        json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}),
    );
    assert_eq!(
        receive(&mut output)["result"]["capabilities"]["tools"],
        json!({})
    );
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","method":"notifications/initialized"})
    )
    .unwrap();
    send(
        &mut input,
        2,
        "tools/call",
        json!({"name":"rca_start_turn","arguments":{"thread":"t","workspace":"mac","driver":"opencode","prompt":"write the fixture"}}),
    );
    assert_eq!(
        receive(&mut output)["result"]["structuredContent"]["turn"],
        "u"
    );
    send(
        &mut input,
        3,
        "tools/call",
        json!({"name":"rca_follow_turn","arguments":{"thread":"t","turn":"u"},"_meta":{"progressToken":"output"}}),
    );

    // Then the subscription resumes without repeating the earlier event and the final text is returned
    for (seq, message) in [(4, "First"), (5, "file created")] {
        let progress = receive(&mut output);
        assert_eq!(progress["method"], "notifications/progress");
        assert_eq!(
            progress["params"],
            json!({"progressToken":"output","progress":seq,"message":message})
        );
    }
    let final_result = receive(&mut output);
    assert_eq!(
        (
            final_result["id"].as_u64(),
            final_result["result"]["content"][0]["text"].as_str()
        ),
        (Some(3), Some("First"))
    );
    assert_eq!(final_result["result"]["structuredContent"]["last_seq"], 6);
    send(
        &mut input,
        4,
        "tools/call",
        json!({"name":"rca_interrupt_turn","arguments":{"thread":"t","turn":"u"}}),
    );
    assert_eq!(
        receive(&mut output)["result"]["structuredContent"]["turn"],
        "u"
    );
    drop(input);
    assert!(child.wait().unwrap().success());
    upstream.join().unwrap();
}
