use crate::support::RunOpts;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const TOKEN: &str = "PAR-TOKEN-SECRET";

/// The bucket as a PAR URL sees it, on loopback, with state: `/p/<token>/n/<namespace>/b/<bucket>/o/<object name>`.
pub struct Bucket {
    pub url: String,
    pub objects: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    pub seen: Arc<Mutex<Vec<String>>>,
}

impl Bucket {
    pub fn start() -> Bucket {
        let server = tiny_http::Server::http("127.0.0.1:0").expect("a loopback port");
        let prefix = format!("/p/{TOKEN}/n/ns/b/build-cache/o/");
        let url = format!("http://127.0.0.1:{}{prefix}", server.server_addr().to_ip().expect("an ip address").port());
        let bucket = Bucket { url, objects: Arc::default(), seen: Arc::default() };
        let (held, log) = (bucket.objects.clone(), bucket.seen.clone());
        std::thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let mut body = Vec::new();
                let _ = request.as_reader().read_to_end(&mut body);
                let method = request.method().as_str().to_string();
                log.lock().unwrap().push(format!("{method} {}", request.url()));
                let name = request.url().strip_prefix(prefix.as_str()).unwrap_or_default().to_string();
                let found = held.lock().unwrap().get(&name).cloned();
                let reply = match (method.as_str(), found) {
                    ("GET" | "HEAD", Some(bytes)) => tiny_http::Response::from_data(bytes),
                    ("GET" | "HEAD", None) => tiny_http::Response::from_data(Vec::new()).with_status_code(404),
                    ("PUT", _) => {
                        held.lock().unwrap().insert(name, body);
                        tiny_http::Response::from_data(Vec::new())
                    }
                    _ => tiny_http::Response::from_data(Vec::new()).with_status_code(405),
                };
                let _ = request.respond(reply);
            }
        });
        bucket
    }

    pub fn put(&self, name: &str, body: &str) {
        self.objects.lock().unwrap().insert(name.to_string(), body.as_bytes().to_vec());
    }

    pub fn holds(&self, name: &str) -> Option<String> {
        self.objects.lock().unwrap().get(name).map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }
}

pub fn with_links(url: &str) -> RunOpts {
    RunOpts::default().env("WF_CACHE_DEFAULT", "blob").env("BUILD_CACHE_READ_PAR_URL", url).env("BUILD_CACHE_WRITE_PAR_URL", url)
}
