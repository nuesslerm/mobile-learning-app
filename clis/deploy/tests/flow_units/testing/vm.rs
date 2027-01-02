//! `wf vm logs`: BetterStack log queries against an HTTPS ClickHouse fake.
use crate::support::{run_wf, HttpsRequest, MockHttps, RunOpts};
use base64::Engine;

fn b64(text: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(text)
}

const APP_SQL: &str = "coalesce(nullIf(JSONExtractString(raw,'app'), ''), nullIf(JSONExtractString(raw,'resource','attributes','service.name'), ''), '')";
const MODULE_SQL: &str = "coalesce(nullIf(JSONExtractString(raw,'module'), ''), nullIf(JSONExtractString(raw,'attributes','source'), ''), nullIf(JSONExtractString(raw,'source'), ''), nullIf(JSONExtractString(raw,'scope','name'), ''), nullIf(JSONExtractString(raw,'resource','attributes','service.name'), ''), '')";

/// BetterStack keeps the newest rows in `<source>_logs` and archives older ones to `<source>_s3`; a read is both.
fn base_sql(table: &str, filter: &str, limit: &str) -> String {
    let cold = table.strip_suffix("_logs").map(|base| format!("{base}_s3")).expect("a _logs table");
    format!("SELECT formatDateTime(dt, '%Y-%m-%dT%H:%i:%S.%fZ') AS ts, raw FROM (SELECT dt, raw FROM remote({table}) WHERE {filter} UNION ALL SELECT dt, raw FROM s3Cluster(primary, {cold}) WHERE _row_type = 1 AND {filter}) ORDER BY dt DESC LIMIT {limit} FORMAT TabSeparatedWithNames")
}

#[test]
fn vm_logs_queries_betterstack_over_https_and_prints_one_line_per_row() {
    let ch = MockHttps::start();
    ch.status(200);
    let dir = tempfile::Builder::new().prefix("deploy-logs-").tempdir().unwrap();
    let host = format!("127.0.0.1:{}", ch.port);
    let logs = |args: &[&str], reply: &str, env: &[(&str, &str)]| {
        ch.clear();
        ch.reply(reply);
        let mut full = vec!["vm", "logs"];
        full.extend_from_slice(args);
        let mut opts = RunOpts::default().cwd(dir.path()).clean_env();
        let ca = ch.ca.display().to_string();
        for (key, value) in [
            ("SECRETS_BACKEND", "bitwarden"),
            ("SECRETS_LOG_BETTERSTACK", "false"),
            ("SSL_CERT_FILE", ca.as_str()),
            ("CH_BACKEND_HOST", host.as_str()),
            ("CH_BACKEND_USER", "reader"),
            ("CH_BACKEND_PASSWORD", "pw"),
            ("CH_BACKEND_TABLE", "t.backend_logs"),
            ("CH_MOBILE_HOST", host.as_str()),
            ("CH_MOBILE_USER", "mreader"),
            ("CH_MOBILE_PASSWORD", "mpw"),
            ("CH_MOBILE_TABLE", "t.mobile_logs"),
        ]
        .into_iter()
        .chain(env.iter().copied())
        {
            opts = opts.env(key, value);
        }
        run_wf(&full, &opts)
    };
    let sent = || -> Vec<HttpsRequest> { ch.requests() };
    let basic = |user: &str, password: &str| format!("Basic {}", b64(&format!("{user}:{password}")));

    // Given no options, Then the backend source is asked for 10 minutes and 200 rows, with basic auth, over HTTPS
    let r = logs(&[], "ts\traw\n", &[]);
    assert_eq!((r.exit_code, r.stdout.as_str()), (0, ""), "{}", r.stderr);
    let request = &sent()[0];
    assert_eq!((sent().len(), request.method.as_str(), request.url.as_str()), (1, "POST", "/"));
    assert_eq!((request.headers["authorization"].clone(), request.headers["content-type"].as_str()), (basic("reader", "pw"), "plain/text"));
    assert_eq!(request.body, base_sql("t.backend_logs", "dt > now() - INTERVAL 10 MINUTE", "200"));

    // Given every filter, Then each joins the where clause in order with quotes and backslashes escaped
    logs(&["--service", "my-app", "--since", "2h", "--level", "warn", "--module", "it's", "--grep", "a\\b'c", "--limit", "5"], "ts\traw\n", &[]);
    let filter = format!(
        "dt > now() - INTERVAL 2 HOUR AND {APP_SQL} = 'my-app' AND lower(JSONExtractString(raw,'level')) IN ('warn', 'error') AND {MODULE_SQL} = 'it\\'s' AND lowerUTF8(CAST(JSONExtractString(raw,'message') AS String)) LIKE lowerUTF8('%a\\\\b\\'c%')"
    );
    assert_eq!(sent()[0].body, base_sql("t.backend_logs", &filter, "5"));
    for (since, interval) in [("30s", "INTERVAL 30 SECOND"), ("5m", "INTERVAL 5 MINUTE"), ("1d", "INTERVAL 1 DAY")] {
        logs(&["--since", since], "ts\traw\n", &[]);
        assert_eq!(sent()[0].body, base_sql("t.backend_logs", &format!("dt > now() - {interval}"), "200"), "{since}");
    }

    // Given the mobile source, Then its credentials and table are used
    logs(&["--source", "mobile"], "ts\traw\n", &[]);
    assert_eq!(sent()[0].headers["authorization"], basic("mreader", "mpw"));
    assert!(sent()[0].body.contains("remote(t.mobile_logs)"));

    // Given the mobile source whose recent table is empty because BetterStack archived its rows, When app.boot is read back over
    // 7 days, Then the archived table is read too, with the grep and the window in both halves, and its row prints as one line
    let filter = "dt > now() - INTERVAL 7 DAY AND lowerUTF8(CAST(JSONExtractString(raw,'message') AS String)) LIKE lowerUTF8('%app.boot%')";
    let boot = "{\"level\":\"info\",\"message\":\"app.boot\",\"app\":\"mla-tamagui\",\"platform\":\"android\",\"source\":\"AppShell\",\"updateId\":\"01a16509\"}";
    let r = logs(&["--source", "mobile", "--since", "7d", "--grep", "app.boot"], &format!("ts\traw\n2026-10-22T19:54:47.000000Z\t{boot}\n"), &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    let body = sent()[0].body.clone();
    assert_eq!(body, base_sql("t.mobile_logs", filter, "200"));
    assert!(body.contains("s3Cluster(primary, t.mobile_s3) WHERE _row_type = 1 AND dt > now() - INTERVAL 7 DAY AND"), "{body}");
    assert_eq!(body.matches("LIKE lowerUTF8('%app.boot%')").count(), 2, "{body}");
    assert_eq!(r.stdout, format!("2026-10-22 19:54:47.000000  {:<5} {:<24} app.boot  source=AppShell updateId=01a16509\n", "INFO", "AppShell"));

    // Given a table name without the _logs suffix, Then only that table is read: no archive name can be derived from it
    logs(&[], "ts\traw\n", &[("CH_BACKEND_TABLE", "t.custom")]);
    assert_eq!(sent()[0].body, "SELECT formatDateTime(dt, '%Y-%m-%dT%H:%i:%S.%fZ') AS ts, raw FROM (SELECT dt, raw FROM remote(t.custom) WHERE dt > now() - INTERVAL 10 MINUTE) ORDER BY dt DESC LIMIT 200 FORMAT TabSeparatedWithNames");

    // Given a JSON row, a row with OTLP attributes and a row that is not JSON, Then each is one formatted line
    let reply = ["ts\traw", "2026-10-06T10:00:00.123456Z\t{\"level\":\"info\",\"module\":\"api\",\"message\":\"started\",\"requestId\":\"r1\",\"n\":2}", "2026-10-06T09:59:00.000000Z\t{\"level\":\"error\",\"message\":\"boom\",\"attributes\":{\"source\":\"svc\",\"code\":7,\"detail\":{\"a\":1}},\"resource\":{\"x\":1}}", "2026-10-06T09:58:00.000000Z\tnot json", ""].join("\n");
    let r = logs(&[], &reply, &[]);
    assert_eq!(
        r.stdout.split('\n').collect::<Vec<_>>(),
        [
            format!("2026-10-06 10:00:00.123456  {:<5} {:<24} started  requestId=r1 n=2", "INFO", "api"),
            format!("2026-10-06 09:59:00.000000  {:<5} {:<24} boom  source=svc code=7 detail={{\"a\":1}}", "ERROR", "svc"),
            format!("2026-10-06 09:58:00.000000  {:<5} {:<24} not json", "?", "?"),
            String::new()
        ]
    );

    // Given a ClickHouse error answered with 200, Then the exception is the failure
    let r = logs(&[], "{\"exception\":\"Code: 60. DB::Exception:   Table   missing\"}", &[]);
    assert!(r.exit_code == 1 && r.stderr.contains("wf: BetterStack query failed: Code: 60. DB::Exception: Table missing"), "{}", r.stderr);
    let r = logs(&[], "Code: 47. DB::Exception: Unknown identifier x\nmore", &[]);
    assert!(r.exit_code == 1 && r.stderr.contains("wf: BetterStack query failed: Code: 47. DB::Exception: Unknown identifier x"), "{}", r.stderr);

    // Given a bad option or setting, an unreachable host or an untrusted certificate, Then it fails and no credentials are sent
    type Refusal<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)], &'a str);
    let refused: [Refusal; 7] = [
        (&["--source", "nope"], &[], "wf: Unknown --source \"nope\". Valid sources: backend, mobile."),
        (&[], &[("CH_BACKEND_PASSWORD", "")], "wf: BetterStack config for source \"backend\" missing: CH_BACKEND_PASSWORD."),
        (&[], &[("CH_BACKEND_HOST", "<ch-host>")], "wf: BetterStack config for source \"backend\" still holds PLACEHOLDER values: CH_BACKEND_HOST."),
        (&["--since", "5x"], &[], "Invalid --since \"5x\" (expected a duration like \"5m\", \"1h\", \"30s\", \"2d\")"),
        (&["--level", "loud"], &[], "Unknown --level \"loud\" (expected debug|info|warn|error)"),
        (&[], &[("CH_BACKEND_HOST", "127.0.0.1:1")], "wf: BetterStack query failed (exit 1):"),
        (&[], &[("SSL_CERT_FILE", "/nonexistent")], "wf: BetterStack query failed (exit 1):"),
    ];
    for (args, env, message) in refused {
        let r = logs(args, "", env);
        assert_eq!(r.exit_code, 1, "{args:?} {env:?}");
        assert!(r.stderr.contains(message), "{args:?} {env:?}: {}", r.stderr);
        assert!(sent().is_empty(), "{args:?} {env:?}");
    }
    let r = logs(&[], "", &[("CH_BACKEND_PASSWORD", "")]);
    assert!(r.stderr.contains("See `wf secret list` for where each value comes from."), "{}", r.stderr);
}
