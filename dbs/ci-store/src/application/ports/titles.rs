/// Names a commit by its subject; empty when it is unknown.
pub trait CommitTitles: Send + Sync {
    fn title_of(&self, sha: &str) -> String;
}
