//! A web export served on loopback the way its host serves it: under the app's base path, each route by its own html.
use crate::staticd::{Listener, Reply};
use std::path::{Component, Path, PathBuf};

/// The base path the app's `experiments.baseUrl` serves its export under.
pub const BASE_PATH: &str = "mla-tamagui";

pub struct ExportServer {
    listener: Listener,
    pub base_url: String,
}

impl ExportServer {
    pub fn stop(&self) {
        self.listener.stop();
    }
}

fn bracket_child(dir: &Path, want_dir: bool) -> Option<PathBuf> {
    let hits: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let ft = e.file_type().ok();
            name.starts_with('[') && name[1..].contains(']') && name.len() > 2 && if want_dir { ft.is_some_and(|t| t.is_dir()) } else { ft.is_some_and(|t| t.is_file()) && name.ends_with(".html") }
        })
        .map(|e| e.path())
        .collect();
    (hits.len() == 1).then(|| hits[0].clone())
}

/// Expo writes dynamic routes to literal `[param]` paths; walk segments the way a host rewrite would.
fn resolve_path(root: &Path, rel: &str) -> Option<PathBuf> {
    let segs: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    let mut cur = root.to_path_buf();
    for (i, seg) in segs.iter().enumerate() {
        let literal = cur.join(seg);
        if i == segs.len() - 1 {
            let html = cur.join(format!("{seg}.html"));
            for c in [literal.clone(), html, literal.join("index.html")] {
                if c.is_file() {
                    return Some(c);
                }
            }
            return bracket_child(&cur, false);
        }
        cur = if literal.is_dir() { literal } else { bracket_child(&cur, true)? };
    }
    let index = cur.join("index.html");
    index.is_file().then_some(index)
}

fn answer(target: &str, root: &Path, base: &str, fallback: &Path) -> Reply {
    let path = cli_http::decode_uri_component(target.split('?').next().unwrap_or("/"));
    if !base.is_empty() && path != base && !path.starts_with(&format!("{base}/")) {
        return Reply::text(404, "");
    }
    let rel = path[base.len()..].trim_start_matches(['/', '\\']).to_string();
    if Path::new(&rel).components().any(|c| c == Component::ParentDir) {
        return Reply::text(400, "");
    }
    let hit = resolve_path(root, &rel);
    let has_ext = Path::new(&rel).extension().is_some();
    let Some(file) = hit.or_else(|| (!has_ext).then(|| fallback.to_path_buf())) else {
        return Reply::text(404, "");
    };
    match std::fs::read(&file) {
        Ok(body) => Reply::file(&file, body),
        Err(e) => Reply::text(500, e.to_string()),
    }
}

/// Serves an export's files under `base_path` on a loopback port (0: any free one): a route's own html, the `[param]`
/// page of a dynamic route, and for any other path without an extension the SPA fallback (`404.html`, else `index.html`).
pub fn serve(root: &Path, base_path: &str, port: u16) -> Result<ExportServer, String> {
    let base = format!("/{}", base_path.trim_matches('/'));
    let base = base.trim_end_matches('/').to_string();
    let not_found = root.join("404.html");
    let fallback = if not_found.is_file() { not_found } else { root.join("index.html") };
    let (served, prefix) = (root.to_path_buf(), base.clone());
    let listener = Listener::bind("127.0.0.1", port, move |target| answer(target, &served, &prefix, &fallback))?;
    let base_url = format!("http://127.0.0.1:{}{base}", listener.port());
    Ok(ExportServer { listener, base_url })
}
