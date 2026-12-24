//! C-38 environment test for mixed-case names. It changes the process
//! environment, so it lives in its own test binary, away from the other tests.

mod common;

use colmena_core::worktrees::RemoveOptions;
use common::{have_git, req, TestRepo};

/// C-38: Windows environment names are case-insensitive, so a mixed-case
/// `git_config_key_0` that injects `core.bare=true`, a `Git_Config_Global`
/// file that does the same, and a bogus `Git_Exec_Path` must not reach git.
/// If they did, `create` would fail.
#[test]
fn c38_env_mixed_case_config_is_cleared() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();

    // Edition 2021: `set_var` is safe. Only this test runs in this binary.
    let bad_config = std::env::temp_dir().join("colmena-c38-bad-gitconfig");
    std::fs::write(&bad_config, "[core]\n\tbare = true\n").unwrap();
    let vars = [
        ("Git_Config_Global", bad_config.to_str().unwrap()),
        ("git_config_count", "1"),
        ("git_config_key_0", "core.bare"),
        ("Git_Config_Value_0", "true"),
        ("Git_Exec_Path", "/nonexistent-colmena-exec-path"),
    ];
    for (k, v) in vars {
        std::env::set_var(k, v);
    }
    let created = mgr.create(req("mixed"));
    for (k, _) in vars {
        std::env::remove_var(k);
    }

    let wt = created.expect("create ignores mixed-case git config variables");
    assert!(wt.path.join("README.md").is_file());
    mgr.remove(&wt.path, RemoveOptions::default()).unwrap();
}
