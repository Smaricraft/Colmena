//! Unit tests that need the crate's internals. The public API is tested in
//! `core/tests/worktrees.rs`.

use super::*;
use std::process::Command;

/// Runs git for test setup, with the same cleared environment as the manager.
fn setup_git(cwd: &Path, args: &[&str]) {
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
    let out = cmd.output().expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `None` (with a message) when git is missing, so the test skips.
fn temp_repo() -> Option<(tempfile::TempDir, PathBuf, PathBuf)> {
    if Command::new("git").arg("version").output().is_err() {
        eprintln!("skipping: git is not installed");
        return None;
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path().join("repo");
    std::fs::create_dir(&root).unwrap();
    setup_git(&root, &["init", "-q", "-b", "master"]);
    std::fs::write(root.join("README.md"), "hello\n").unwrap();
    setup_git(&root, &["add", "README.md"]);
    setup_git(&root, &["commit", "-q", "-m", "init"]);
    let base = dir.path().join("wt");
    Some((dir, root, base))
}

/// C-33: every `AgentKind` variant has its prefix, including values read
/// through `#[serde(other)]`.
#[test]
fn c33_agentkind_prefix_map() {
    let table = [
        (AgentKind::ClaudeCode, "claude"),
        (AgentKind::Cursor, "cursor"),
        (AgentKind::GrokBuild, "grokbuild"),
        (AgentKind::Opencode, "opencode"),
        (AgentKind::Copilot, "copilot"),
        (AgentKind::Antigravity, "antigravity"),
        (AgentKind::Gemini, "gemini"),
        (AgentKind::Codex, "codex"),
        (AgentKind::Other, "other"),
    ];
    for (kind, prefix) in table {
        assert_eq!(branch_prefix(kind), prefix);
        assert!(PREFIXES.contains(&prefix));
    }
    assert_eq!(table.len(), PREFIXES.len());
    let unknown: AgentKind = serde_json::from_str("\"some_future_tool\"").unwrap();
    assert_eq!(branch_prefix(unknown), "other");
    for (kind, _) in table {
        let json = serde_json::to_string(&kind).unwrap();
        let back: AgentKind = serde_json::from_str(&json).unwrap();
        assert_eq!(branch_prefix(back), branch_prefix(kind));
    }
}

/// C-33: the repo key hash is FNV-1a 64-bit (reference vectors) and the name
/// part follows the rules.
#[test]
fn c33_repo_key_format() {
    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);

    let root = if cfg!(windows) {
        PathBuf::from(r"C:\Users\Me\My Repo.With_Odd+Name-Long")
    } else {
        PathBuf::from("/home/me/My Repo.With_Odd+Name-Long")
    };
    let key = repo_key(&root);
    let hash = fnv1a64(root.to_string_lossy().as_bytes());
    assert_eq!(key, format!("my-repo-with-odd-{:08x}", hash >> 32));
}

/// C-36: slug rules.
#[test]
fn c36_slug_rules() {
    for ok in ["a", "fix-login", "t1", "a-b-c", &"x".repeat(40), "0"] {
        assert!(validate_slug(ok).is_ok(), "{ok:?} should be valid");
    }
    for bad in [
        "",
        &"x".repeat(41),
        "-a",
        "a-",
        "a--b",
        "Fix",
        "a_b",
        "a.b",
        "a/b",
        "a b",
        "ñ",
        "..",
        "a\nb",
    ] {
        assert!(
            matches!(validate_slug(bad), Err(WorktreeError::InvalidName(_))),
            "{bad:?} should be invalid"
        );
    }
}

/// C-36: Windows reserved names are refused on every OS.
#[test]
fn c36_reserved_names() {
    let mut reserved = vec!["con".to_owned(), "prn".into(), "aux".into(), "nul".into()];
    for n in 1..=9 {
        reserved.push(format!("com{n}"));
        reserved.push(format!("lpt{n}"));
    }
    for name in &reserved {
        assert!(
            matches!(validate_slug(name), Err(WorktreeError::InvalidName(_))),
            "{name} should be reserved"
        );
    }
    for ok in ["com0", "lpt10", "cons", "com", "nul1", "auxx"] {
        assert!(validate_slug(ok).is_ok(), "{ok} is not reserved");
    }
}

/// C-35: the "inside" rule: strict component prefix, no sibling prefixes,
/// case-insensitive on Windows.
#[test]
fn c35_inside_rule() {
    let (base, inside, sibling, deeper) = if cfg!(windows) {
        (
            PathBuf::from(r"C:\wt\repo"),
            PathBuf::from(r"C:\wt\repo\a"),
            PathBuf::from(r"C:\wt\repo-evil\a"),
            PathBuf::from(r"C:\WT\Repo\a\b"),
        )
    } else {
        (
            PathBuf::from("/wt/repo"),
            PathBuf::from("/wt/repo/a"),
            PathBuf::from("/wt/repo-evil/a"),
            PathBuf::from("/wt/repo/a/b"),
        )
    };
    assert!(is_inside(&base, &inside));
    assert!(is_inside(&base, &deeper));
    assert!(!is_inside(&base, &sibling));
    assert!(!is_inside(&base, &base));
    assert!(!is_inside(&inside, &base));
}

/// C-40: the internal git runner returns `Git` with git's exit code and
/// stderr when git rejects a subcommand.
#[test]
fn c40_git_failure_is_typed() {
    let Some((_dir, root, base)) = temp_repo() else {
        return;
    };
    let mgr = WorktreeManager::new(&root, Some(base)).unwrap();
    match mgr.git().run(["colmena-no-such-subcommand"]) {
        Err(WorktreeError::Git { code, stderr }) => {
            assert!(matches!(code, Some(c) if c != 0), "code {code:?}");
            assert!(!stderr.is_empty());
            assert!(stderr.len() <= git::MAX_STDERR);
        }
        other => panic!("expected Git error, got {other:?}"),
    }
    // A failing call through `run_raw` keeps the same code.
    let raw = mgr.git().run_raw(["colmena-no-such-subcommand"]).unwrap();
    assert!(!raw.success);
}

/// C-40: with a 1 ms timeout git is killed and `Timeout` returned; the lock
/// is released, so the next call with the normal timeout works.
#[test]
fn c40_timeout_releases_lock() {
    let Some((_dir, root, base)) = temp_repo() else {
        return;
    };
    let mut mgr = WorktreeManager::new(&root, Some(base)).unwrap();
    mgr.set_timeout_unchecked(Duration::from_millis(1));
    // A git run takes well over 1 ms, but retry in case one is very fast.
    let timed_out = (0..20).any(|_| matches!(mgr.list(), Err(WorktreeError::Timeout)));
    assert!(timed_out, "a 1 ms timeout should stop git");

    mgr.set_timeout(DEFAULT_TIMEOUT);
    let list = mgr.list().expect("lock was released");
    assert!(list[0].main);
    // A second manager on the same repo also gets the lock.
    let other = WorktreeManager::new(&root, Some(mgr.base_dir().to_path_buf())).unwrap();
    other
        .create(CreateWorktree {
            agent: AgentKind::Cursor,
            slug: "after".into(),
            base_ref: "master".into(),
        })
        .expect("create works after a timeout");
}

/// C-40: the public setter never goes below the minimum.
#[test]
fn c40_public_timeout_has_a_floor() {
    let Some((_dir, root, base)) = temp_repo() else {
        return;
    };
    let mut mgr = WorktreeManager::new(&root, Some(base)).unwrap();
    mgr.set_timeout(Duration::from_millis(1));
    assert!(mgr.list().is_ok());
}

/// C-40: stdout past the cap fails the call with a clear `Git` error, and
/// stderr past its cap is truncated without failing. Uses real git output
/// of several KiB, and the manager still works afterwards.
#[test]
fn c40_output_cap_fails_clearly() {
    let Some((_dir, root, base)) = temp_repo() else {
        return;
    };
    let mgr = WorktreeManager::new(&root, Some(base)).unwrap();

    // `git help -a` lists every command: several KiB, offline.
    let full = mgr.git().run(["help", "-a"]).expect("help -a works");
    assert!(
        full.len() > 4096,
        "expected several KiB, got {}",
        full.len()
    );

    let mut small_out = mgr.git().clone();
    small_out.set_output_limits(1024, git::MAX_STDERR_BYTES);
    match small_out.run(["help", "-a"]) {
        Err(WorktreeError::Git { code: None, stderr }) => {
            assert!(stderr.contains("stdout"), "{stderr}");
            assert!(stderr.contains("larger than 1024 bytes"), "{stderr}");
        }
        other => panic!("expected a stdout cap error, got {other:?}"),
    }

    // stderr: a failing call prints more than 8 bytes. It is cut, not failed:
    // the call returns git's own exit code.
    let mut small_err = mgr.git().clone();
    small_err.set_output_limits(git::MAX_STDOUT_BYTES, 8);
    let raw = small_err
        .run_raw(["colmena-no-such-subcommand"])
        .expect("stderr overflow does not fail the call");
    assert!(!raw.success);
    assert!(raw.code.is_some());
    assert_eq!(raw.stderr.len(), 8);

    // The default caps are the documented ones, and normal calls still work.
    assert_eq!(git::MAX_STDOUT_BYTES, 8 * 1024 * 1024);
    assert_eq!(git::MAX_STDERR_BYTES, 64 * 1024);
    assert!(mgr.list().is_ok());
}
