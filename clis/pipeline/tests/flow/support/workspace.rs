use super::{git_command, RunResult, SlotSandbox};
use serde_json::{json, Value};
use std::path::PathBuf;

/// Prints the graph the test wrote.
const GRAPH: &str = "import { readFileSync } from 'node:fs';\nprocess.stdout.write(readFileSync('graph.json', 'utf8'));\n";

/// The build engine: logs the request, then prints each target's header and lines (`sleep` waits a second) and answers what the graph says it does.
const RUN: &str = r#"import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
const request = JSON.parse(readFileSync(process.argv[2], 'utf8'));
appendFileSync('ran.log', `${request.targets.join(' ')} fresh=${request.fresh} sha=${process.env.WF_E2E_SHA ?? ''}\n`);
const known = new Map(JSON.parse(readFileSync('graph.json', 'utf8')).targets.map((target: { id: string }) => [target.id, target]));
let now = 1793354400000;
const rows = [];
for (const id of request.targets) {
  const target: any = known.get(id);
  const name = id.split(':')[0];
  console.log(`> nx run ${id}`);
  for (const line of target.prints ?? []) {
    if (line === 'sleep') await new Promise((done) => setTimeout(done, 1000));
    else console.log(`${name}: ${line}`);
  }
  if (target.runs) await import(`${process.cwd()}/${target.runs}`);
  const ms = target.ms ?? 5;
  rows.push({ id, hash: target.hashInJob ?? target.hash, outcome: target.replayed ? 'replayed' : 'ran', passed: !target.fails, ms, startedMs: now, endedMs: now + ms });
}
writeFileSync(request.results, JSON.stringify(rows));
process.exit(rows.every((row) => row.passed) ? 0 : 1);
"#;

/// A fully declared target of the graph: a test of the package before the colon that reads `package.json`, with `more` on top.
pub fn target(id: &str, more: Value) -> Value {
    let mut whole = json!({"id": id, "package": id.split(':').next(), "dir": ".", "kind": "test", "files": [0], "inputs": true, "tools": [], "tags": ["language:rust"], "hash": format!("hash-{}", id.replace([':', '@', '/'], "-")), "suite": "unit"});
    whole.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    whole
}

/// A git repository of one commit whose build engine is a double, with the tools `wf` starts beside it.
pub struct Workspace {
    pub s: SlotSandbox,
    root: PathBuf,
}

impl Workspace {
    pub fn new(prefix: &str, targets: Vec<Value>) -> Workspace {
        let s = SlotSandbox::new(prefix);
        let root = s.repo.parent().unwrap().join("ws");
        let w = Workspace { s, root };
        w.write("home/.keep", "");
        w.write("repo/package.json", r#"{"name":"ws"}"#);
        w.write("repo/tooling/build-engine/graph.ts", GRAPH);
        w.write("repo/tooling/build-engine/run.ts", RUN);
        w.write("repo/graph.json", &json!({"files": ["package.json"], "targets": targets}).to_string());
        w.write("repo/.gitignore", "ran.log\n");
        w.git(&["init", "-q"]);
        w.commit("one");
        w
    }

    pub fn write(&self, rel: &str, text: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap_or_default()
    }

    pub fn path(&self, sub: &str) -> String {
        self.root.join(sub).display().to_string()
    }

    pub fn git(&self, args: &[&str]) -> String {
        let out = git_command().args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(self.root.join("repo")).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    pub fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    /// `wf <args>` on this workspace, with `extra` environment last.
    pub fn wf(&self, args: &[&str], extra: &[(&str, String)]) -> RunResult {
        let mut envs = vec![
            ("WF_TEST_REPO", self.path("repo")),
            ("WF_CACHE_DEFAULT", "local".to_string()),
            // a commit with explicit paths runs the hook with the real repository's temporary index in the environment
            ("GIT_INDEX_FILE", self.path("repo/.git/index")),
            ("HOME", self.path("home")),
        ];
        envs.extend(extra.iter().cloned());
        let refs: Vec<(&str, &str)> = envs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.s.run(args, &refs)
    }

    /// Writes `plan.json` with these jobs, each a name and its targets.
    pub fn plan(&self, jobs: &[(&str, &[&str])]) -> String {
        let graph: Value = serde_json::from_str(&self.read("repo/graph.json")).unwrap();
        let targets: Vec<Value> = graph["targets"].as_array().unwrap().iter()
            .map(|t| json!({"id": t["id"], "suite": t["suite"], "hash": t["hash"], "why": "no saved pass of these inputs", "seconds": 5, "measured": true, "fresh": false})).collect();
        let jobs: Vec<Value> = jobs.iter().map(|(name, targets)| json!({"name": name, "group": name.split(' ').next(), "tools": [], "targets": targets, "seconds": 10})).collect();
        self.write("plan.json", &json!({"sha": "abc1234", "run": null, "jobs": jobs, "targets": targets, "saved": [], "elsewhere": []}).to_string());
        self.path("plan.json")
    }

    /// The requests the build engine got since the last call.
    pub fn asked(&self) -> Vec<String> {
        let lines = self.read("repo/ran.log").lines().map(str::to_string).collect();
        let _ = std::fs::remove_file(self.root.join("repo/ran.log"));
        lines
    }
}
