//! The files of a project: written, read, searched, browsed and measured. A thread's directory is its worktree when it has one, else its
//! project's root.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, failed_with, field};
use crate::application::ports::{AgentError, Op};
use serde_json::{Value, json};
use t3_contracts::wire;
use use_case::blocking::{Handler, Message};

/// The most paths one `filesystem.getMetadata` asks about.
const METADATA_BATCH: usize = 64;

const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico"];

fn extension(path: &str) -> Option<String> {
    path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())
}

fn mime_type(path: &str) -> Option<&'static str> {
    Some(match extension(path)?.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "html" => "text/html",
        "md" => "text/markdown",
        "txt" => "text/plain",
        _ => return None,
    })
}

/// `projects.writeFile`: the file written under the project's directory, its parents made.
pub struct WriteFile<'a>(pub &'a Value);

impl Message for WriteFile<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<WriteFile<'_>> for Core {
    fn handle(&mut self, WriteFile(payload): WriteFile<'_>) -> Result<Value, QueryFailure> {
        let (root, path) = (field(payload, "cwd")?, field(payload, "relativePath")?);
        let content = payload.get("contents").and_then(Value::as_str).ok_or_else(|| QueryFailure::Defect("Missing key\n  at [\"contents\"]".into()))?;
        if !self.is_workspace(root) {
            return Err(QueryFailure::Error(wire::write_file_unknown_workspace(root, path, self.root_missing(root))));
        }
        let op = Op::FileWrite { root: root.into(), path: path.into(), content: content.into() };
        self.agent().run(&op).map_err(|e| failed_with("ProjectWriteFileError", &e, json!({"cwd": root, "relativePath": path})))?;
        Ok(json!({"relativePath": path}))
    }
}

/// `filesystem.browse`: the directories of the directory the partial path is in whose names start with what follows its last slash.
pub struct BrowseFolder<'a>(pub &'a Value);

impl Message for BrowseFolder<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<BrowseFolder<'_>> for Core {
    fn handle(&mut self, BrowseFolder(payload): BrowseFolder<'_>) -> Result<Value, QueryFailure> {
        let partial = field(payload, "partialPath")?;
        let cwd = payload.get("cwd").and_then(Value::as_str).filter(|c| c.starts_with('/'));
        let refuse = |failure: &str, message: String| QueryFailure::Error(json!({"_tag": "FilesystemBrowseError", "partialPath": partial, "cwd": cwd, "failure": failure, "message": message}));
        let bytes = partial.as_bytes();
        if bytes.len() >= 3 && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/') {
            return Err(refuse("windows_path_unsupported", format!("Windows paths are not supported: {partial}")));
        }
        let absolute = partial.starts_with('/') || partial.starts_with('~');
        let explicit = ["./", "../"].iter().any(|p| partial.starts_with(p)) || partial == "." || partial == "..";
        if !absolute && explicit && cwd.is_none() {
            return Err(refuse("current_project_required", "A relative path needs the project it is relative to.".into()));
        }
        let (dir, prefix) = match partial.rsplit_once('/') {
            Some(("", prefix)) => ("/", prefix),
            Some((dir, prefix)) => (dir, prefix),
            None => (".", partial),
        };
        let root = if absolute { "" } else { cwd.unwrap_or_default() };
        let listed = self.agent().run(&Op::FileBrowse { root: root.into(), path: dir.into(), show_hidden: prefix.starts_with('.') }).map_err(|e| refuse("read_directory_failed", e.message()))?;
        let wanted = prefix.to_lowercase();
        let entries: Vec<Value> = listed["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["kind"] == "dir")
            .filter_map(|e| Some((e["name"].as_str()?, e["path"].as_str()?)))
            .filter(|(name, _)| name.to_lowercase().starts_with(&wanted))
            .map(|(name, path)| json!({"name": name, "fullPath": path}))
            .collect();
        Ok(json!({"parentPath": listed["path"], "entries": entries}))
    }
}

/// `filesystem.getMetadata`: the kind and size of each path, in order, null for one that is missing or cannot be read.
pub struct ReadFileMetadata<'a>(pub &'a Value);

impl Message for ReadFileMetadata<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadFileMetadata<'_>> for Core {
    fn handle(&mut self, ReadFileMetadata(payload): ReadFileMetadata<'_>) -> Result<Value, QueryFailure> {
        let paths = payload.get("paths").and_then(Value::as_array).filter(|p| !p.is_empty() && p.len() <= METADATA_BATCH).ok_or_else(|| QueryFailure::Defect(format!("Expected between 1 and {METADATA_BATCH} paths at [\"paths\"]")))?;
        let paths: Vec<&str> = paths.iter().map(|p| p.as_str().filter(|p| !p.trim().is_empty()).ok_or_else(|| QueryFailure::Defect("Expected a non-empty path at [\"paths\"]".into()))).collect::<Result<_, _>>()?;
        let entries: Vec<Value> = paths
            .into_iter()
            .map(|path| match self.agent().run(&Op::FileStat { root: String::new(), path: path.into() }) {
                Ok(stat) if stat["kind"] == "file" => {
                    let mut entry = json!({"kind": "file", "byteLength": stat["size"]});
                    if let Some(mime) = mime_type(path) {
                        entry["mimeType"] = json!(mime);
                    }
                    entry
                }
                Ok(stat) => json!({"kind": if stat["kind"] == "dir" { "directory" } else { "other" }}),
                Err(_) => Value::Null,
            })
            .collect();
        Ok(json!({"entries": entries}))
    }
}

/// `projects.searchEntries`: the entries whose path contains the query, best match first; with no query, the project's top level.
pub struct SearchFiles<'a>(pub &'a Value);

impl Message for SearchFiles<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<SearchFiles<'_>> for Core {
    fn handle(&mut self, SearchFiles(payload): SearchFiles<'_>) -> Result<Value, QueryFailure> {
        let root = field(payload, "cwd")?;
        let query = payload.get("query").and_then(Value::as_str).ok_or_else(|| QueryFailure::Defect("Missing key\n  at [\"query\"]".into()))?.trim();
        let limit = payload.get("limit").and_then(Value::as_u64).filter(|l| *l > 0).ok_or_else(|| QueryFailure::Defect("Expected a positive integer at [\"limit\"]".into()))? as usize;
        let kind = payload.get("kind").and_then(Value::as_str);
        let images = payload.get("imageOnly").and_then(Value::as_bool).unwrap_or(false);
        let extra = json!({"queryLength": query.chars().count(), "limit": limit});
        let refuse = |e: AgentError| failed_with("ProjectSearchEntriesError", &e, json!({"cwd": root, "queryLength": query.chars().count(), "limit": limit}));
        let missing = || QueryFailure::Error(wire::workspace_root_missing("ProjectSearchEntriesError", "search", root, extra.clone()));
        if !self.is_workspace(root) && self.root_missing(root) {
            return Err(missing());
        }
        let (found, truncated): (Vec<(String, bool)>, bool) = if query.is_empty() {
            let top = self.agent().list_dir(root, "").map_err(refuse)?;
            (top.into_iter().map(|e| (e.name, e.directory)).collect(), false)
        } else {
            let result = self.agent().run(&Op::FileSearch { root: root.into(), query: query.into(), limit: u32::try_from(limit).unwrap_or(u32::MAX) }).map_err(refuse)?;
            let rows = result["entries"].as_array().into_iter().flatten().filter_map(|e| Some((e["path"].as_str()?.to_string(), e["kind"] == "dir"))).collect();
            (rows, result["truncated"].as_bool().unwrap_or(false))
        };
        let wanted = |(path, directory): &(String, bool)| {
            let right_kind = match kind {
                Some("directory") => *directory,
                Some("file") => !*directory,
                _ => true,
            };
            right_kind && (!images || (!*directory && extension(path).is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.as_str()))))
        };
        let mut entries: Vec<Value> = found.into_iter().filter(wanted).map(|(path, directory)| json!({"path": path, "kind": if directory { "directory" } else { "file" }})).collect();
        let cut = entries.len() > limit;
        entries.truncate(limit);
        Ok(json!({"entries": entries, "truncated": truncated || cut}))
    }
}

impl Core {
    /// The directory a thread's files and diffs are in: its worktree, else its project's root, else the executor's own.
    pub(crate) fn thread_dir(&self, thread: &str) -> String {
        self.engine()
            .read(|state| state.threads.get(thread).cloned())
            .map(|row| match row["worktreePath"].as_str().filter(|p| !p.is_empty()) {
                Some(path) => path.to_string(),
                None => row["projectId"].as_str().and_then(|p| self.engine().project_root(p)).unwrap_or_default(),
            })
            .unwrap_or_default()
    }

    /// Whether the folder is a project's root or a worktree a thread works in: the only folders a file may be written under.
    fn is_workspace(&self, root: &str) -> bool {
        self.engine().read(|s| s.projects.values().any(|p| p["workspaceRoot"] == root) || s.threads.values().any(|t| t["worktreePath"] == root))
    }

    /// Whether the agent API cannot list the folder at all, which is how a missing workspace shows.
    pub(crate) fn root_missing(&self, root: &str) -> bool {
        self.agent().list_dir(root, "").is_err()
    }
}

/// Where a file RPC works: the project's directory and the path under it.
fn place<'a>(core: &Core, payload: &'a Value) -> (String, &'a str) {
    let text = |key: &str| payload.get(key).and_then(Value::as_str);
    let root = text("cwd").map(str::to_string).or_else(|| text("projectId").and_then(|p| core.engine().project_root(p))).unwrap_or_default();
    (root, text("directoryPath").or_else(|| text("relativePath")).or_else(|| text("path")).or_else(|| text("directory")).unwrap_or(""))
}

impl Core {
    /// Asked only when a call failed: a missing workspace folder is told from other failures by one more listing.
    fn folder_missing(&self, root: &str) -> bool {
        !root.is_empty() && self.agent().list_dir(root, "").is_err()
    }
}

/// `projects.listEntries`: one folder of a project.
pub struct ListFiles<'a>(pub &'a Value);

impl Message for ListFiles<'_> {
    type Output = Value;
    type Error = Value;
}

impl Handler<ListFiles<'_>> for Core {
    fn handle(&mut self, ListFiles(payload): ListFiles<'_>) -> Result<Value, Value> {
        let (root, path) = place(self, payload);
        match self.agent().list_dir(&root, path) {
            Ok(entries) => {
                let join = |name: &str| if path.is_empty() { name.to_string() } else { format!("{}/{name}", path.trim_end_matches('/')) };
                let rows: Vec<Value> = entries.iter().map(|e| json!({"path": join(&e.name), "kind": if e.directory { "directory" } else { "file" }, "parentPath": if path.is_empty() { Value::Null } else { json!(path) }})).collect();
                Ok(json!({"entries": rows, "truncated": false}))
            }
            Err(_) if self.folder_missing(&root) => Err(wire::workspace_root_missing("ProjectListEntriesError", "list", &root, json!({}))),
            Err(e) => Err(wire::host_error(&e.message())),
        }
    }
}

/// The text of a preview: invalid bytes replaced, and a character the cut split left out.
fn preview_text(bytes: &[u8], truncated: bool) -> String {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let mut contents = String::with_capacity(bytes.len());
    let mut chunks = bytes.utf8_chunks().peekable();
    while let Some(chunk) = chunks.next() {
        contents.push_str(chunk.valid());
        let invalid = chunk.invalid();
        if invalid.is_empty() { continue; }
        if truncated && chunks.peek().is_none() && std::str::from_utf8(invalid).is_err_and(|e| e.error_len().is_none()) { break; }
        contents.push(char::REPLACEMENT_CHARACTER);
    }
    contents
}

/// `projects.readFile`: the start of one text file of a project.
pub struct ReadFile<'a>(pub &'a Value);

impl Message for ReadFile<'_> {
    type Output = Value;
    type Error = Value;
}

impl Handler<ReadFile<'_>> for Core {
    fn handle(&mut self, ReadFile(payload): ReadFile<'_>) -> Result<Value, Value> {
        let (root, path) = place(self, payload);
        match self.agent().file_preview(&root, path) {
            Ok(preview) if preview.bytes.contains(&0) => Err(json!({
                "_tag":"ProjectReadFileError", "cwd":root, "relativePath":path, "failure":"binary_file",
                "resolvedPath":format!("{}/{path}",root.trim_end_matches('/')),
                "message":format!("Failed to read workspace file '{path}' in '{root}'.")
            })),
            Ok(preview) => {
                let truncated = preview.total_bytes > preview.bytes.len() as u64;
                Ok(json!({"relativePath":path, "contents":preview_text(&preview.bytes, truncated), "byteLength":preview.total_bytes, "truncated":truncated}))
            }
            Err(_) if self.folder_missing(&root) => Err(wire::read_file_root_missing(&root, path)),
            Err(AgentError::Refused { code, .. }) if code == "NOT_FOUND" && payload["allowMissing"] == true =>
                Ok(json!({"relativePath":path, "contents":"", "byteLength":0, "truncated":false, "exists":false})),
            Err(e) => Err(wire::host_error(&e.message())),
        }
    }
}
