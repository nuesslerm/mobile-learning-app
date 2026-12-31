use harness_browser::testing::{require_browser, BrowserSession};
use serde_json::{json, Value};
use wf_testkit::RunResult;

/// A verb's one JSON line.
pub(super) fn line(r: &RunResult) -> Value {
    serde_json::from_str(r.stdout.trim()).unwrap_or_else(|e| panic!("json {:?}: {e}", r.stdout))
}

pub(super) fn browser_session(prefix: &str, page_server: &str) -> BrowserSession {
    require_browser();
    BrowserSession::start(prefix, page_server)
}

/// Node source of a server that answers every path with `page`.
pub(super) fn serve_page(page: &str) -> String {
    format!("const http = require('node:http'); const page = {}; const s = http.createServer((q, r) => {{ r.writeHead(200, {{ 'content-type': 'text/html' }}); r.end(page); }}); s.listen(0, '127.0.0.1', () => console.log(s.address().port));", json!(page))
}
