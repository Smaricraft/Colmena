//! Git worktree management for tasks (spec 004, C-33 to C-40).
//!
//! One task gets one worktree on one branch, `<prefix>/<slug>`, under a short
//! base folder. [`WorktreeManager`] creates, lists and removes them.
//!
//! Trust model: the repository is the user's own, so its hooks run as they
//! would on a normal checkout. The `slug`, the `base_ref` and the path given
//! to [`WorktreeManager::remove`] are untrusted: they are validated before git
//! runs, and only reach git after `--` or as a resolved commit id.

mod git;
mod porcelain;

use std::collections::HashMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use colmena_contracts::AgentKind;

use git::{starts_with_dash, Git};

/// Default time limit for one git call (C-40).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// Shortest timeout [`WorktreeManager::set_timeout`] accepts.
pub const MIN_TIMEOUT: Duration = Duration::from_secs(1);

/// Longest full worktree path on Windows, in UTF-16 units (C-36).
pub const MAX_WINDOWS_PATH: usize = 80;

/// Longest slug (C-36).
pub const MAX_SLUG: usize = 40;

/// Longest `base_ref` accepted before git sees it.
const MAX_BASE_REF: usize = 256;

/// Branch prefix for every [`AgentKind`] (C-33).
pub fn branch_prefix(agent: AgentKind) -> &'static str {
    match agent {
        AgentKind::ClaudeCode => "claude",
        AgentKind::Cursor => "cursor",
        AgentKind::GrokBuild => "grokbuild",
        AgentKind::Opencode => "opencode",
        AgentKind::Copilot => "copilot",
        AgentKind::Antigravity => "antigravity",
        AgentKind::Gemini => "gemini",
        AgentKind::Codex => "codex",
        AgentKind::Other => "other",
    }
}

/// Every prefix [`branch_prefix`] can return.
const PREFIXES: &[&str] = &[
    "claude",
    "cursor",
    "grokbuild",
    "opencode",
    "copilot",
    "antigravity",
    "gemini",
    "codex",
    "other",
];

/// Request for [`WorktreeManager::create`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateWorktree {
    /// The agent that works in the worktree; it picks the branch prefix.
    pub agent: AgentKind,
    /// Folder and branch name, checked by the C-36 rules.
    pub slug: String,
    /// Commit-ish the new branch starts at, for example `master`.
    pub base_ref: String,
}

/// Options for [`WorktreeManager::remove`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RemoveOptions {
    /// Remove even with uncommitted or untracked changes. Never unlocks.
    pub force: bool,
    /// Also delete the worktree's branch, with `git branch -d`, when it is
    /// safe (see C-35).
    pub delete_branch: bool,
}

/// A worktree of the repository (C-33, C-34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    /// Folder of the worktree, canonical when it exists.
    pub path: PathBuf,
    /// Short branch name, without `refs/heads/`. `None` when detached.
    pub branch: Option<String>,
    /// Commit id. `None` for an unborn branch.
    pub head: Option<String>,
    pub detached: bool,
    pub locked: bool,
    pub prunable: bool,
    /// The repository's main worktree, always the first one listed.
    pub main: bool,
    /// Inside this manager's base folder.
    pub managed: bool,
}

/// Everything that can go wrong (C-40).
#[derive(Debug)]
#[non_exhaustive]
pub enum WorktreeError {
    /// No `git` in an absolute `PATH` entry.
    GitNotFound,
    /// Git is older than 2.36. `found` is its `git version` output.
    GitTooOld { found: String },
    /// The path is not the top level of a repository's main worktree.
    NotARepo(PathBuf),
    /// A slug, base ref, branch or path that breaks the naming rules.
    InvalidName(String),
    /// The worktree path would be longer than `max` (Windows only).
    PathTooLong { len: usize, max: usize },
    /// The worktree folder already exists.
    AlreadyExists(PathBuf),
    /// The branch already exists.
    BranchExists(String),
    /// The base ref does not resolve to a commit.
    BadBaseRef(String),
    /// The worktree has uncommitted or untracked changes.
    Dirty(PathBuf),
    /// The worktree is locked.
    Locked(PathBuf),
    /// The path is not a worktree this manager may remove.
    NotManaged(PathBuf),
    /// The worktree was removed, but its branch is not merged, so it was kept.
    BranchNotMerged(String),
    /// A git call ran longer than its timeout and was killed.
    Timeout,
    /// A file system or process error.
    Io(std::io::Error),
    /// Git failed, or printed something the manager did not expect.
    /// `stderr` is at most 4 KiB.
    Git { code: Option<i32>, stderr: String },
}

impl fmt::Display for WorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GitNotFound => write!(f, "git was not found in PATH"),
            Self::GitTooOld { found } => write!(f, "git 2.36 or later is needed, found {found:?}"),
            Self::NotARepo(p) => write!(
                f,
                "{} is not the top level of a main git worktree",
                p.display()
            ),
            Self::InvalidName(why) => write!(f, "invalid name: {why}"),
            Self::PathTooLong { len, max } => {
                write!(f, "worktree path is {len} characters, the limit is {max}")
            }
            Self::AlreadyExists(p) => write!(f, "{} already exists", p.display()),
            Self::BranchExists(b) => write!(f, "branch {b} already exists"),
            Self::BadBaseRef(r) => write!(f, "{r:?} does not resolve to a commit"),
            Self::Dirty(p) => write!(f, "{} has uncommitted or untracked changes", p.display()),
            Self::Locked(p) => write!(f, "{} is locked", p.display()),
            Self::NotManaged(p) => write!(f, "{} is not a managed worktree", p.display()),
            Self::BranchNotMerged(b) => write!(f, "branch {b} is not merged; it was kept"),
            Self::Timeout => write!(f, "git did not finish in time and was stopped"),
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Git { code, stderr } => match code {
                Some(c) => write!(f, "git failed with code {c}: {stderr}"),
                None => write!(f, "git failed: {stderr}"),
            },
        }
    }
}

impl std::error::Error for WorktreeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for WorktreeError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Manages the worktrees of one repository.
#[derive(Debug)]
pub struct WorktreeManager {
    git: Git,
    repo_root: PathBuf,
    base: PathBuf,
    lock: Arc<Mutex<()>>,
}

impl WorktreeManager {
    /// Opens the repository whose main worktree is at `repo_root` (C-33).
    ///
    /// `base_dir` is the folder that holds the worktrees. Without it, the
    /// base is `C:\colmena\wt\<repo-key>` on Windows (or
    /// `%LOCALAPPDATA%\colmena\wt\<repo-key>` when that cannot be created)
    /// and `~/.colmena/wt/<repo-key>` elsewhere. The base is created if
    /// needed.
    pub fn new(repo_root: &Path, base_dir: Option<PathBuf>) -> Result<Self, WorktreeError> {
        let exe = git::find_git()?;
        let root = canonical(repo_root)
            .ok()
            .filter(|p| p.is_dir())
            .ok_or_else(|| WorktreeError::NotARepo(repo_root.to_path_buf()))?;
        let git = Git::new(exe, root.clone(), DEFAULT_TIMEOUT);
        git.check_version()?;
        check_main_worktree(&git, &root)?;
        let base = match base_dir {
            Some(dir) => {
                std::fs::create_dir_all(&dir)?;
                canonical(&dir)?
            }
            None => default_base(&root)?,
        };
        let lock = repo_lock(&root);
        Ok(Self {
            git,
            repo_root: root,
            base,
            lock,
        })
    }

    /// Canonical top level of the repository.
    pub fn repo_root(&self) -> &Path {
        &self.repo_root
    }

    /// Canonical base folder that holds the managed worktrees.
    pub fn base_dir(&self) -> &Path {
        &self.base
    }

    /// Sets the time limit for each git call, at least [`MIN_TIMEOUT`].
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.git.set_timeout(timeout.max(MIN_TIMEOUT));
    }

    /// Test hook: any timeout, including 1 ms (C-40).
    #[cfg(test)]
    pub(crate) fn set_timeout_unchecked(&mut self, timeout: Duration) {
        self.git.set_timeout(timeout);
    }

    /// The internal git runner, for tests.
    #[cfg(test)]
    pub(crate) fn git(&self) -> &Git {
        &self.git
    }

    /// Creates `<base>/<slug>` on the new branch `<prefix>/<slug>`, starting
    /// at `base_ref` (C-33, C-36, C-38).
    pub fn create(&self, req: CreateWorktree) -> Result<Worktree, WorktreeError> {
        validate_slug(&req.slug)?;
        validate_base_ref(&req.base_ref)?;
        let branch = format!("{}/{}", branch_prefix(req.agent), req.slug);
        let path = self.base.join(&req.slug);
        check_path_len(&path)?;

        let _guard = self.guard();
        let sha = self.resolve_base_ref(&req.base_ref)?;
        self.check_ref_format(&branch)?;
        if path.symlink_metadata().is_ok() {
            return Err(WorktreeError::AlreadyExists(path));
        }
        if self.branch_exists(&branch)? {
            return Err(WorktreeError::BranchExists(branch));
        }
        self.git.run([
            "worktree".as_ref(),
            "add".as_ref(),
            "-b".as_ref(),
            branch.as_ref(),
            "--".as_ref(),
            path.as_os_str(),
            sha.as_ref(),
        ])?;
        let path = canonical(&path).unwrap_or(path);
        Ok(Worktree {
            path,
            branch: Some(branch),
            head: Some(sha),
            detached: false,
            locked: false,
            prunable: false,
            main: false,
            managed: true,
        })
    }

    /// Lists every worktree of the repository, the main one first (C-34).
    pub fn list(&self) -> Result<Vec<Worktree>, WorktreeError> {
        let _guard = self.guard();
        self.list_locked()
    }

    /// Removes a managed worktree (C-35).
    pub fn remove(&self, path: &Path, opts: RemoveOptions) -> Result<(), WorktreeError> {
        if starts_with_dash(path) {
            return Err(WorktreeError::InvalidName(
                "a path must not start with `-`".into(),
            ));
        }
        let not_managed = || WorktreeError::NotManaged(path.to_path_buf());
        let _guard = self.guard();
        let target = canonical(path).map_err(|_| not_managed())?;
        // `list_locked`, not `list`: the lock is already held and
        // `std::sync::Mutex` is not re-entrant.
        let all = self.list_locked()?;
        let entry = all
            .iter()
            .find(|w| same_path(&w.path, &target))
            .ok_or_else(not_managed)?;
        if entry.main || !entry.managed || !is_inside(&self.base, &target) {
            return Err(not_managed());
        }
        if entry.locked {
            return Err(WorktreeError::Locked(target));
        }
        if !opts.force && self.is_dirty(&target)? {
            return Err(WorktreeError::Dirty(target));
        }

        let mut args: Vec<&std::ffi::OsStr> = vec!["worktree".as_ref(), "remove".as_ref()];
        if opts.force {
            // Once only: `--force --force` would also remove a locked worktree.
            args.push("--force".as_ref());
        }
        args.push("--".as_ref());
        args.push(target.as_os_str());
        self.git.run(args)?;

        if opts.delete_branch {
            if let Some(branch) = &entry.branch {
                if may_delete_branch(branch, &all, entry) {
                    self.delete_branch(branch)?;
                }
            }
        }
        Ok(())
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn list_locked(&self) -> Result<Vec<Worktree>, WorktreeError> {
        let out = self.git.run(["worktree", "list", "--porcelain", "-z"])?;
        let entries = porcelain::parse(&out).map_err(|msg| WorktreeError::Git {
            code: None,
            stderr: format!("unexpected `git worktree list` output: {msg}"),
        })?;
        Ok(entries
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                let main = i == 0;
                let path = canonical(&e.path).unwrap_or_else(|_| lexical_normal(&e.path));
                let managed = !main && is_inside(&self.base, &path);
                Worktree {
                    path,
                    branch: e.branch,
                    head: e.head,
                    detached: e.detached,
                    locked: e.locked,
                    prunable: e.prunable,
                    main,
                    managed,
                }
            })
            .collect())
    }

    /// C-38: the only form of `base_ref` that reaches `worktree add` is the
    /// commit id this returns.
    fn resolve_base_ref(&self, base_ref: &str) -> Result<String, WorktreeError> {
        let spec = format!("{base_ref}^{{commit}}");
        let out = self
            .git
            .run_raw(["rev-parse", "--verify", "--end-of-options", spec.as_str()])?;
        if !out.success {
            return Err(WorktreeError::BadBaseRef(base_ref.to_owned()));
        }
        let sha = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !porcelain::is_object_id(&sha) {
            return Err(WorktreeError::Git {
                code: None,
                stderr: format!("unexpected `git rev-parse` output: {sha:?}"),
            });
        }
        Ok(sha)
    }

    fn check_ref_format(&self, branch: &str) -> Result<(), WorktreeError> {
        let out = self.git.run_raw(["check-ref-format", "--branch", branch])?;
        if out.success {
            Ok(())
        } else {
            Err(WorktreeError::InvalidName(format!(
                "{branch:?} is not a valid branch name"
            )))
        }
    }

    fn branch_exists(&self, branch: &str) -> Result<bool, WorktreeError> {
        let full = format!("refs/heads/{branch}");
        let out = self.git.run_raw([
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            full.as_str(),
        ])?;
        match out.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(out.into_error()),
        }
    }

    fn is_dirty(&self, worktree: &Path) -> Result<bool, WorktreeError> {
        let out = self.git.run([
            "-C".as_ref(),
            worktree.as_os_str(),
            "status".as_ref(),
            "--porcelain".as_ref(),
            "-z".as_ref(),
            "--untracked-files=normal".as_ref(),
        ])?;
        Ok(!out.is_empty())
    }

    /// `git branch -d`, after checking it is merged into `HEAD` so the
    /// result does not depend on git's (translated) messages.
    fn delete_branch(&self, branch: &str) -> Result<(), WorktreeError> {
        let full = format!("refs/heads/{branch}");
        let out = self
            .git
            .run_raw(["merge-base", "--is-ancestor", full.as_str(), "HEAD"])?;
        match out.code {
            Some(0) => {}
            Some(1) => return Err(WorktreeError::BranchNotMerged(branch.to_owned())),
            _ => return Err(out.into_error()),
        }
        self.git.run(["branch", "-d", "--", branch])?;
        Ok(())
    }
}

/// A branch `remove` may delete: the manager's `<prefix>/<slug>` form, not
/// `master` or `main`, and not checked out in any other worktree, the main
/// one included.
fn may_delete_branch(branch: &str, all: &[Worktree], removed: &Worktree) -> bool {
    let Some((prefix, slug)) = branch.split_once('/') else {
        return false;
    };
    if !PREFIXES.contains(&prefix) || validate_slug(slug).is_err() {
        return false;
    }
    if branch == "master" || branch == "main" {
        return false;
    }
    !all.iter()
        .filter(|w| !same_path(&w.path, &removed.path))
        .any(|w| w.branch.as_deref() == Some(branch))
}

/// C-36 slug rules.
fn validate_slug(slug: &str) -> Result<(), WorktreeError> {
    let bad = |why: &str| Err(WorktreeError::InvalidName(format!("slug {slug:?}: {why}")));
    if slug.starts_with('-') {
        return bad("must not start with `-`");
    }
    if slug.is_empty() || slug.len() > MAX_SLUG {
        return bad("must be 1 to 40 characters");
    }
    if !slug
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return bad("only `a-z`, `0-9` and `-` are allowed");
    }
    if slug.ends_with('-') || slug.contains("--") {
        return bad("must not end with `-` or contain `--`");
    }
    if is_reserved(slug) {
        return bad("is a reserved Windows name");
    }
    Ok(())
}

/// Windows reserved device names, refused on every OS (C-36).
fn is_reserved(slug: &str) -> bool {
    if matches!(slug, "con" | "prn" | "aux" | "nul") {
        return true;
    }
    let b = slug.as_bytes();
    b.len() == 4
        && (b.starts_with(b"com") || b.starts_with(b"lpt"))
        && (b'1'..=b'9').contains(&b[3])
}

/// Checks done on `base_ref` before git sees it (C-38).
fn validate_base_ref(base_ref: &str) -> Result<(), WorktreeError> {
    let bad = |why: &str| {
        Err(WorktreeError::InvalidName(format!(
            "base ref {base_ref:?}: {why}"
        )))
    };
    if base_ref.starts_with('-') {
        return bad("must not start with `-`");
    }
    if base_ref.is_empty() || base_ref.len() > MAX_BASE_REF {
        return bad("must be 1 to 256 bytes");
    }
    if base_ref.chars().any(char::is_control) {
        return bad("must not contain control characters");
    }
    Ok(())
}

#[cfg(windows)]
fn check_path_len(path: &Path) -> Result<(), WorktreeError> {
    use std::os::windows::ffi::OsStrExt;
    let len = path.as_os_str().encode_wide().count();
    if len > MAX_WINDOWS_PATH {
        return Err(WorktreeError::PathTooLong {
            len,
            max: MAX_WINDOWS_PATH,
        });
    }
    Ok(())
}

#[cfg(not(windows))]
fn check_path_len(_path: &Path) -> Result<(), WorktreeError> {
    Ok(())
}

/// `repo_root` must be the top level of a main worktree: not a subfolder,
/// not a bare repository and not a linked worktree, whose git dir differs
/// from the common dir.
fn check_main_worktree(git: &Git, root: &Path) -> Result<(), WorktreeError> {
    let not_repo = || WorktreeError::NotARepo(root.to_path_buf());
    let out = git.run_raw([
        "rev-parse",
        "--path-format=absolute",
        "--show-toplevel",
        "--git-dir",
        "--git-common-dir",
    ])?;
    if !out.success {
        return Err(not_repo());
    }
    let text = String::from_utf8(out.stdout).map_err(|_| not_repo())?;
    let lines: Vec<&str> = text.lines().collect();
    let [top, git_dir, common_dir] = lines[..] else {
        return Err(not_repo());
    };
    let resolve = |s: &str| canonical(Path::new(s)).map_err(|_| not_repo());
    if !same_path(&resolve(top)?, root) || !same_path(&resolve(git_dir)?, &resolve(common_dir)?) {
        return Err(not_repo());
    }
    Ok(())
}

/// `<name>-<hash>`: the lowercased last component of the canonical root,
/// non-`[a-z0-9]` characters turned into `-`, cut to 16 characters, then the
/// first 8 hex digits of the FNV-1a 64-bit hash of the whole root (C-33).
pub fn repo_key(canonical_root: &Path) -> String {
    let name: String = canonical_root
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                '-'
            }
        })
        .take(16)
        .collect();
    let hash = fnv1a64(canonical_root.to_string_lossy().as_bytes());
    format!("{name}-{:08x}", hash >> 32)
}

/// FNV-1a, 64 bits.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(windows)]
fn default_base(root: &Path) -> Result<PathBuf, WorktreeError> {
    let key = repo_key(root);
    let primary = Path::new(r"C:\colmena\wt").join(&key);
    if std::fs::create_dir_all(&primary).is_ok() {
        if let Ok(p) = canonical(&primary) {
            return Ok(p);
        }
    }
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| std::io::Error::other("LOCALAPPDATA is not set"))?;
    let fallback = local.join("colmena").join("wt").join(&key);
    std::fs::create_dir_all(&fallback)?;
    Ok(canonical(&fallback)?)
}

#[cfg(not(windows))]
fn default_base(root: &Path) -> Result<PathBuf, WorktreeError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| std::io::Error::other("HOME is not set"))?;
    let base = home.join(".colmena").join("wt").join(repo_key(root));
    std::fs::create_dir_all(&base)?;
    Ok(canonical(&base)?)
}

/// One lock per canonical repository root, shared by every manager in the
/// process (C-39).
fn repo_lock(root: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let key = if cfg!(windows) {
        PathBuf::from(root.to_string_lossy().to_lowercase())
    } else {
        root.to_path_buf()
    };
    let mut map = LOCKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    map.entry(key).or_default().clone()
}

/// Resolves `..`, symlinks, junctions and 8.3 names; strips `\\?\` when the
/// path is representable without it.
fn canonical(path: &Path) -> std::io::Result<PathBuf> {
    dunce::canonicalize(path)
}

/// Removes `.` and resolves `..` by text, for paths that no longer exist.
fn lexical_normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn component_eq(a: Component<'_>, b: Component<'_>) -> bool {
    if cfg!(windows) {
        a.as_os_str().to_string_lossy().to_lowercase()
            == b.as_os_str().to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// Same path, component by component; case-insensitive on Windows.
fn same_path(a: &Path, b: &Path) -> bool {
    let (a, b): (Vec<_>, Vec<_>) = (a.components().collect(), b.components().collect());
    a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| component_eq(*x, *y))
}

/// `true` when `base` is a strict component prefix of `path` (C-35). Both
/// must already be canonical. `wt/repo` does not contain `wt/repo-evil`, and
/// the base does not contain itself.
fn is_inside(base: &Path, path: &Path) -> bool {
    let base: Vec<_> = base.components().collect();
    let path: Vec<_> = path.components().collect();
    path.len() > base.len() && base.iter().zip(&path).all(|(x, y)| component_eq(*x, *y))
}

#[cfg(test)]
mod tests;
