//! Shared helpers: temporary git repositories under the OS temp folder,
//! never under `C:\colmena`.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use colmena_contracts::AgentKind;
use colmena_core::worktrees::{CreateWorktree, WorktreeManager};

/// Runs git for test setup and returns trimmed stdout. Panics on failure.
pub fn git(cwd: &Path, args: &[&str]) -> String {
    let out = git_raw(cwd, args);
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Runs git for test setup, whatever the result.
pub fn git_raw(cwd: &Path, args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new("git");
    cmd.args([
        "-c",
        "core.longpaths=true",
        "-c",
        "user.name=Colmena Test",
        "-c",
        "user.email=test@colmena.invalid",
        "-c",
        "commit.gpgsign=false",
    ])
    .args(args)
    .current_dir(cwd);
    for var in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        cmd.env_remove(var);
    }
    cmd.output().expect("git runs")
}

/// `false`, with a message, when git is missing: the test then skips.
/// A git that is too old makes `WorktreeManager::new` fail the test.
pub fn have_git() -> bool {
    let ok = Command::new("git").arg("version").output().is_ok();
    if !ok {
        eprintln!("skipping: git is not installed");
    }
    ok
}

/// A temporary repository with one commit on `master`.
pub struct TestRepo {
    pub dir: tempfile::TempDir,
    pub root: PathBuf,
    pub base: PathBuf,
}

impl TestRepo {
    pub fn new() -> Self {
        Self::named("repo")
    }

    pub fn named(name: &str) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = dir.path().join(name);
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q", "-b", "master"]);
        std::fs::write(root.join("README.md"), "hello\n").unwrap();
        git(&root, &["add", "README.md"]);
        git(&root, &["commit", "-q", "-m", "init"]);
        let base = dir.path().join("wt");
        Self { dir, root, base }
    }

    pub fn manager(&self) -> WorktreeManager {
        WorktreeManager::new(&self.root, Some(self.base.clone())).expect("manager")
    }

    pub fn head(&self) -> String {
        git(&self.root, &["rev-parse", "HEAD"])
    }

    pub fn branch_exists(&self, branch: &str) -> bool {
        git_raw(
            &self.root,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{branch}"),
            ],
        )
        .status
        .success()
    }

    /// A worktree made with plain git, outside the manager.
    pub fn git_worktree(&self, path: &Path, branch: &str) {
        git(
            &self.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                path.to_str().unwrap(),
                "master",
            ],
        );
    }
}

pub fn req(slug: &str) -> CreateWorktree {
    CreateWorktree {
        agent: AgentKind::ClaudeCode,
        slug: slug.to_owned(),
        base_ref: "master".to_owned(),
    }
}
