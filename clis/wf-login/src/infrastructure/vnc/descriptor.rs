//! How one tool's interactive login is described, as data: the schema a built-in and a spec handed over the control
//! channel both satisfy (nothing about a built-in is privileged), and the capture / deliver / verify machinery that
//! drives a descriptor with no per-tool code.
use serde_json::{json, Map, Value};

pub const ENV_REFERENCE_OPEN: &str = "${";

#[derive(Clone, Debug)]
pub struct Capture {
    pub urls: Vec<String>,
    pub require: Vec<String>,
    pub json_format: bool,
}

#[derive(Clone, Debug)]
pub enum Deliver {
    Http { url: String, method: String, headers: Vec<(String, String)>, json_body: Vec<(String, String)> },
    Return,
}

#[derive(Clone, Debug)]
pub struct Verify {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub true_field: String,
}

/// A vault secret that mirrors one of the tool's credential files (base64 of the file): set when the login finishes, cleared by
/// `--clear`, so a job that cannot reach the login container can restore the credential from the vault.
#[derive(Clone, Debug)]
pub struct VaultSecret {
    pub key: String,
    pub file: String,
}

/// A secret printed by the login command itself (`claude setup-token` prints its token and writes no file): the first capture
/// group of `pattern`, matched against the command's ANSI-stripped output, is stored as the plain string under vault key `key`.
#[derive(Clone, Debug)]
pub struct OutputSecret {
    pub pattern: String,
    pub key: String,
}

impl OutputSecret {
    /// The secret in `output`, or `None` while the command has not printed it yet.
    pub fn find(&self, output: &str) -> Option<String> {
        let re = regex::Regex::new(&self.pattern).ok()?;
        re.captures(&strip_terminal_codes(output)).and_then(|c| c.get(1)).map(|m| m.as_str().to_string())
    }
}

/// Removes escape sequences (CSI, OSC, two-byte) and carriage returns, so a pattern sees the text a person would read.
pub fn strip_terminal_codes(text: &str) -> String {
    let re = regex::Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-Z\\-_0-9=>]|\r").expect("static pattern");
    re.replace_all(text, "").into_owned()
}

/// How a tool logs in by its own link, run where `wf` runs instead of in the shared desktop: the command, its environment, the
/// private directory the credential file lands in (`${LOGIN_DIR}` in `env` and `command` names it), and the patterns that find the
/// link and one-time code in its ANSI-stripped output. A pattern's first group is the text to show and must be followed by a
/// delimiter in the pattern, so a half-printed link is never matched. The credential is the `vault` file or the `outputSecret`.
#[derive(Clone, Debug)]
pub struct LinkSpec {
    pub command: String,
    pub env: Vec<(String, String)>,
    pub credential_file: Option<String>,
    pub link_pattern: String,
    pub code_pattern: Option<String>,
    /// A line the command prints when the login failed but it keeps waiting (claude refuses a bad code and asks for Enter to retry).
    pub error_pattern: Option<String>,
    /// The command waits for a code the person pastes back (the web page shows it) before it prints the credential.
    pub needs_code: bool,
    /// The command's own expiry plus a margin.
    pub timeout_secs: u64,
}

pub const LOGIN_DIR_VAR: &str = "${LOGIN_DIR}";

#[derive(Clone, Debug)]
pub struct Descriptor {
    pub id: String,
    pub login_cmd: Option<String>,
    pub login_url: Option<String>,
    pub credential_paths: Vec<String>,
    /// The credential files a caller may fetch once the login finished (`wf secret login <tool> --copy`), `~/`-rooted.
    pub copy: Vec<String>,
    pub vault: Option<VaultSecret>,
    pub output_secret: Option<OutputSecret>,
    pub valid_cmd: Option<String>,
    pub valid_path: Option<String>,
    pub capture: Option<Capture>,
    pub deliver: Option<Deliver>,
    pub verify: Option<Verify>,
    pub link: Option<LinkSpec>,
}

const GOOGLE_ERRORS: &str = r#"["401","403","invalid_grant","expired","not authenticated","unauthorized"]"#;

/// The tools this deployment ships, as the JSON a caller could equally have sent.
fn builtin_json(id: &str) -> Option<String> {
    let file = |login: &str, path: &str, errors: &str| {
        format!(r#"{{"id":"{id}","loginCmd":"{login}","credentialPaths":["{path}"],"copy":["{path}"],"validCheck":{{"path":"{path}"}},"authErrorPatterns":{errors}}}"#)
    };
    Some(match id {
        "claude" => r#"{"id":"claude","loginCmd":"script -qec 'stty cols 500; claude setup-token' /dev/null","outputSecret":{"pattern":"(sk-ant-oat\\d{2}-[A-Za-z0-9_-]+)\\s","vaultKey":"CLAUDE_CODE_OAUTH_TOKEN"},"copy":["~/.claude/.credentials.json"],"validCheck":{"path":"~/.claude/.credentials.json"},"link":{"command":"script -qec 'stty cols 500; claude setup-token' /dev/null","linkPattern":"(https://\\S+)\\s","errorPattern":"(OAuth error: [^\\n]+)\\n","needsCode":true,"timeoutSecs":1800},"authErrorPatterns":["401","403","invalid_grant","expired","not authenticated","unauthorized","oauth token has expired"]}"#.to_string(),
        "codex" => r#"{"id":"codex","loginCmd":"codex login","credentialPaths":["~/.codex/auth.json"],"copy":["~/.codex/auth.json"],"vault":{"key":"CODEX_OAUTH_JSON_B64","file":"~/.codex/auth.json"},"validCheck":{"path":"~/.codex/auth.json"},"link":{"command":"codex login --device-auth -c cli_auth_credentials_store=file","env":{"CODEX_HOME":"${LOGIN_DIR}"},"credentialFile":"auth.json","linkPattern":"(https://\\S+)\\s","codePattern":"(?m)^[ \\t]*([A-Z0-9]{4,}-[A-Z0-9]{4,})[ \\t]*\\n","timeoutSecs":1200},"authErrorPatterns":["401","403","invalid_grant","expired","not authenticated","unauthorized"]}"#.to_string(),
        "codex-ci" => r#"{"id":"codex-ci","loginCmd":"CODEX_HOME=$HOME/.codex-ci codex login","credentialPaths":["~/.codex-ci/auth.json"],"copy":["~/.codex-ci/auth.json"],"vault":{"key":"CODEX_CI_OAUTH_JSON_B64","file":"~/.codex-ci/auth.json"},"validCheck":{"path":"~/.codex-ci/auth.json"},"link":{"command":"codex login --device-auth -c cli_auth_credentials_store=file","env":{"CODEX_HOME":"${LOGIN_DIR}"},"credentialFile":"auth.json","linkPattern":"(https://\\S+)\\s","codePattern":"(?m)^[ \\t]*([A-Z0-9]{4,}-[A-Z0-9]{4,})[ \\t]*\\n","timeoutSecs":1200},"authErrorPatterns":["401","403","invalid_grant","expired","not authenticated","unauthorized"]}"#.to_string(),
        "opencode" => file("opencode auth login", "~/.opencode/data/auth.json", GOOGLE_ERRORS),
        "gemini" => file("gemini", "~/.gemini/oauth_creds.json", r#"["401","403","invalid_grant","expired","not authenticated","unauthorized","reauth"]"#),
        "gcloud" => r#"{"id":"gcloud","loginCmd":"gcloud auth login --enable-gdrive-access","credentialPaths":["~/.config/gcloud/credentials.db"],"copy":["~/.config/gcloud/credentials.db"],"vault":{"key":"GCLOUD_DRIVE_CREDENTIALS_DB_B64","file":"~/.config/gcloud/credentials.db"},"validCheck":{"cmd":"gcloud auth list --filter=status:ACTIVE --format=\"value(account)\" | grep ."},"authErrorPatterns":["401","403","invalid_grant","reauth","not authenticated","unauthorized","ERROR: (gcloud.auth)"]}"#.to_string(),
        "leetcode" => r#"{"id":"leetcode","loginUrl":"https://leetcode.com/accounts/login/","authErrorPatterns":["401","403","not authenticated","session expired","csrf","leetcode_session"],"capture":{"kind":"cookies","urls":["https://leetcode.com"],"require":["LEETCODE_SESSION","csrftoken"],"format":"cookie-header"},"deliver":{"kind":"http","url":"${LEETCODE_BACKEND_BASE_URL}/api/leetcode/session","method":"POST","headers":{"x-admin-secret":"${LEETCODE_BACKEND_ADMIN_SECRET}","authorization":"Bearer ${VM_GATEWAY_AUTH_SEED}"},"jsonBody":{"cookie":"${credential}"}},"verify":{"url":"${LEETCODE_BACKEND_BASE_URL}/api/leetcode/user-status","headers":{"authorization":"Bearer ${VM_GATEWAY_AUTH_SEED}"},"trueField":"isSignedIn"}}"#.to_string(),
        "mobbin" => r#"{"id":"mobbin","loginCmd":"npx -y mcp-remote@0.17.4 https://api.mobbin.com/mcp","credentialPaths":["~/.mcp-auth/mcp-remote-v1/a7d8737d8f664af65d45c9e72ead2c10_tokens.json","~/.mcp-auth/mcp-remote-v1/a7d8737d8f664af65d45c9e72ead2c10_client_info.json"],"copy":["~/.mcp-auth/mcp-remote-v1/a7d8737d8f664af65d45c9e72ead2c10_tokens.json","~/.mcp-auth/mcp-remote-v1/a7d8737d8f664af65d45c9e72ead2c10_client_info.json"],"validCheck":{"path":"~/.mcp-auth/mcp-remote-v1/a7d8737d8f664af65d45c9e72ead2c10_tokens.json"},"authErrorPatterns":["401","403","invalid_grant","expired","not authenticated","unauthorized"]}"#.to_string(),
        _ => return None,
    })
}

pub const KNOWN_TOOLS: [&str; 8] = ["claude", "codex", "codex-ci", "opencode", "gemini", "gcloud", "leetcode", "mobbin"];

pub fn builtin(id: &str) -> Option<Descriptor> {
    let value: Value = serde_json::from_str(&builtin_json(id)?).ok()?;
    Descriptor::parse(&value).ok()
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

struct Issues(Vec<Value>);

impl Issues {
    fn add(&mut self, code: &str, path: &[Value], message: String) {
        self.0.push(json!({ "code": code, "path": path, "message": message }));
    }
    fn expected(&mut self, path: &[Value], expected: &str, got: &Value) {
        self.add("invalid_type", path, format!("Invalid input: expected {expected}, received {}", type_name(got)));
    }
}

fn at(path: &[Value], key: &str) -> Vec<Value> {
    let mut p = path.to_vec();
    p.push(json!(key));
    p
}

fn at_index(path: &[Value], index: usize) -> Vec<Value> {
    let mut p = path.to_vec();
    p.push(json!(index));
    p
}

fn missing(issues: &mut Issues, path: &[Value], expected: &str) {
    issues.add("invalid_type", path, format!("Invalid input: expected {expected}, received undefined"));
}

/// A string that must be present and non-empty.
fn req_str(issues: &mut Issues, obj: &Map<String, Value>, key: &str, path: &[Value]) -> Option<String> {
    let p = at(path, key);
    match obj.get(key) {
        None => {
            missing(issues, &p, "string");
            None
        }
        Some(v) => str_value(issues, v, &p),
    }
}

fn str_value(issues: &mut Issues, v: &Value, path: &[Value]) -> Option<String> {
    match v.as_str() {
        Some("") => {
            issues.add("too_small", path, "Too small: expected string to have >=1 characters".to_string());
            None
        }
        Some(s) => Some(s.to_string()),
        None => {
            issues.expected(path, "string", v);
            None
        }
    }
}

fn opt_str(issues: &mut Issues, obj: &Map<String, Value>, key: &str, path: &[Value]) -> Option<String> {
    obj.get(key).and_then(|v| str_value(issues, v, &at(path, key)))
}

fn str_array(issues: &mut Issues, v: &Value, path: &[Value], min_one: bool) -> Vec<String> {
    let Some(items) = v.as_array() else {
        issues.expected(path, "array", v);
        return Vec::new();
    };
    if min_one && items.is_empty() {
        issues.add("too_small", path, "Too small: expected array to have >=1 items".to_string());
    }
    items.iter().enumerate().filter_map(|(i, item)| str_value(issues, item, &at_index(path, i))).collect()
}

fn string_record(issues: &mut Issues, v: &Value, path: &[Value]) -> Vec<(String, String)> {
    let Some(map) = v.as_object() else {
        issues.expected(path, "record", v);
        return Vec::new();
    };
    map.iter()
        .filter_map(|(k, item)| match item.as_str() {
            Some(s) => Some((k.clone(), s.to_string())),
            None => {
                issues.expected(&at(path, k), "string", item);
                None
            }
        })
        .collect()
}

fn is_url(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once("://") else { return false };
    !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && !rest.is_empty() && !s.contains(char::is_whitespace)
}

impl Descriptor {
    /// Validates like the schema the TypeScript listener used; `Err` carries zod-shaped issues (`code`, `path`, `message`).
    pub fn parse(spec: &Value) -> Result<Descriptor, Vec<Value>> {
        let mut issues = Issues(Vec::new());
        let Some(obj) = spec.as_object() else {
            issues.expected(&[], "object", spec);
            return Err(issues.0);
        };
        let root: Vec<Value> = Vec::new();
        let id = req_str(&mut issues, obj, "id", &root);
        let login_cmd = opt_str(&mut issues, obj, "loginCmd", &root);
        let login_url = opt_str(&mut issues, obj, "loginUrl", &root);
        let copy = obj.get("copy").map(|v| str_array(&mut issues, v, &at(&root, "copy"), false)).unwrap_or_default();
        for path in &copy {
            let rooted = path.strip_prefix("~/").is_some_and(|rest| !rest.is_empty() && !rest.split('/').any(|part| part == ".." || part.is_empty()));
            if !rooted {
                issues.add("custom", &at(&root, "copy"), format!("copy path `{path}` must be `~/` plus a path without `..`"));
            }
        }
        let vault = match obj.get("vault") {
            None => None,
            Some(v) => match v.as_object() {
                None => {
                    issues.expected(&at(&root, "vault"), "object", v);
                    None
                }
                Some(o) => {
                    let at_vault = at(&root, "vault");
                    let key = req_str(&mut issues, o, "key", &at_vault);
                    let file = req_str(&mut issues, o, "file", &at_vault);
                    match (key, file) {
                        (Some(key), Some(file)) if copy.contains(&file) => Some(VaultSecret { key, file }),
                        (Some(_), Some(file)) => {
                            issues.add("custom", &at_vault, format!("vault file `{file}` must be one of the `copy` paths"));
                            None
                        }
                        _ => None,
                    }
                }
            },
        };
        let output_secret = match obj.get("outputSecret") {
            None => None,
            Some(v) => parse_output_secret(&mut issues, v, &at(&root, "outputSecret")),
        };
        let credential_paths = obj.get("credentialPaths").map(|v| str_array(&mut issues, v, &at(&root, "credentialPaths"), false)).unwrap_or_default();

        let (mut valid_cmd, mut valid_path) = (None, None);
        if let Some(valid) = obj.get("validCheck") {
            let path = at(&root, "validCheck");
            match valid.as_object() {
                None => issues.expected(&path, "object", valid),
                Some(v) => {
                    valid_cmd = opt_str(&mut issues, v, "cmd", &path);
                    valid_path = opt_str(&mut issues, v, "path", &path);
                    if valid_cmd.is_none() && valid_path.is_none() && !issues.0.iter().any(|i| i["path"].as_array().is_some_and(|p| p.first() == Some(&json!("validCheck")))) {
                        issues.add("custom", &path, "validCheck requires at least one of `cmd` or `path`".to_string());
                    }
                }
            }
        }

        match obj.get("authErrorPatterns") {
            None => missing(&mut issues, &at(&root, "authErrorPatterns"), "array"),
            Some(v) => {
                str_array(&mut issues, v, &at(&root, "authErrorPatterns"), true);
            }
        }

        let link = obj.get("link").and_then(|v| parse_link(&mut issues, v, &at(&root, "link")));
        let capture = obj.get("capture").and_then(|v| parse_capture(&mut issues, v, &at(&root, "capture")));
        let deliver = obj.get("deliver").and_then(|v| parse_deliver(&mut issues, v, &at(&root, "deliver")));
        let verify = obj.get("verify").and_then(|v| parse_verify(&mut issues, v, &at(&root, "verify")));

        if !issues.0.is_empty() {
            return Err(issues.0);
        }
        if obj.get("capture").is_some_and(|v| !v.is_null()) != obj.get("deliver").is_some_and(|v| !v.is_null()) {
            issues.add("custom", &[], "capture and deliver go together: capturing with nowhere to put it, or delivering with nothing captured, is always a mistake".to_string());
        }
        if let Some(link) = &link {
            if link.credential_file.is_some() != vault.is_some() || (link.credential_file.is_none() && output_secret.is_none()) {
                issues.add("custom", &at(&root, "link"), "a link login needs its credential: `credentialFile` with a `vault` secret, or an `outputSecret`".to_string());
            }
        }
        if login_cmd.is_some() == login_url.is_some() {
            issues.add("custom", &[], "exactly one of `loginCmd` or `loginUrl` is required".to_string());
        }
        if !issues.0.is_empty() {
            return Err(issues.0);
        }
        Ok(Descriptor { id: id.unwrap_or_default(), login_cmd, login_url, credential_paths, copy, vault, output_secret, valid_cmd, valid_path, capture, deliver, verify, link })
    }
}

fn parse_output_secret(issues: &mut Issues, v: &Value, path: &[Value]) -> Option<OutputSecret> {
    let Some(obj) = v.as_object() else {
        issues.expected(path, "object", v);
        return None;
    };
    let pattern = req_str(issues, obj, "pattern", path);
    let key = req_str(issues, obj, "vaultKey", path);
    let (pattern, key) = (pattern?, key?);
    match regex::Regex::new(&pattern) {
        Err(_) => {
            issues.add("invalid_format", &at(path, "pattern"), "Invalid regular expression".to_string());
            None
        }
        Ok(re) if re.captures_len() < 2 => {
            issues.add("custom", &at(path, "pattern"), "pattern needs a capture group: its first group is the secret".to_string());
            None
        }
        Ok(_) => Some(OutputSecret { pattern, key }),
    }
}

fn parse_link(issues: &mut Issues, v: &Value, path: &[Value]) -> Option<LinkSpec> {
    let Some(obj) = v.as_object() else {
        issues.expected(path, "object", v);
        return None;
    };
    let command = req_str(issues, obj, "command", path);
    let env = obj.get("env").map(|e| string_record(issues, e, &at(path, "env"))).unwrap_or_default();
    let credential_file = opt_str(issues, obj, "credentialFile", path);
    if let Some(file) = &credential_file {
        if file.starts_with('/') || file.split('/').any(|part| part == ".." || part.is_empty()) {
            issues.add("custom", &at(path, "credentialFile"), format!("credentialFile `{file}` must be a relative path without `..`"));
        }
    }
    let mut grouped = |key: &str, required: bool| -> Option<String> {
        let pattern = if required { req_str(issues, obj, key, path) } else { opt_str(issues, obj, key, path) }?;
        match regex::Regex::new(&pattern) {
            Err(_) => issues.add("invalid_format", &at(path, key), "Invalid regular expression".to_string()),
            Ok(re) if re.captures_len() < 2 => issues.add("custom", &at(path, key), "pattern needs a capture group: its first group is what the person is shown".to_string()),
            Ok(_) => return Some(pattern),
        }
        None
    };
    let link_pattern = grouped("linkPattern", true);
    let code_pattern = grouped("codePattern", false);
    let error_pattern = grouped("errorPattern", false);
    let needs_code = match obj.get("needsCode") {
        None => false,
        Some(b) => b.as_bool().unwrap_or_else(|| {
            issues.expected(&at(path, "needsCode"), "boolean", b);
            false
        }),
    };
    let timeout_secs = match obj.get("timeoutSecs") {
        None => 1200,
        Some(n) => n.as_u64().filter(|n| *n > 0).unwrap_or_else(|| {
            issues.add("invalid_type", &at(path, "timeoutSecs"), "Invalid input: expected a positive integer".to_string());
            1200
        }),
    };
    Some(LinkSpec { command: command?, env, credential_file, link_pattern: link_pattern?, code_pattern, error_pattern, needs_code, timeout_secs })
}

fn parse_capture(issues: &mut Issues, v: &Value, path: &[Value]) -> Option<Capture> {
    let Some(obj) = v.as_object() else {
        issues.expected(path, "object", v);
        return None;
    };
    if obj.get("kind").and_then(Value::as_str) != Some("cookies") {
        issues.add("invalid_union", &at(path, "kind"), "Invalid input".to_string());
        return None;
    }
    let urls = match obj.get("urls") {
        None => {
            missing(issues, &at(path, "urls"), "array");
            Vec::new()
        }
        Some(u) => {
            let urls = str_array(issues, u, &at(path, "urls"), true);
            for (i, url) in urls.iter().enumerate() {
                if !is_url(url) {
                    issues.add("invalid_format", &at_index(&at(path, "urls"), i), "Invalid URL".to_string());
                }
            }
            urls
        }
    };
    let require = match obj.get("require") {
        None => {
            missing(issues, &at(path, "require"), "array");
            Vec::new()
        }
        Some(r) => str_array(issues, r, &at(path, "require"), true),
    };
    let json_format = match obj.get("format").and_then(Value::as_str) {
        None if obj.get("format").is_none() => false,
        Some("cookie-header") => false,
        Some("json") => true,
        _ => {
            issues.add("invalid_value", &at(path, "format"), "Invalid option: expected one of \"cookie-header\"|\"json\"".to_string());
            false
        }
    };
    Some(Capture { urls, require, json_format })
}

fn parse_deliver(issues: &mut Issues, v: &Value, path: &[Value]) -> Option<Deliver> {
    let Some(obj) = v.as_object() else {
        issues.expected(path, "object", v);
        return None;
    };
    match obj.get("kind").and_then(Value::as_str) {
        Some("return") => Some(Deliver::Return),
        Some("http") => {
            let url = req_str(issues, obj, "url", path);
            let method = match obj.get("method") {
                None => "POST".to_string(),
                Some(m) => str_value(issues, m, &at(path, "method")).unwrap_or_default(),
            };
            let headers = obj.get("headers").map(|h| string_record(issues, h, &at(path, "headers"))).unwrap_or_default();
            let json_body = match obj.get("jsonBody") {
                None => vec![("credential".to_string(), "${credential}".to_string())],
                Some(b) => string_record(issues, b, &at(path, "jsonBody")),
            };
            Some(Deliver::Http { url: url.unwrap_or_default(), method, headers, json_body })
        }
        _ => {
            issues.add("invalid_union", &at(path, "kind"), "Invalid input".to_string());
            None
        }
    }
}

fn parse_verify(issues: &mut Issues, v: &Value, path: &[Value]) -> Option<Verify> {
    let Some(obj) = v.as_object() else {
        issues.expected(path, "object", v);
        return None;
    };
    let url = req_str(issues, obj, "url", path);
    let headers = obj.get("headers").map(|h| string_record(issues, h, &at(path, "headers"))).unwrap_or_default();
    let true_field = req_str(issues, obj, "trueField", path);
    Some(Verify { url: url.unwrap_or_default(), headers, true_field: true_field.unwrap_or_default() })
}

/// `${NAME}` references resolved against `lookup`; an unset or empty one is an error, not an empty string (a bare
/// `Authorization: Bearer ` would read as a bad credential rather than a missing one).
pub fn interpolate_env(input: &str, lookup: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = input;
    while let Some(start) = rest.find(ENV_REFERENCE_OPEN) {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) if !after[..end].is_empty() && after[..end].chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') => {
                let name = &after[..end];
                match lookup(name).filter(|v| !v.is_empty()) {
                    Some(value) => out.push_str(&value),
                    None => return Err(format!("spec references ${{{name}}}, which is not set in this container's environment")),
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str("${");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

pub fn env_or_vault(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty()).or_else(|| secrets::load_values(&[name]).get(name).cloned().flatten())
}

/// One HTTP request. Returns the status and the body.
pub fn http_request(method: &str, url: &str, headers: &[(String, String)], body: Option<&str>, timeout_sec: u32) -> Result<(u16, String), String> {
    let mut request = cli_http::Request::new(method, url).timeout(std::time::Duration::from_secs(u64::from(timeout_sec)));
    for (k, v) in headers {
        request = request.header(k, v);
    }
    if let Some(b) = body {
        request = request.body(b.as_bytes().to_vec());
    }
    let response = request.send()?;
    Ok((response.status, response.text()))
}

/// `origin + pathname`, the only parts of a URL safe to log.
pub fn safe_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return "<unparseable>".to_string() };
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    format!("{}://{}{}", scheme.to_lowercase(), authority.rsplit('@').next().unwrap_or_default().to_lowercase(), path)
}

/// The credential a capture spec asks for, from the cookies the browser holds; every required name must be present.
pub fn assemble_credential(spec: &Capture, cookies: &[(String, String)]) -> Result<String, String> {
    let find = |name: &str| cookies.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
    let missing: Vec<&String> = spec.require.iter().filter(|n| find(n).is_none()).collect();
    if !missing.is_empty() {
        return Err(format!("no session cookie found in the login browser: missing {}", missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
    }
    if spec.json_format {
        let mut map = Map::new();
        for name in &spec.require {
            map.insert(name.clone(), json!(find(name)));
        }
        return Ok(Value::Object(map).to_string());
    }
    Ok(spec.require.iter().map(|n| format!("{n}={}", find(n).unwrap_or_default())).collect::<Vec<_>>().join("; "))
}

/// Hands the credential to wherever the spec says it belongs.
pub fn deliver(spec: &Deliver, credential: &str, lookup: &dyn Fn(&str) -> Option<String>) -> Result<(), String> {
    let Deliver::Http { url, method, headers, json_body } = spec else { return Ok(()) };
    let url = interpolate_env(url, lookup)?;
    let mut body = Map::new();
    for (k, v) in json_body {
        body.insert(k.clone(), json!(interpolate_env(v, lookup)?.replace("${credential}", credential)));
    }
    let mut all = vec![("content-type".to_string(), "application/json".to_string())];
    for (k, v) in headers {
        all.push((k.clone(), interpolate_env(v, lookup)?));
    }
    let (status, _) = http_request(method, &url, &all, Some(&Value::Object(body).to_string()), 30).map_err(|e| format!("delivering the credential to {} failed: {e}", safe_url(&url)))?;
    if !(200..300).contains(&status) {
        return Err(format!("delivering the credential to {} failed: {status}", safe_url(&url)));
    }
    Ok(())
}

/// An HTTP probe answering "is this credential still good?": the response's top-level `trueField` must be `true`.
pub fn verify(spec: &Verify, lookup: &dyn Fn(&str) -> Option<String>) -> Result<bool, String> {
    let url = interpolate_env(&spec.url, lookup)?;
    let mut headers = Vec::new();
    for (k, v) in &spec.headers {
        headers.push((k.clone(), interpolate_env(v, lookup)?));
    }
    let (status, body) = http_request("GET", &url, &headers, None, 30)?;
    if !(200..300).contains(&status) {
        return Ok(false);
    }
    let payload: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(payload[&spec.true_field] == json!(true))
}

pub fn expand_tilde(p: &str) -> std::path::PathBuf {
    let home = || std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    match p.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if p == "~" => home(),
        None => p.into(),
    }
}
