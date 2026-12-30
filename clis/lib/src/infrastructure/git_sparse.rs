//! Our registry kept in the repository: the sparse layout (`registry/crates/`, `registry/index/`) written to the working tree,
//! committed and pushed to `dev` with the raised manifest, so no commit there names a version that is not the latest. The public repository then serves it at `raw.githubusercontent.com`, so no write link is involved.
use super::sparse_index::SparseIndexWriter;
use crate::infrastructure::index_source::PublicIndex;
use crate::ports::{Failure, Published, Publisher, Release};
use blob_cache::infrastructure::DirStore;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const DIR: &str = "registry";

pub struct GitSparse {
    root: PathBuf,
    inner: SparseIndexWriter,
}

fn git(root: &Path, args: &[&str]) -> Result<String, Failure> {
    // The vault credentials the guard needed are not for git's hooks: they run hermetic tests that must not see them.
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os().filter(|(name, _)| name.to_str().is_some_and(secrets::opens_vault)) {
        command.env_remove(name);
    }
    let out = waits::output(command.arg("-C").arg(root).args(args).stdin(Stdio::null()), std::time::Duration::from_secs(900)).map_err(|e| Failure::new(format!("git {}: {e}", args.join(" "))))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    Err(Failure::new(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim())))
}

impl GitSparse {
    pub fn new(root: PathBuf, index_url: &str) -> Result<GitSparse, Failure> {
        let registry = root.join(DIR);
        let inner = SparseIndexWriter::new(Box::new(DirStore::new(&registry)), Box::new(PublicIndex::new(Box::new(DirStore::new(registry.join("index"))))), index_url)?;
        Ok(GitSparse { root, inner })
    }

    /// The registry as `origin/dev` holds it must be the registry here: an entry appended to a stale index would not merge.
    fn up_to_date(&self) -> Result<(), Failure> {
        git(&self.root, &["fetch", "-q", "origin", "dev"])?;
        if git(&self.root, &["diff", "--name-only", "HEAD", "origin/dev", "--", DIR])?.trim().is_empty() {
            return Ok(());
        }
        Err(Failure::new("origin/dev holds registry entries this checkout does not").next("git pull --rebase origin dev, then release again"))
    }

    fn undo(&self, paths: &[&str]) {
        let _ = git(&self.root, &["reset", "-q", "--soft", "HEAD~1"]);
        self.discard(paths);
    }

    fn discard(&self, paths: &[&str]) {
        let _ = git(&self.root, &[&["reset", "-q", "--"], paths].concat());
        let _ = git(&self.root, &[&["checkout", "-q", "--"], paths].concat());
        let _ = git(&self.root, &["clean", "-fdq", "--", DIR]);
    }

    /// The raised manifest and the lockfile that names its version, relative to the root.
    fn version_files(&self, manifest: &Path) -> Result<Vec<String>, Failure> {
        let lock = manifest.ancestors().skip(1).take_while(|dir| dir.starts_with(&self.root)).map(|dir| dir.join("Cargo.lock")).find(|lock| lock.is_file());
        let files: Vec<&str> = std::iter::once(manifest).chain(lock.as_deref()).filter_map(|file| file.strip_prefix(&self.root).ok()?.to_str()).collect();
        Ok(git(&self.root, &[&["ls-files", "--"], files.as_slice()].concat())?.lines().map(String::from).collect())
    }
}

impl Publisher for GitSparse {
    fn id(&self) -> &'static str {
        "git-sparse"
    }

    fn already_released(&self, name: &str, version: &str) -> Result<bool, Failure> {
        self.up_to_date()?;
        self.inner.already_released(name, version)
    }

    fn publish(&self, release: &Release) -> Result<Published, Failure> {
        let staged = git(&self.root, &["diff", "--cached", "--name-only"])?;
        if let Some(other) = staged.lines().find(|f| !f.starts_with("registry/")) {
            return Err(Failure::new(format!("{other} is staged: the registry commit would carry it")).next("commit or unstage it, then release again"));
        }
        let published = self.inner.publish(release)?;
        let message = format!("registry: {} {}", release.library.name, release.version);
        let raised = self.version_files(release.manifest)?;
        let paths: Vec<&str> = std::iter::once(DIR).chain(raised.iter().map(String::as_str)).collect();
        let done = git(&self.root, &[&["add", "--"], paths.as_slice()].concat())
            // no pathspec: that commit runs the hooks on a temporary index, which their own git calls then trip over
            .and_then(|_| git(&self.root, &["commit", "-q", "-m", &message]))
            .inspect_err(|_| self.discard(&paths))
            .and_then(|_| git(&self.root, &["push", "-q", "origin", "HEAD:dev"]).inspect_err(|_| self.undo(&paths)));
        done.map_err(|f| Failure::new(f.error).next("nothing was published and the manifest is as it was; fix what git reports and release again"))?;
        Ok(published)
    }
}
