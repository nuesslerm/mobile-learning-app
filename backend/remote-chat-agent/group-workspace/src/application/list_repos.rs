use agent_api_workspace::{Kind, Repo, RepoListResult};
use rca_exec_channel::Executors;
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Lists every known workspace with its executor, whether that is attached, and where it lies.
pub struct ListRepos;

impl Message for ListRepos {
    type Output = RepoListResult;
    type Error = Infallible;
}

pub struct ListReposHandler {
    executors: Arc<dyn Executors>,
}

impl ListReposHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<ListRepos> for ListReposHandler {
    async fn handle(&self, _: ListRepos) -> Result<RepoListResult, Infallible> {
        let attached = self.executors.executors();
        let repos = self.executors.known_workspaces().into_iter().filter_map(|workspace| {
            let executor = self.executors.owner(&workspace)?;
            let place = self.executors.place(&workspace);
            let kind = match (&place.worktree, &place.prefix) {
                (Some(_), _) => Kind::Worktree,
                (None, Some(_)) => Kind::Directory,
                (None, None) => Kind::Root,
            };
            Some(Repo { attached: attached.contains(&executor), workspace, executor, kind, path: place.prefix })
        });
        Ok(RepoListResult { repos: repos.collect() })
    }
}
