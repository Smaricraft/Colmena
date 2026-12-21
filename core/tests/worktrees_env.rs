//! C-38 environment test. It changes the process environment, so it lives in
//! its own test binary, away from the other tests.

mod common;

use colmena_core::worktrees::RemoveOptions;
use common::{git, have_git, req, TestRepo};

/// C-38: with `GIT_DIR`, `GIT_WORK_TREE` and config variables pointing at
/// another repository, `create` and `remove` still act on `repo_root`.
#[test]
fn c38_env_is_cleared() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let other = TestRepo::named("other");
    let other_git = other.root.join(".git");
    let other_head = other.head();

    // Edition 2021: `set_var` is safe. Only this test runs in this binary.
    std::env::set_var("GIT_DIR", &other_git);
    std::env::set_var("GIT_WORK_TREE", &other.root);
    std::env::set_var("GIT_INDEX_FILE", other_git.join("index"));
    std::env::set_var("GIT_CONFIG_COUNT", "1");
    std::env::set_var("GIT_CONFIG_KEY_0", "core.hooksPath");
    std::env::set_var("GIT_CONFIG_VALUE_0", "/nonexistent-hooks");
    std::env::set_var("GIT_CONFIG_PARAMETERS", "'core.bare'='true'");

    let mgr = repo.manager();
    let wt = mgr.create(req("env")).unwrap();

    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_VALUE_0",
        "GIT_CONFIG_PARAMETERS",
    ] {
        std::env::remove_var(var);
    }

    assert!(wt.path.join("README.md").is_file());
    assert!(repo.branch_exists("claude/env"));
    assert!(!other.branch_exists("claude/env"));
    assert_eq!(
        git(&other.root, &["worktree", "list", "--porcelain"])
            .matches("worktree ")
            .count(),
        1
    );
    assert_eq!(other.head(), other_head);
    assert_eq!(mgr.list().unwrap().len(), 2);
    mgr.remove(&wt.path, RemoveOptions::default()).unwrap();
}
