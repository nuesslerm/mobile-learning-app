use crate::nx_cache::{last_line, Workspace};
use serde_json::Value;

pub(crate) struct ChainHashes<'a> {
    workspace: &'a Workspace,
    before: Value,
}

impl<'a> ChainHashes<'a> {
    pub(crate) fn new(workspace: &'a Workspace) -> Self {
        Self { workspace, before: Self::read(workspace) }
    }

    fn read(workspace: &Workspace) -> Value {
        let result = workspace.wf(&["test", "drift", "--projects", "crate-t3-serve", "--targets", "cargo-integration,replay-t3-core-*"], &[]);
        assert_eq!(result.exit_code, 0, "{}\n{}", result.stdout, result.stderr);
        let hashes = last_line(&result)["hashes"].clone();
        let tasks = hashes.as_object().unwrap();
        assert!(tasks.contains_key("crate-t3-serve:cargo-integration") && tasks.keys().any(|key| key.starts_with("crate-t3-serve:replay-t3-core-")), "{hashes}");
        hashes
    }

    pub(crate) fn changed(&self, file: &str) -> Vec<String> {
        let mut after = Value::Null;
        if file.ends_with(".toml") {
            self.workspace.with_replace(file, "edition = \"2021\"", "edition = \"2021\" ", || after = Self::read(self.workspace));
        } else {
            self.workspace.with_edit(file, || after = Self::read(self.workspace));
        }
        self.before.as_object().unwrap().iter().filter(|(task, hash)| after.get(task.as_str()) != Some(hash)).map(|(task, _)| task.clone()).collect()
    }
}
