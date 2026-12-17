//! Repository architecture checks and the layout command.

mod domain;
mod infrastructure;

/// The files Git knows under `root` (tracked, or new and not ignored) that match `pathspecs`, as absolute paths; None when `root` is not a Git work tree.
/// Walking the disk instead also visits every ignored scratch tree (screenshots, agent worktrees), which dominates the pre-commit budget scan.
pub fn git_files(root: &std::path::Path, pathspecs: &[&str]) -> Option<Vec<std::path::PathBuf>> {
    let out = ::waits::output(std::process::Command::new("git")
        .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--"])
        .args(pathspecs)
        .current_dir(root)
        .stdin(std::process::Stdio::null()), std::time::Duration::from_secs(300))
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut files: Vec<std::path::PathBuf> = String::from_utf8_lossy(&out.stdout).split_terminator('\0').map(|f| root.join(f)).filter(|f| f.is_file()).collect();
    files.sort();
    files.dedup();
    Some(files)
}

pub use infrastructure::{arch_rules, build_cache, cargo_inputs, core_purity, db_drift, graph_parity, hook_launcher, layout, library_paths, library_versions, ts_packages, unbounded, waits, workspace_crossings, workspace_deps};

pub use domain::ast_globs;

#[cfg(test)]
mod tests {
    use super::git_files;
    use std::process::Command;

    #[test]
    fn git_files_lists_new_files_and_leaves_out_ignored_scratch_trees() {
        // Given a repository with a tracked manifest, a new manifest and an ignored scratch tree holding one
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| assert!(::waits::status(Command::new("git").args(args).current_dir(root), std::time::Duration::from_secs(300)).unwrap().success());
        git(&["init", "-q"]);
        for (path, text) in [(".gitignore", "scratch/\n"), ("a/package.json", "{}"), ("scratch/b/package.json", "{}")] {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), text).unwrap();
        }
        git(&["add", "a/package.json", ".gitignore"]);
        std::fs::create_dir_all(root.join("c")).unwrap();
        std::fs::write(root.join("c/package.json"), "{}").unwrap();

        // When the manifests are listed
        let found = git_files(root, &["package.json", "**/package.json"]).unwrap();

        // Then the tracked and the new one are there and the ignored one is not
        assert_eq!(found, [root.join("a/package.json"), root.join("c/package.json")]);
    }

    #[test]
    fn git_files_is_none_outside_a_work_tree() {
        // Given a directory that is not a Git work tree, when listed, then the caller falls back to walking the disk
        let dir = tempfile::tempdir().unwrap();
        assert!(git_files(dir.path(), &["."]).is_none());
    }
}
