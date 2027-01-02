//! The doubles of the flow tests, in-process servers on loopback. `PublicReads` serves a checkout's `registry/` as anyone reads it
//! (the repository's raw files), a plain GET of `index/...` and `crates/...` with no credential. `CargoRegistryFake` is a registry with Cargo's publish API.
use crate::domain::index;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

fn serve(server: Server, mut handle: impl FnMut(Request) + Send + 'static) {
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            handle(request);
        }
    });
}

fn reply(request: Request, status: u16, body: Vec<u8>) {
    let _ = request.respond(Response::from_data(body).with_status_code(status));
}

/// The `registry/` directory of a checkout as anyone reads it: `GET /index/<sparse path>` and `GET /crates/<name>/<version>.crate`
/// read `index/...` and `crates/...` of that directory, anything else is 404 and a write verb 405. It holds no credential.
#[derive(Clone)]
pub struct PublicReads {
    port: u16,
    served: Arc<Mutex<Vec<String>>>,
}

impl PublicReads {
    pub fn start(registry_dir: &Path) -> PublicReads {
        let server = Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let served: Arc<Mutex<Vec<String>>> = Arc::default();
        let (log, dir) = (served.clone(), registry_dir.to_path_buf());
        serve(server, move |request| {
            let url = request.url().to_string();
            if request.method() != &Method::Get {
                return reply(request, 405, Vec::new());
            }
            log.lock().unwrap().push(url.clone());
            let wanted = url.trim_start_matches('/');
            let readable = (wanted.starts_with("index/") || wanted.starts_with("crates/")) && !wanted.contains("..");
            match readable.then(|| std::fs::read(dir.join(wanted)).ok()).flatten() {
                Some(bytes) => reply(request, 200, bytes),
                None => reply(request, 404, Vec::new()),
            }
        });
        PublicReads { port, served }
    }

    /// The registry's `indexUrl` in `libraries.json`, and what Cargo is given after `sparse+`.
    pub fn index_url(&self) -> String {
        format!("http://127.0.0.1:{}/index/", self.port)
    }

    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The request paths answered so far, in order.
    pub fn requests(&self) -> Vec<String> {
        self.served.lock().unwrap().clone()
    }

    /// A `GET` of `path` as a reader would send it: `(status, body)`.
    pub fn fetch(&self, path: &str) -> (u16, Vec<u8>) {
        use std::io::{Read, Write};
        let mut stream = waits::connect(("127.0.0.1", self.port), waits::CONNECT_DEADLINE).unwrap();
        write!(stream, "GET {path} HTTP/1.0\r\nHost: proxy\r\n\r\n").unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).unwrap();
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let status = String::from_utf8_lossy(&raw[..split]).split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, raw[split + 4..].to_vec())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received {
    pub name: String,
    pub vers: String,
    pub token: Option<String>,
}

/// A registry with Cargo's publish API (`PUT /api/v1/crates/new`), serving its own sparse index and downloads. It records what it
/// was sent and the `Authorization` header, so a test can say the right credential arrived.
#[derive(Clone)]
pub struct CargoRegistryFake {
    port: u16,
    received: Arc<Mutex<Vec<Received>>>,
}

impl CargoRegistryFake {
    pub fn start() -> CargoRegistryFake {
        let server = Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let received: Arc<Mutex<Vec<Received>>> = Arc::default();
        let log = received.clone();
        let (mut indexes, mut crates): (BTreeMap<String, String>, BTreeMap<String, Vec<u8>>) = Default::default();
        serve(server, move |mut request| {
            let url = request.url().to_string();
            let mut body = Vec::new();
            let _ = request.as_reader().read_to_end(&mut body);
            if request.method() == &Method::Put && url == "/api/v1/crates/new" {
                let token = request.headers().iter().find(|h| h.field.equiv("Authorization")).map(|h| h.value.to_string());
                let json_len = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
                let meta: serde_json::Value = serde_json::from_slice(&body[4..4 + json_len]).unwrap();
                let rest = &body[4 + json_len..];
                let crate_len = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
                let bytes = rest[4..4 + crate_len].to_vec();
                let (name, vers) = (meta["name"].as_str().unwrap().to_string(), meta["vers"].as_str().unwrap().to_string());
                let line = serde_json::json!({ "name": name, "vers": vers, "deps": [], "cksum": hex::encode(Sha256::digest(&bytes)), "features": {}, "yanked": false });
                indexes.entry(index::path(&name)).or_default().push_str(&format!("{line}\n"));
                crates.insert(format!("{name}/{vers}"), bytes);
                log.lock().unwrap().push(Received { name, vers, token });
                return reply(request, 200, br#"{"warnings":{"invalid_categories":[],"invalid_badges":[],"other":[]}}"#.to_vec());
            }
            if url == "/config.json" {
                let config = serde_json::json!({ "dl": format!("http://127.0.0.1:{port}/dl/{{crate}}/{{version}}.crate"), "api": format!("http://127.0.0.1:{port}") });
                let mut response = Response::from_data(config.to_string().into_bytes());
                response.add_header(Header::from_bytes("Content-Type", "application/json").unwrap());
                let _ = request.respond(response);
                return;
            }
            if let Some(name) = url.strip_prefix("/dl/") {
                let key = name.trim_end_matches(".crate");
                return match crates.get(key) {
                    Some(bytes) => reply(request, 200, bytes.clone()),
                    None => reply(request, 404, Vec::new()),
                };
            }
            match indexes.get(url.trim_start_matches('/')) {
                Some(text) => reply(request, 200, text.clone().into_bytes()),
                None => reply(request, 404, Vec::new()),
            }
        });
        CargoRegistryFake { port, received }
    }

    pub fn index_url(&self) -> String {
        format!("sparse+http://127.0.0.1:{}/", self.port)
    }

    pub fn received(&self) -> Vec<Received> {
        self.received.lock().unwrap().clone()
    }
}
