//! Spec 004 integration tests on temporary git repositories (C-33 to C-39).

mod common;

use std::path::Path;
use std::sync::Arc;

use colmena_contracts::AgentKind;
use colmena_core::worktrees::{
    repo_key, CreateWorktree, RemoveOptions, WorktreeError, WorktreeManager,
};
use common::{git, have_git, req, TestRepo};

fn force() -> RemoveOptions {
    RemoveOptions {
        force: true,
        ..RemoveOptions::default()
    }
}

/// C-33: `create` makes `<base>/<slug>` on `<prefix>/<slug>` at `base_ref`.
#[test]
fn c33_create_worktree() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let wt = mgr
        .create(CreateWorktree {
            agent: AgentKind::GrokBuild,
            slug: "fix-login".into(),
            base_ref: "master".into(),
        })
        .unwrap();
    assert_eq!(wt.path, mgr.base_dir().join("fix-login"));
    assert!(wt.path.join("README.md").is_file());
    assert_eq!(wt.branch.as_deref(), Some("grokbuild/fix-login"));
    assert_eq!(wt.head.as_deref(), Some(repo.head().as_str()));
    assert!(wt.managed && !wt.main && !wt.detached && !wt.locked && !wt.prunable);
    assert!(repo.branch_exists("grokbuild/fix-login"));
    assert_eq!(
        git(&wt.path, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "grokbuild/fix-login"
    );
    let listed = mgr.list().unwrap();
    assert!(listed.iter().any(|w| w == &wt), "{listed:#?}");

    // A base ref that is a commit id or a relative ref also works.
    let head = repo.head();
    let by_sha = mgr
        .create(CreateWorktree {
            agent: AgentKind::Other,
            slug: "by-sha".into(),
            base_ref: head.clone(),
        })
        .unwrap();
    assert_eq!(by_sha.branch.as_deref(), Some("other/by-sha"));
    assert_eq!(by_sha.head.as_deref(), Some(head.as_str()));
    assert!(matches!(
        mgr.create(CreateWorktree {
            agent: AgentKind::Other,
            slug: "nope".into(),
            base_ref: "no-such-branch".into(),
        }),
        Err(WorktreeError::BadBaseRef(_))
    ));
}

/// C-33: two repositories with the same folder name get different keys.
#[test]
fn c33_repo_key_differs_for_same_name() {
    if !have_git() {
        return;
    }
    let a = TestRepo::named("Same Name");
    let b = TestRepo::named("Same Name");
    let ka = repo_key(a.manager().repo_root());
    let kb = repo_key(b.manager().repo_root());
    assert!(ka.starts_with("same-name-"), "{ka}");
    assert!(kb.starts_with("same-name-"), "{kb}");
    assert_eq!(ka.len(), "same-name-".len() + 8);
    assert_ne!(ka, kb);
}

/// C-33: `repo_root` must be the top level of the main worktree.
#[test]
fn c33_not_a_repo() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let base = Some(repo.base.clone());

    let sub = repo.root.join("sub");
    std::fs::create_dir(&sub).unwrap();
    let plain = repo.dir.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    let linked = repo.dir.path().join("linked");
    repo.git_worktree(&linked, "linked");
    let bare = repo.dir.path().join("bare.git");
    git(
        repo.dir.path(),
        &["init", "-q", "--bare", bare.to_str().unwrap()],
    );
    let missing = repo.dir.path().join("missing");

    for path in [&sub, &plain, &linked, &bare, &missing] {
        assert!(
            matches!(
                WorktreeManager::new(path, base.clone()),
                Err(WorktreeError::NotARepo(_))
            ),
            "{} should be NotARepo",
            path.display()
        );
    }
    assert!(WorktreeManager::new(&repo.root, base).is_ok());
}

/// C-34: `list` reports real worktrees with every flag.
#[test]
fn c34_list_real_worktrees() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let one = mgr.create(req("one")).unwrap();
    let two = mgr.create(req("two")).unwrap();
    git(
        &repo.root,
        &[
            "worktree",
            "lock",
            "--reason",
            "busy\nreally",
            two.path.to_str().unwrap(),
        ],
    );
    let gone = mgr.create(req("gone")).unwrap();
    std::fs::remove_dir_all(&gone.path).unwrap();
    let outside = repo.dir.path().join("outside dir");
    git(
        &repo.root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            outside.to_str().unwrap(),
            "master",
        ],
    );

    let list = mgr.list().unwrap();
    assert_eq!(list.len(), 5, "{list:#?}");
    let main = &list[0];
    assert!(main.main && !main.managed);
    assert_eq!(main.path, mgr.repo_root());
    assert_eq!(main.branch.as_deref(), Some("master"));
    assert_eq!(main.head.as_deref(), Some(repo.head().as_str()));
    assert_eq!(list.iter().filter(|w| w.main).count(), 1);

    let find = |p: &Path| list.iter().find(|w| w.path.ends_with(p)).unwrap();
    let l1 = find(Path::new("one"));
    assert!(l1.managed && !l1.locked && !l1.prunable);
    assert_eq!(l1.branch, one.branch);
    let l2 = find(Path::new("two"));
    assert!(l2.managed && l2.locked);
    let lg = find(Path::new("gone"));
    assert!(lg.prunable);
    assert!(
        lg.managed,
        "a deleted folder under the base is still managed"
    );
    let lo = find(Path::new("outside dir"));
    assert!(lo.detached && !lo.managed);
    assert_eq!(lo.branch, None);
}

/// C-35: a clean managed worktree is removed; the branch stays.
#[test]
fn c35_remove_clean() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let wt = mgr.create(req("clean")).unwrap();
    mgr.remove(&wt.path, RemoveOptions::default()).unwrap();
    assert!(!wt.path.exists());
    assert_eq!(mgr.list().unwrap().len(), 1);
    assert!(repo.branch_exists("claude/clean"));
}

/// C-35: uncommitted or untracked changes give `Dirty` without `force`.
#[test]
fn c35_refuses_dirty() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let modified = mgr.create(req("modified")).unwrap();
    std::fs::write(modified.path.join("README.md"), "changed\n").unwrap();
    let untracked = mgr.create(req("untracked")).unwrap();
    std::fs::write(untracked.path.join("new.txt"), "new\n").unwrap();
    for wt in [&modified, &untracked] {
        assert!(matches!(
            mgr.remove(&wt.path, RemoveOptions::default()),
            Err(WorktreeError::Dirty(_))
        ));
        assert!(wt.path.exists());
    }
}

/// C-35: `force` removes a dirty worktree.
#[test]
fn c35_force_removes_dirty() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let wt = mgr.create(req("dirty")).unwrap();
    std::fs::write(wt.path.join("README.md"), "changed\n").unwrap();
    std::fs::write(wt.path.join("new.txt"), "new\n").unwrap();
    mgr.remove(&wt.path, force()).unwrap();
    assert!(!wt.path.exists());
}

/// C-35: the main worktree and the base folder are never removed.
#[test]
fn c35_refuses_main_and_base() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    mgr.create(req("keep")).unwrap();
    for path in [mgr.repo_root(), mgr.base_dir()] {
        assert!(matches!(
            mgr.remove(path, force()),
            Err(WorktreeError::NotManaged(_))
        ));
        assert!(path.exists());
    }
    assert_eq!(mgr.list().unwrap().len(), 2);
}

/// C-35: `..` paths and sibling folders with the base as a text prefix are
/// not inside the base.
#[test]
fn c35_refuses_dotdot_and_sibling_prefix() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let outside = repo.dir.path().join("outside");
    repo.git_worktree(&outside, "claude/outside");
    let mut sibling = mgr.base_dir().as_os_str().to_owned();
    sibling.push("-evil");
    let sibling = Path::new(&sibling).join("x");
    repo.git_worktree(&sibling, "claude/x");

    let dotdot = mgr.base_dir().join("..").join("outside");
    for path in [&dotdot, &sibling, &outside] {
        assert!(
            matches!(mgr.remove(path, force()), Err(WorktreeError::NotManaged(_))),
            "{}",
            path.display()
        );
        assert!(path.exists());
    }
    let list = mgr.list().unwrap();
    assert!(list.iter().all(|w| !w.managed), "{list:#?}");

    // `..` that stays inside the base is fine.
    let wt = mgr.create(req("inside")).unwrap();
    let roundabout = mgr.base_dir().join("inside").join("..").join("inside");
    mgr.remove(&roundabout, RemoveOptions::default()).unwrap();
    assert!(!wt.path.exists());
}

/// Makes `link` point at the folder `target`: a junction on Windows, a
/// symlink elsewhere.
fn link_dir(target: &Path, link: &Path) {
    #[cfg(windows)]
    {
        let out = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink failed: {out:?}");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// C-35: a junction (Windows) or symlink (Unix) inside the base that points
/// outside it is not managed.
#[test]
fn c35_refuses_junction_escape() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let outside = repo.dir.path().join("outside");
    repo.git_worktree(&outside, "claude/outside");
    let to_outside = mgr.base_dir().join("link");
    link_dir(&outside, &to_outside);
    let to_main = mgr.base_dir().join("main-link");
    link_dir(mgr.repo_root(), &to_main);

    for link in [&to_outside, &to_main] {
        assert!(matches!(
            mgr.remove(link, force()),
            Err(WorktreeError::NotManaged(_))
        ));
    }
    assert!(outside.join("README.md").is_file());
    assert!(mgr.repo_root().join("README.md").is_file());
    let list = mgr.list().unwrap();
    assert!(list.iter().all(|w| !w.managed));
}

/// C-35: a locked worktree gives `Locked`, even with `force`.
#[test]
fn c35_refuses_locked() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let wt = mgr.create(req("locked")).unwrap();
    git(&repo.root, &["worktree", "lock", wt.path.to_str().unwrap()]);
    for opts in [RemoveOptions::default(), force()] {
        assert!(matches!(
            mgr.remove(&wt.path, opts),
            Err(WorktreeError::Locked(_))
        ));
        assert!(wt.path.exists());
    }
}

/// C-35: the branch is kept unless `delete_branch` is set; a merged branch
/// is then deleted.
#[test]
fn c35_keeps_branch_by_default() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let kept = mgr.create(req("kept")).unwrap();
    mgr.remove(&kept.path, force()).unwrap();
    assert!(repo.branch_exists("claude/kept"));

    let merged = mgr.create(req("merged")).unwrap();
    mgr.remove(
        &merged.path,
        RemoveOptions {
            force: false,
            delete_branch: true,
        },
    )
    .unwrap();
    assert!(!merged.path.exists());
    assert!(!repo.branch_exists("claude/merged"));
    assert!(repo.branch_exists("master"));
}

/// C-35: an unmerged branch is kept with `BranchNotMerged`, after the
/// worktree is removed.
#[test]
fn c35_delete_branch_keeps_unmerged() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let wt = mgr.create(req("work")).unwrap();
    std::fs::write(wt.path.join("work.txt"), "work\n").unwrap();
    git(&wt.path, &["add", "work.txt"]);
    git(&wt.path, &["commit", "-q", "-m", "work"]);
    let res = mgr.remove(
        &wt.path,
        RemoveOptions {
            force: false,
            delete_branch: true,
        },
    );
    assert!(
        matches!(&res, Err(WorktreeError::BranchNotMerged(b)) if b == "claude/work"),
        "{res:?}"
    );
    assert!(!wt.path.exists());
    assert!(repo.branch_exists("claude/work"));
}

/// C-35: a branch not in the manager's `<prefix>/` form, or checked out in
/// another worktree, is never deleted.
#[test]
fn c35_delete_branch_only_manager_branches() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    // A worktree under the base on a branch the manager did not make.
    let foreign = mgr.base_dir().join("foreign");
    repo.git_worktree(&foreign, "feature/foreign");
    mgr.remove(
        &foreign,
        RemoveOptions {
            force: false,
            delete_branch: true,
        },
    )
    .unwrap();
    assert!(!foreign.exists());
    assert!(repo.branch_exists("feature/foreign"));
}

/// C-36: a full path over 80 characters is refused on Windows before git
/// runs. Other systems have no limit.
#[test]
fn c36_path_too_long() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let long_base = repo.dir.path().join("b".repeat(70));
    let mgr = WorktreeManager::new(&repo.root, Some(long_base)).unwrap();
    let res = mgr.create(req("slug"));
    if cfg!(windows) {
        match res {
            Err(WorktreeError::PathTooLong { len, max }) => {
                assert_eq!(max, 80);
                assert!(len > 80);
            }
            other => panic!("expected PathTooLong, got {other:?}"),
        }
        assert!(!repo.branch_exists("claude/slug"));
    } else {
        res.unwrap();
    }
}

/// C-36: an existing folder or branch is never overwritten.
#[test]
fn c36_existing_dir_or_branch() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    let dir = mgr.base_dir().join("taken");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("keep.txt"), "mine").unwrap();
    assert!(matches!(
        mgr.create(req("taken")),
        Err(WorktreeError::AlreadyExists(_))
    ));
    assert_eq!(
        std::fs::read_to_string(dir.join("keep.txt")).unwrap(),
        "mine"
    );
    assert!(!repo.branch_exists("claude/taken"));

    git(&repo.root, &["branch", "claude/exists"]);
    let before = git(&repo.root, &["rev-parse", "claude/exists"]);
    assert!(matches!(
        mgr.create(req("exists")),
        Err(WorktreeError::BranchExists(b)) if b == "claude/exists"
    ));
    assert!(!mgr.base_dir().join("exists").exists());
    assert_eq!(git(&repo.root, &["rev-parse", "claude/exists"]), before);
}

/// C-37: a committed file whose full path in the new worktree is over 260
/// characters is checked out and readable from Rust.
#[cfg(windows)]
#[test]
fn c37_long_paths() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mut rel = std::path::PathBuf::new();
    for i in 0..6 {
        rel.push(format!("{i}{}", "d".repeat(45)));
    }
    rel.push("deep-file.txt");
    let file = repo.root.join(&rel);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "deep").unwrap();
    git(&repo.root, &["add", "-A"]);
    git(&repo.root, &["commit", "-q", "-m", "long path"]);

    let mgr = repo.manager();
    let wt = mgr.create(req("long")).unwrap();
    let checked_out = wt.path.join(&rel);
    assert!(checked_out.as_os_str().len() > 260);
    assert_eq!(std::fs::read_to_string(&checked_out).unwrap(), "deep");
    mgr.remove(&wt.path, RemoveOptions::default()).unwrap();
}

/// C-38: inputs that start with `-` never reach git as options.
#[test]
fn c38_rejects_option_injection() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let mgr = repo.manager();
    for slug in ["--upload-pack=x", "-b"] {
        assert!(matches!(
            mgr.create(req(slug)),
            Err(WorktreeError::InvalidName(_))
        ));
    }
    for base_ref in ["--output=x", "-c"] {
        let res = mgr.create(CreateWorktree {
            agent: AgentKind::ClaudeCode,
            slug: "inj".into(),
            base_ref: base_ref.into(),
        });
        assert!(matches!(res, Err(WorktreeError::InvalidName(_))), "{res:?}");
    }
    let res = mgr.create(CreateWorktree {
        agent: AgentKind::ClaudeCode,
        slug: "inj".into(),
        base_ref: "HEAD@{-1}..x".into(),
    });
    assert!(
        matches!(
            res,
            Err(WorktreeError::BadBaseRef(_)) | Err(WorktreeError::InvalidName(_))
        ),
        "{res:?}"
    );
    assert!(matches!(
        mgr.remove(Path::new("--force"), RemoveOptions::default()),
        Err(WorktreeError::InvalidName(_))
    ));

    assert_eq!(mgr.list().unwrap().len(), 1);
    assert_eq!(git(&repo.root, &["branch", "--list", "claude/*"]), "");
    assert!(!repo.root.join("x").exists());
    assert!(!Path::new("x").exists());
    assert_eq!(git(&repo.root, &["status", "--porcelain"]), "");
}

/// C-39: 8 parallel creates on two managers for the same repo all succeed.
#[test]
fn c39_parallel_creates() {
    if !have_git() {
        return;
    }
    let repo = TestRepo::new();
    let managers = Arc::new([repo.manager(), repo.manager()]);
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let managers = Arc::clone(&managers);
            std::thread::spawn(move || managers[i % 2].create(req(&format!("p{i}"))))
        })
        .collect();
    for h in handles {
        h.join().unwrap().unwrap();
    }
    let list = managers[0].list().unwrap();
    assert_eq!(list.iter().filter(|w| w.managed).count(), 8, "{list:#?}");
    assert_eq!(managers[1].list().unwrap(), list);
}
