use super::{run_wf, RunOpts, RunResult};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

/// Prints the graph the test wrote.
const GRAPH: &str = "import { readFileSync } from 'node:fs';\nprocess.stdout.write(readFileSync('graph.json', 'utf8'));\n";

/// Logs the request, then passes every target but the one named in `$FAIL`; a target saved on this machine is replayed unless the run is fresh.
const RUN: &str = r#"import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
const request = JSON.parse(readFileSync(process.argv[2], 'utf8'));
appendFileSync('ran.log', `${request.targets.join(' ')} parallel=${request.parallel} fresh=${request.fresh}\n`);
console.log('what the targets printed');
const saved = new Set(JSON.parse(readFileSync('graph.json', 'utf8')).targets.filter((t: { saved: boolean }) => t.saved).map((t: { id: string }) => t.id));
const rows = request.targets.map((id: string) => ({ id, hash: '1', outcome: saved.has(id) && !request.fresh ? 'replayed' : 'ran', passed: id !== process.env.FAIL, ms: 5 }));
writeFileSync(request.results, JSON.stringify(rows));
process.exit(rows.every((row: { passed: boolean }) => row.passed) ? 0 : 1);
"#;

pub struct Workspace {
    dir: tempfile::TempDir,
}

fn target(id: &str, dir: &str, kind: &str, suite: &str, files: &[usize], hash: &str, saved: bool) -> Value {
    json!({"id": id, "package": id.split(':').next(), "dir": dir, "kind": kind, "suite": suite, "tools": [], "tags": ["language:typescript"], "inputs": true, "files": files, "packages": [], "runtime": [], "hash": hash, "saved": saved})
}

impl Workspace {
    /// Two packages on `origin/dev`: `app` with a check, a test, a part of that test and a build, and `lib` with a test that passed on this machine.
    pub fn new() -> Workspace {
        let w = Workspace { dir: tempfile::tempdir().unwrap() };
        w.write("tooling/build-engine/graph.ts", GRAPH);
        w.write("tooling/build-engine/run.ts", RUN);
        w.write("app/a.ts", "1");
        w.write("lib/b.ts", "1");
        let targets = [
            target("app:lint", "app", "check", "lint", &[0], "11", false),
            target("app:test", "app", "test", "unit", &[0, 1], "12", false),
            target("app:build", "app", "build", "build", &[0], "13", false),
            target("lib:test", "lib", "test", "e2e", &[1], "14", true),
            json!({"id": "app:test:core", "package": "app", "dir": "app", "kind": "test", "local": "a part of app:test", "inputs": true, "files": [0]}),
        ];
        w.write("graph.json", &json!({"files": ["app/a.ts", "lib/b.ts"], "targets": targets}).to_string());
        w.write(".gitignore", "ran.log\n");
        for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-q", "-m", "x"], &["update-ref", "refs/remotes/origin/dev", "HEAD"]] {
            let done = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(w.root()).status().unwrap();
            assert!(done.success(), "git {args:?}");
        }
        w
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn write(&self, file: &str, text: &str) {
        let path = self.root().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Runs with this machine's own results only; `env` turns a shared store on.
    pub fn wf(&self, args: &[&str], env: &[(&str, &str)]) -> RunResult {
        let opts = env.iter().fold(RunOpts::default().cwd(self.root()).env("WF_CACHE_DEFAULT", "local"), |opts, (key, value)| opts.env(key, value));
        run_wf(args, &opts)
    }

    /// The requests the engine got since the last call.
    pub fn asked(&self) -> Vec<String> {
        let log = self.root().join("ran.log");
        let lines = std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect();
        let _ = std::fs::remove_file(log);
        lines
    }
}
