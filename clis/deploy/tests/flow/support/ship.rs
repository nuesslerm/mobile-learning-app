use super::{create_stub, repo_root, run_wf, RunOpts, RunResult};
use std::time::Duration;

pub(crate) struct Ship {
    pub(crate) dir: tempfile::TempDir,
    /// The pointer dir the plan reads the branch's latest-update pointer from (`WF_EAS_POINTER_DIR`): no pointer until `latest_update` writes one.
    pointers: std::path::PathBuf,
}

impl Ship {
    pub(crate) fn new() -> Self {
        let dir = tempfile::Builder::new().prefix("deploy-").tempdir().unwrap();
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        // `diff --name-only` lists the files of $GIT_CHANGED under the paths asked about; `show REV:PATH` prints
        // $STUB_DIR/show/REV/PATH when it exists. Everything else that reads a tree (`show`, `ls-tree`) is the real git on this repository,
        // with the running commits the tests name read as $GIT_AS (HEAD unless set), and `hash-object` answers $STUB_HASH when set.
        create_stub(
            &dir.path().join("bin/git"),
            "echo \"$*\" >> \"$STUB_DIR/git.log\"\n\
             [ -n \"$GIT_PASSTHROUGH\" ] && exec /usr/bin/git \"$@\"\n\
             case \"$1\" in\n\
             cat-file) exit \"${GIT_KNOWN:-0}\";;\n\
             diff) [ -n \"$GIT_DIFF_FAIL\" ] && exit 128; while [ \"$1\" != -- ]; do shift; done; shift\n\
               for f in $GIT_CHANGED; do for p in \"$@\"; do case \"$f\" in \"$p\"|\"$p\"/*) echo \"$f\"; break;; esac; done; done | sort;;\n\
             *) if [ \"$1\" = show ]; then f=\"$STUB_DIR/show/${2%%:*}/${2#*:}\"; [ -f \"$f\" ] && { cat \"$f\"; exit 0; }; fi\n\
               if [ \"$1\" = hash-object ] && [ -n \"$STUB_HASH\" ]; then cat > /dev/null; echo \"$STUB_HASH\"; exit 0; fi\n\
               n=$#; i=0; while [ $i -lt $n ]; do b=${1%%:*}; case \"$b\" in abc123|def456|fed789|aaaaaaa|dev|main|feature/x-1.2|0123456789abcdef) if [ \"$b\" = \"$1\" ]; then a=${GIT_AS:-HEAD}; else a=${GIT_AS:-HEAD}:${1#*:}; fi;; *) a=$1;; esac; shift; set -- \"$@\" \"$a\"; i=$((i+1)); done\n\
               exec /usr/bin/git -C \"$REAL_REPO\" \"$@\";;\n\
             esac",
        );
        // `list` answers $PNPM_OUT, or $PNPM_OUT_<sha> for the commit it is asked about; for the commit $PNPM_FAIL_ON it prints
        // $PNPM_FAIL_OUT and exits 1 (pnpm 11 prints an error object on stdout when it cannot filter)
        create_stub(
            &dir.path().join("bin/pnpm"),
            "echo \"$*\" >> \"$STUB_DIR/pnpm.log\"\n\
             sha=$(echo \"$*\" | sed -n 's/.*\\.\\.\\.\\[\\([0-9a-f]*\\)\\].*/\\1/p')\n\
             if [ -n \"$sha\" ] && [ \"$sha\" = \"$PNPM_FAIL_ON\" ]; then printf \"%s\" \"$PNPM_FAIL_OUT\"; exit 1; fi\n\
             eval \"out=\\${PNPM_OUT_$sha-\\$PNPM_OUT}\"\n\
             printf \"%s\" \"$out\"",
        );
        let pointers = dir.path().join("pointers");
        std::fs::create_dir(&pointers).unwrap();
        Self { dir, pointers }
    }

    fn opts(&self, env: &[(&str, &str)]) -> RunOpts {
        let mut opts = RunOpts::default().clean_env().env("SECRETS_BACKEND", "bitwarden").env("SECRETS_LOG_BETTERSTACK", "false").env("WF_PREFLIGHT", "off").env("WF_TAILNET_SOCKS", "127.0.0.1:1").bin_dir(&self.dir.path().join("bin")).cwd(self.dir.path()).timeout(Duration::from_secs(120)).env("STUB_DIR", &self.dir.path().display().to_string()).env("REAL_REPO", &repo_root().display().to_string()).env("WF_DEPLOY_POLL_MS", "10").env("WF_DEPLOY_RETRY_MS", "10").env("WF_EAS_POINTER_DIR", &self.pointers.display().to_string());
        for (key, value) in env {
            opts = opts.env(key, value);
        }
        opts
    }

    /// Runs `wf <args>` after forgetting the stub logs of the previous step.
    pub(crate) fn wf(&self, args: &[&str], env: &[(&str, &str)]) -> RunResult {
        for log in ["git.log", "pnpm.log"] {
            let _ = std::fs::remove_file(self.dir.path().join(log));
        }
        // a build names its images' hashes in the script a golden holds, so it takes a fixed one; a plan hashes the real tree
        let fixed = [("STUB_HASH", "0123456789abcdef01234567")];
        let env: Vec<(&str, &str)> = env.iter().copied().chain(fixed.into_iter().filter(|_| !args.contains(&"legs"))).collect();
        run_wf(args, &self.opts(&env))
    }

    pub(crate) fn log(&self, name: &str) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join(name)).map(|t| t.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
    }
}
