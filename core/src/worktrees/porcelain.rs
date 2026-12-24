//! Parser for `git worktree list --porcelain -z` (C-34, C-40).
//!
//! With `-z` every attribute ends with a NUL byte and every record ends with
//! one more NUL, so paths and reasons may hold spaces and newlines. Anything
//! the parser does not expect is an error, never a panic.

use std::path::PathBuf;

/// One record, before the manager adds `main` and `managed`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) path: PathBuf,
    pub(crate) head: Option<String>,
    pub(crate) branch: Option<String>,
    pub(crate) detached: bool,
    pub(crate) bare: bool,
    pub(crate) locked: bool,
    pub(crate) prunable: bool,
}

/// Fields seen in the current record, to reject duplicates.
#[derive(Default)]
struct Seen {
    head: bool,
    branch: bool,
    detached: bool,
    bare: bool,
    locked: bool,
    prunable: bool,
}

/// Parses the whole output. Returns a message on unexpected input.
pub(crate) fn parse(out: &[u8]) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    let mut current: Option<(Entry, Seen)> = None;
    let mut rest = out;
    while !rest.is_empty() {
        let Some(end) = rest.iter().position(|b| *b == 0) else {
            return Err("truncated output: attribute without NUL terminator".into());
        };
        let token = &rest[..end];
        rest = &rest[end + 1..];
        if token.is_empty() {
            match current.take() {
                Some((entry, _)) => entries.push(entry),
                None => return Err("empty record".into()),
            }
            continue;
        }
        let (key, value) = match token.iter().position(|b| *b == b' ') {
            Some(i) => (&token[..i], Some(&token[i + 1..])),
            None => (token, None),
        };
        if key == b"worktree" {
            if current.is_some() {
                return Err("record without terminator".into());
            }
            let path = value.ok_or("worktree without a path")?;
            current = Some((
                Entry {
                    path: to_path(path)?,
                    ..Entry::default()
                },
                Seen::default(),
            ));
            continue;
        }
        let Some((entry, seen)) = current.as_mut() else {
            return Err("attribute before `worktree`".into());
        };
        match key {
            b"HEAD" => {
                once(&mut seen.head, "HEAD")?;
                let sha = to_text(value.ok_or("HEAD without a value")?)?;
                if !is_object_id(&sha) {
                    return Err(format!("bad HEAD value {sha:?}"));
                }
                entry.head = (!sha.bytes().all(|b| b == b'0')).then_some(sha);
            }
            b"branch" => {
                once(&mut seen.branch, "branch")?;
                let full = to_text(value.ok_or("branch without a value")?)?;
                let short = full
                    .strip_prefix("refs/heads/")
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("bad branch value {full:?}"))?;
                entry.branch = Some(short.to_owned());
            }
            b"detached" => {
                once(&mut seen.detached, "detached")?;
                no_value(value, "detached")?;
                entry.detached = true;
            }
            b"bare" => {
                once(&mut seen.bare, "bare")?;
                no_value(value, "bare")?;
                entry.bare = true;
            }
            // The reasons are free text; the manager only needs the flag.
            b"locked" => {
                once(&mut seen.locked, "locked")?;
                entry.locked = true;
            }
            b"prunable" => {
                once(&mut seen.prunable, "prunable")?;
                entry.prunable = true;
            }
            other => {
                return Err(format!(
                    "unknown attribute {:?}",
                    String::from_utf8_lossy(other)
                ))
            }
        }
    }
    if current.is_some() {
        return Err("truncated output: last record has no terminator".into());
    }
    if entries.is_empty() {
        return Err("no worktrees in output".into());
    }
    Ok(entries)
}

fn once(seen: &mut bool, name: &str) -> Result<(), String> {
    if *seen {
        return Err(format!("duplicate `{name}`"));
    }
    *seen = true;
    Ok(())
}

fn no_value(value: Option<&[u8]>, name: &str) -> Result<(), String> {
    match value {
        None => Ok(()),
        Some(_) => Err(format!("`{name}` takes no value")),
    }
}

fn to_text(bytes: &[u8]) -> Result<String, String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| "attribute is not UTF-8".to_owned())
}

/// A 40-digit (SHA-1) or 64-digit (SHA-256) lowercase hex object id.
pub(crate) fn is_object_id(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(unix)]
fn to_path(bytes: &[u8]) -> Result<PathBuf, String> {
    use std::os::unix::ffi::OsStrExt;
    if bytes.is_empty() {
        return Err("empty worktree path".into());
    }
    Ok(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
}

/// Git prints `C:/...` on Windows; the separators are normalised here.
#[cfg(not(unix))]
fn to_path(bytes: &[u8]) -> Result<PathBuf, String> {
    let text = to_text(bytes)?;
    if text.is_empty() {
        return Err("empty worktree path".into());
    }
    let text = if cfg!(windows) {
        text.replace('/', "\\")
    } else {
        text
    };
    Ok(PathBuf::from(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "1111111111111111111111111111111111111111";
    const B: &str = "2222222222222222222222222222222222222222";
    const ZERO: &str = "0000000000000000000000000000000000000000";

    fn p(s: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(s.replace('/', "\\"))
        } else {
            PathBuf::from(s)
        }
    }

    /// C-34: a fixture with every porcelain field, including a path with a
    /// space and a newline, parses into the right entries.
    #[test]
    fn c34_parse_porcelain_fixture() {
        let fixture = format!(
            "worktree /repo\0HEAD {A}\0branch refs/heads/master\0\0\
             worktree /wt/with space\nand newline\0HEAD {B}\0detached\0locked\0\0\
             worktree /wt/locked\0HEAD {A}\0branch refs/heads/claude/x\0locked reason with\nnewline\0\0\
             worktree /wt/gone\0HEAD {B}\0branch refs/heads/cursor/y\0prunable gitdir file points to non-existent location\0\0\
             worktree /wt/unborn\0HEAD {ZERO}\0branch refs/heads/new\0\0\
             worktree /bare.git\0bare\0\0"
        );
        let entries = parse(fixture.as_bytes()).expect("fixture parses");
        assert_eq!(entries.len(), 6);

        assert_eq!(entries[0].path, p("/repo"));
        assert_eq!(entries[0].head.as_deref(), Some(A));
        assert_eq!(entries[0].branch.as_deref(), Some("master"));
        assert!(!entries[0].detached && !entries[0].locked && !entries[0].prunable);

        assert_eq!(entries[1].path, p("/wt/with space\nand newline"));
        assert!(entries[1].detached);
        assert!(entries[1].locked);
        assert_eq!(entries[1].branch, None);

        assert!(entries[2].locked);
        assert_eq!(entries[2].branch.as_deref(), Some("claude/x"));

        assert!(entries[3].prunable);
        assert!(!entries[3].locked);

        assert_eq!(entries[4].head, None, "all-zero HEAD is an unborn branch");
        assert_eq!(entries[4].branch.as_deref(), Some("new"));

        assert!(entries[5].bare);
        assert_eq!(entries[5].head, None);
    }

    /// C-40: truncated and garbage output is an error, never a panic.
    #[test]
    fn c40_garbage_porcelain_is_typed() {
        let good = format!("worktree /repo\0HEAD {A}\0branch refs/heads/master\0\0");
        // Every truncation of a good record fails cleanly.
        for cut in 0..good.len() {
            let res = parse(&good.as_bytes()[..cut]);
            assert!(res.is_err(), "truncated at {cut} should fail");
        }
        assert!(parse(good.as_bytes()).is_ok());

        let garbage: Vec<Vec<u8>> = vec![
            b"".to_vec(),
            b"\0".to_vec(),
            b"\0\0\0".to_vec(),
            b"hello world".to_vec(),
            b"HEAD 1234\0\0".to_vec(),
            b"worktree\0\0".to_vec(),
            b"worktree \0\0".to_vec(),
            "worktree /r\0HEAD xyz\0\0".to_string().into_bytes(),
            format!("worktree /r\0HEAD {A}\0HEAD {A}\0\0").into_bytes(),
            "worktree /r\0branch master\0\0".to_string().into_bytes(),
            "worktree /r\0branch refs/heads/\0\0"
                .to_string()
                .into_bytes(),
            "worktree /r\0detached yes\0\0".to_string().into_bytes(),
            "worktree /r\0frobnicate\0\0".to_string().into_bytes(),
            "worktree /r\0worktree /s\0\0".to_string().into_bytes(),
            vec![b'w', 0xff, 0xfe, 0, 0],
            vec![0xff; 64],
        ];
        for bytes in &garbage {
            assert!(parse(bytes).is_err(), "should fail: {bytes:?}");
        }
    }
}
