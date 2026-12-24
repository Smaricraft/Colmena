//! Test scanner and criterion linker (feature 011, T2).
//!
//! `scan_tests` walks a project tree and finds Rust and TypeScript tests.
//! `link` attaches those tests to criterion ids. Paths in the reports are
//! relative to the scan root and use `/` separators on every OS.
//!
//! The walk does not follow symbolic links or junctions, and it does not
//! enter a directory more than 32 levels below the root. A source file
//! larger than 1 MiB, or one that is not valid UTF-8, is reported in
//! `skipped` and is not read.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Component, Path};

/// Largest source file that is read, in bytes.
const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Deepest directory level below the scan root that is still entered.
const MAX_DEPTH: usize = 32;

/// Nesting limit for template literals, so a hostile file cannot overflow the stack.
const MAX_TEMPLATE_NEST: u32 = 32;

/// Tests found under a root, plus source files that were not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanReport {
    /// Tests sorted by [`TestRef::file`], then [`TestRef::line`], then name.
    pub tests: Vec<TestRef>,
    /// Files that were too large or not valid UTF-8, sorted by path.
    pub skipped: Vec<SkippedFile>,
}

/// One Rust or TypeScript test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRef {
    /// Function name, or the string passed to `it` / `test` / `describe`.
    pub name: String,
    /// Path relative to the scan root, with `/` separators.
    pub file: String,
    /// 1-based line of the `fn` keyword, or of the TypeScript call.
    pub line: usize,
    /// Whether the test is Rust or TypeScript.
    pub kind: TestKind,
    /// `true` for `#[ignore]` and for `.skip`.
    pub ignored: bool,
    /// Criterion ids cited by the name and the comment block, without duplicates.
    pub criteria: Vec<String>,
}

/// Language of a discovered test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestKind {
    /// A Rust `#[test]` function, including `#[tokio::test]`.
    Rust,
    /// A TypeScript or JavaScript `it`, `test`, or `describe` call.
    Ts,
}

/// A source file the scanner did not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedFile {
    /// Path relative to the scan root, with `/` separators.
    pub file: String,
    /// Why the file was left unread.
    pub reason: SkipReason,
}

/// Why a source file was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// The file is larger than 1 MiB.
    FileTooLarge,
    /// The file is not valid UTF-8.
    NotUtf8,
}

/// Criterion ids from `link`, in the same order as the ids that were passed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkReport {
    /// One entry per requested id, each with the tests that cite it.
    pub by_criterion: Vec<(String, Vec<TestRef>)>,
    /// Requested ids that no test cites.
    pub missing: Vec<String>,
    /// Cited ids that were not in the requested list.
    pub unknown: Vec<UnknownRef>,
}

/// A test cited a criterion id that `link` was not asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownRef {
    /// The test that cited the id.
    pub test: TestRef,
    /// The cited id.
    pub id: String,
}

impl fmt::Display for TestKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TestKind::Rust => "rust",
            TestKind::Ts => "typescript",
        })
    }
}

impl fmt::Display for TestRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{} {} ({})",
            self.file, self.line, self.name, self.kind
        )
    }
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SkipReason::FileTooLarge => "file is larger than 1 MiB",
            SkipReason::NotUtf8 => "file is not valid UTF-8",
        })
    }
}

impl fmt::Display for SkippedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.reason)
    }
}

impl fmt::Display for UnknownRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} cites {}, which is not a criterion",
            self.test, self.id
        )
    }
}

/// Walks `root` and returns the Rust and TypeScript tests under it.
///
/// Folder names `.git`, `target`, `node_modules`, `dist`, `generated`, and
/// `fixtures` are not entered. `fixtures` is still scanned when it is `root`
/// itself. Symbolic links are not followed. The walk stops at a depth of 32.
pub fn scan_tests(root: &Path) -> ScanReport {
    let mut report = ScanReport {
        tests: Vec::new(),
        skipped: Vec::new(),
    };
    let Ok(meta) = fs::metadata(root) else {
        return report;
    };
    if meta.is_file() {
        consider_file(root, root, &meta, &mut report);
    } else if meta.is_dir() {
        walk(root, root, 0, &mut report);
    }
    report.tests.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.line.cmp(&right.line))
            .then(left.name.cmp(&right.name))
    });
    report
        .skipped
        .sort_by(|left, right| left.file.cmp(&right.file));
    report
}

/// Attaches `tests` to `criteria`.
///
/// `by_criterion` has one entry per id in `criteria`, in that order. `missing`
/// lists the ids that have no test. `unknown` has one entry per test and per
/// cited id that is not in `criteria`, in test order and then citation order.
pub fn link(criteria: &[String], tests: &[TestRef]) -> LinkReport {
    let known: HashSet<&str> = criteria.iter().map(String::as_str).collect();
    let mut by_criterion = Vec::with_capacity(criteria.len());
    let mut missing = Vec::new();
    for id in criteria {
        let matched = tests
            .iter()
            .filter(|test| test.criteria.iter().any(|cited| cited == id))
            .cloned()
            .collect::<Vec<_>>();
        if matched.is_empty() {
            missing.push(id.clone());
        }
        by_criterion.push((id.clone(), matched));
    }

    let mut unknown = Vec::new();
    for test in tests {
        for id in &test.criteria {
            if !known.contains(id.as_str()) {
                unknown.push(UnknownRef {
                    test: test.clone(),
                    id: id.clone(),
                });
            }
        }
    }

    LinkReport {
        by_criterion,
        missing,
        unknown,
    }
}

fn walk(root: &Path, dir: &Path, depth: usize, report: &mut ScanReport) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if is_skipped_dir(&entry.file_name()) {
                continue;
            }
            walk(root, &path, depth + 1, report);
        } else if meta.is_file() {
            consider_file(root, &path, &meta, report);
        }
    }
}

fn is_skipped_dir(name: &std::ffi::OsStr) -> bool {
    matches!(
        name.to_str(),
        Some(".git" | "target" | "node_modules" | "dist" | "generated" | "fixtures")
    )
}

fn consider_file(root: &Path, path: &Path, meta: &fs::Metadata, report: &mut ScanReport) {
    let rust = is_rust_file(path);
    let typescript =
        is_script_file(path) && (is_named_test_file(path) || sits_under_test_dir(root, path));
    if !rust && !typescript {
        return;
    }
    let file = relative_slash(root, path);
    if meta.len() > MAX_FILE_BYTES {
        report.skipped.push(SkippedFile {
            file,
            reason: SkipReason::FileTooLarge,
        });
        return;
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            report.skipped.push(SkippedFile {
                file,
                reason: SkipReason::NotUtf8,
            });
            return;
        }
    };
    let kind = if rust { TestKind::Rust } else { TestKind::Ts };
    let found = if rust {
        scan_rust(&text)
    } else {
        scan_typescript(&text)
    };
    for item in found {
        report.tests.push(TestRef {
            criteria: criteria_of(&item.name, &item.comments),
            name: item.name,
            file: file.clone(),
            line: item.line,
            kind,
            ignored: item.ignored,
        });
    }
}

fn is_rust_file(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("rs")
}

fn is_script_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("ts" | "tsx" | "js" | "mjs")
    )
}

fn is_named_test_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.contains(".test.") || name.contains(".spec."))
}

fn sits_under_test_dir(root: &Path, path: &Path) -> bool {
    if root
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == "tests" || name == "e2e")
    {
        return true;
    }
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    relative.components().any(|component| match component {
        Component::Normal(name) => name == "tests" || name == "e2e",
        _ => false,
    })
}

fn relative_slash(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let mut parts = Vec::new();
    for component in relative.components() {
        if let Component::Normal(part) = component {
            parts.push(part.to_string_lossy().into_owned());
        }
    }
    if parts.is_empty() {
        return path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    parts.join("/")
}

struct Found {
    name: String,
    line: usize,
    ignored: bool,
    comments: Vec<String>,
}

/// Ids are collected in source order and deduplicated.
///
/// Comment lines come first, from top to bottom: for Rust that is the `//`
/// and `///` lines above the attribute block, then the attribute and comment
/// lines inside the block; for TypeScript it is the `//` lines directly above
/// the call. The test name is scanned after that, left to right. A lowercase
/// `c` plus 2 to 4 digits, bounded by a non-letter and followed by `_` or a
/// space, gives `C-<digits>`. Every `C-<2 to 4 digits>` mention is kept too.
fn criteria_of(name: &str, comments: &[String]) -> Vec<String> {
    let mut ids = Vec::new();
    for line in comments {
        push_mentions(&mut ids, line);
    }
    push_name_ids(&mut ids, name);
    ids
}

fn push_unique(ids: &mut Vec<String>, id: String) {
    if !ids.iter().any(|existing| existing == &id) {
        ids.push(id);
    }
}

fn push_mentions(ids: &mut Vec<String>, text: &str) {
    let mut index = 0;
    while index < text.len() {
        if let Some(id) = mention_at(text, index) {
            push_unique(ids, id);
        }
        index += utf8_len(text, index);
    }
}

fn push_name_ids(ids: &mut Vec<String>, name: &str) {
    let lower = name.to_ascii_lowercase();
    let mut index = 0;
    while index < name.len() {
        if let Some(id) = prefix_at(&lower, index) {
            push_unique(ids, id);
        }
        if let Some(id) = mention_at(name, index) {
            push_unique(ids, id);
        }
        index += utf8_len(name, index);
    }
}

fn utf8_len(text: &str, index: usize) -> usize {
    text[index..]
        .chars()
        .next()
        .map(char::len_utf8)
        .unwrap_or(1)
}

fn boundary_before(text: &str, index: usize) -> bool {
    if index == 0 {
        return true;
    }
    match text[..index].chars().next_back() {
        Some(ch) => !ch.is_alphanumeric(),
        None => true,
    }
}

fn prefix_at(lower: &str, index: usize) -> Option<String> {
    if !boundary_before(lower, index) {
        return None;
    }
    let bytes = lower.as_bytes();
    if bytes.get(index) != Some(&b'c') {
        return None;
    }
    let start = index + 1;
    let mut end = start;
    while end < bytes.len() && end - start < 4 && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end - start < 2 {
        return None;
    }
    if bytes.get(end) != Some(&b'_') && bytes.get(end) != Some(&b' ') {
        return None;
    }
    Some(format!("C-{}", &lower[start..end]))
}

fn mention_at(text: &str, index: usize) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.get(index) != Some(&b'C') || bytes.get(index + 1) != Some(&b'-') {
        return None;
    }
    let start = index + 2;
    let mut end = start;
    while end < bytes.len() && end - start < 4 && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end - start < 2 {
        return None;
    }
    if bytes.get(end).is_some_and(u8::is_ascii_digit) {
        return None;
    }
    Some(format!("C-{}", &text[start..end]))
}

#[derive(Default)]
struct Pending {
    above: Vec<String>,
    block: Vec<String>,
    in_block: bool,
    has_test: bool,
    ignored: bool,
}

impl Pending {
    fn clear(&mut self) {
        *self = Pending::default();
    }

    fn comments(&self) -> Vec<String> {
        let mut lines = self.above.clone();
        lines.extend(self.block.iter().cloned());
        lines
    }
}

fn scan_rust(text: &str) -> Vec<Found> {
    let lines: Vec<&str> = text.lines().collect();
    let mut pending = Pending::default();
    let mut found = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let trimmed = lines[index].trim();
        if trimmed.is_empty() {
            index += 1;
            continue;
        }
        if trimmed.starts_with("//") {
            let line = lines[index].to_string();
            if pending.in_block {
                pending.block.push(line);
            } else {
                pending.above.push(line);
            }
            index += 1;
            continue;
        }
        if trimmed.starts_with("#[") {
            let Some(run) = eat_attributes(&lines, index) else {
                pending.clear();
                index += 1;
                continue;
            };
            if run.last_line < index || run.last_line >= lines.len() {
                pending.clear();
                index += 1;
                continue;
            }
            for line in &lines[index..=run.last_line] {
                pending.block.push((*line).to_string());
            }
            pending.in_block = true;
            pending.has_test |= run.has_test;
            pending.ignored |= run.ignored;
            let line = lines[run.last_line];
            let column = if line.is_char_boundary(run.col.min(line.len())) {
                run.col.min(line.len())
            } else {
                line.len()
            };
            if let Some(name) = match_fn(&line[column..]) {
                if pending.has_test {
                    push_found(&mut found, name, run.last_line + 1, &pending);
                }
                pending.clear();
            }
            index = run.last_line + 1;
            continue;
        }
        if let Some(name) = match_fn(trimmed) {
            if pending.has_test {
                push_found(&mut found, name, index + 1, &pending);
            }
            pending.clear();
            index += 1;
            continue;
        }
        pending.clear();
        index += 1;
    }
    found
}

fn push_found(found: &mut Vec<Found>, name: &str, line: usize, pending: &Pending) {
    found.push(Found {
        name: name.to_string(),
        line,
        ignored: pending.ignored,
        comments: pending.comments(),
    });
}

struct AttrRun {
    last_line: usize,
    col: usize,
    has_test: bool,
    ignored: bool,
}

fn eat_attributes(lines: &[&str], start: usize) -> Option<AttrRun> {
    let mut cursor = Cursor {
        lines,
        line: start,
        col: 0,
    };
    cursor.skip_spaces();
    let mut run = AttrRun {
        last_line: start,
        col: cursor.col,
        has_test: false,
        ignored: false,
    };
    let mut any = false;
    loop {
        cursor.skip_spaces();
        if !cursor.rest_of_line().starts_with("#[") {
            break;
        }
        let body = cursor.parse_attribute()?;
        any = true;
        let path = attribute_path(&body);
        if is_test_path(path) {
            run.has_test = true;
        }
        if path == "ignore" {
            run.ignored = true;
        }
        if cursor.line >= lines.len() {
            return None;
        }
        run.last_line = cursor.line;
        run.col = cursor.col;
    }
    if any {
        Some(run)
    } else {
        None
    }
}

fn attribute_path(body: &str) -> &str {
    let body = body.trim_start();
    let mut end = 0;
    for ch in body.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == ':' {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    &body[..end]
}

fn is_test_path(path: &str) -> bool {
    path == "test" || path.ends_with("::test")
}

struct Cursor<'a> {
    lines: &'a [&'a str],
    line: usize,
    col: usize,
}

impl<'a> Cursor<'a> {
    fn rest_of_line(&self) -> &'a str {
        let Some(line) = self.lines.get(self.line) else {
            return "";
        };
        if self.col > line.len() || !line.is_char_boundary(self.col) {
            return "";
        }
        &line[self.col..]
    }

    fn skip_spaces(&mut self) {
        while let Some(ch) = self.peek_in_line() {
            if ch.is_whitespace() {
                self.col += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn peek_in_line(&self) -> Option<char> {
        self.rest_of_line().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        if self.line >= self.lines.len() {
            return None;
        }
        if self.col >= self.lines[self.line].len() {
            self.line += 1;
            self.col = 0;
            return Some('\n');
        }
        let ch = self.rest_of_line().chars().next()?;
        self.col += ch.len_utf8();
        Some(ch)
    }

    fn parse_attribute(&mut self) -> Option<String> {
        if self.bump() != Some('#') || self.bump() != Some('[') {
            return None;
        }
        let mut body = String::new();
        let mut depth = 1;
        let mut in_string: Option<char> = None;
        while let Some(ch) = self.bump() {
            if let Some(quote) = in_string {
                body.push(ch);
                if ch == '\\' {
                    if let Some(next) = self.bump() {
                        body.push(next);
                    }
                } else if ch == quote {
                    in_string = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' => {
                    in_string = Some(ch);
                    body.push(ch);
                }
                '[' => {
                    depth += 1;
                    body.push(ch);
                }
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(body);
                    }
                    body.push(ch);
                }
                other => body.push(other),
            }
        }
        None
    }
}

fn match_fn(input: &str) -> Option<&str> {
    let input = input.trim_start();
    let after_vis = strip_visibility(input)?;
    let after_async = strip_async(after_vis);
    let after_fn = strip_word(after_async, "fn")?;
    if !after_fn.starts_with(char::is_whitespace) {
        return None;
    }
    take_ident(after_fn.trim_start())
}

fn strip_visibility(input: &str) -> Option<&str> {
    let Some(after_pub) = strip_word(input, "pub") else {
        return Some(input);
    };
    let after_pub = after_pub.trim_start();
    let Some(after_paren) = after_pub.strip_prefix('(') else {
        return Some(after_pub);
    };
    let after_paren = after_paren.trim_start();
    let after_crate = after_paren.strip_prefix("crate")?;
    if continues_ident(after_crate) {
        return None;
    }
    let after_crate = after_crate.trim_start();
    let after_close = after_crate.strip_prefix(')')?;
    Some(after_close.trim_start())
}

fn strip_async(input: &str) -> &str {
    if let Some(rest) = strip_word(input, "async") {
        if rest.starts_with(char::is_whitespace) {
            return rest.trim_start();
        }
    }
    input
}

fn strip_word<'a>(input: &'a str, word: &str) -> Option<&'a str> {
    let rest = input.strip_prefix(word)?;
    if continues_ident(rest) {
        return None;
    }
    Some(rest)
}

fn continues_ident(input: &str) -> bool {
    input.starts_with(|ch: char| ch == '_' || ch.is_ascii_alphanumeric())
}

fn take_ident(input: &str) -> Option<&str> {
    let mut chars = input.chars();
    let first = chars.next()?;
    if first != '_' && !first.is_ascii_alphabetic() {
        return None;
    }
    let mut end = first.len_utf8();
    for ch in chars {
        if ch == '_' || ch.is_ascii_alphanumeric() {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    Some(&input[..end])
}

struct TsScanner<'a> {
    text: &'a str,
    index: usize,
    line: usize,
    line_start: bool,
    pending: Vec<String>,
    found: Vec<Found>,
    nest: u32,
}

fn scan_typescript(text: &str) -> Vec<Found> {
    let mut scanner = TsScanner {
        text,
        index: 0,
        line: 1,
        line_start: true,
        pending: Vec::new(),
        found: Vec::new(),
        nest: 0,
    };
    scanner.scan();
    scanner.found
}

impl<'a> TsScanner<'a> {
    fn scan(&mut self) {
        while self.index < self.text.len() {
            let before = self.index;
            if self.starts_with("//") {
                self.consume_line_comment();
            } else if self.starts_with("/*") {
                self.pending.clear();
                self.line_start = false;
                self.skip_block_comment();
            } else if let Some(ch) = self.peek() {
                self.consume_char(ch);
            } else {
                break;
            }
            if self.index == before && self.bump().is_none() {
                break;
            }
        }
    }

    fn consume_char(&mut self, ch: char) {
        if ch == '"' || ch == '\'' || ch == '`' {
            self.pending.clear();
            self.line_start = false;
            self.bump();
            let _ = self.read_string_body(ch);
            return;
        }
        if is_ident_start(ch) {
            self.consume_ident();
            return;
        }
        if ch.is_whitespace() {
            self.bump();
            return;
        }
        self.pending.clear();
        self.line_start = false;
        self.bump();
    }

    fn consume_ident(&mut self) {
        let start = self.index;
        let start_line = self.line;
        let ident = self.read_ident();
        let keyword = is_test_keyword(&ident) && is_call_boundary(self.text, start);
        if keyword && self.try_call(start_line) {
            return;
        }
        self.pending.clear();
        self.line_start = false;
    }

    fn consume_line_comment(&mut self) {
        if self.line_start {
            let comment = self.read_rest_of_line();
            self.pending.push(comment);
        } else {
            self.skip_rest_of_line();
        }
    }

    fn try_call(&mut self, call_line: usize) -> bool {
        self.skip_whitespace();
        let mut ignored = false;
        if self.peek() == Some('.') {
            self.bump();
            self.skip_whitespace();
            let suffix = self.read_ident();
            match suffix.as_str() {
                "only" => {}
                "skip" => ignored = true,
                _ => return false,
            }
            self.skip_whitespace();
        }
        if self.peek() != Some('(') {
            return false;
        }
        self.bump();
        self.skip_whitespace();
        let Some(quote) = self.peek() else {
            return false;
        };
        if quote != '"' && quote != '\'' && quote != '`' {
            return false;
        }
        self.bump();
        let (content, has_substitution) = self.read_string_body(quote);
        if has_substitution {
            return false;
        }
        let comments = std::mem::take(&mut self.pending);
        self.line_start = false;
        self.found.push(Found {
            name: content,
            line: call_line,
            ignored,
            comments,
        });
        true
    }

    fn read_string_body(&mut self, quote: char) -> (String, bool) {
        if self.nest > MAX_TEMPLATE_NEST {
            self.bump();
            return (String::new(), true);
        }
        self.nest += 1;
        let mut content = String::new();
        let mut has_substitution = false;
        while let Some(ch) = self.peek() {
            if ch == '\\' {
                content.push(ch);
                self.bump();
                if let Some(next) = self.peek() {
                    content.push(next);
                    self.bump();
                }
                continue;
            }
            if quote == '`' && self.starts_with("${") {
                has_substitution = true;
                self.bump();
                self.bump();
                self.skip_balanced_braces();
                continue;
            }
            if ch == quote {
                self.bump();
                break;
            }
            // A `'` or `"` string ends at an unescaped newline. Scanning
            // continues on the next line. Template literals still span lines.
            if quote != '`' && ch == '\n' {
                break;
            }
            content.push(ch);
            self.bump();
        }
        self.nest -= 1;
        (content, has_substitution)
    }

    fn skip_balanced_braces(&mut self) {
        let mut depth = 1u32;
        while depth > 0 && self.index < self.text.len() {
            if self.nest > MAX_TEMPLATE_NEST {
                return;
            }
            if self.starts_with("//") {
                self.skip_rest_of_line();
                continue;
            }
            if self.starts_with("/*") {
                self.skip_block_comment();
                continue;
            }
            let Some(ch) = self.peek() else {
                break;
            };
            if ch == '"' || ch == '\'' || ch == '`' {
                self.bump();
                let _ = self.read_string_body(ch);
                continue;
            }
            self.bump();
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
            }
        }
    }

    fn read_ident(&mut self) -> String {
        let start = self.index;
        if self.peek().is_some_and(is_ident_start) {
            self.bump();
        }
        while self.peek().is_some_and(is_ident_continue) {
            self.bump();
        }
        self.text[start..self.index].to_string()
    }

    fn read_rest_of_line(&mut self) -> String {
        let start = self.index;
        self.skip_rest_of_line();
        let mut end = self.index;
        if end > start && self.text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        self.text[start..end].to_string()
    }

    fn skip_rest_of_line(&mut self) {
        while let Some(ch) = self.peek() {
            if ch == '\n' {
                break;
            }
            self.bump();
        }
    }

    fn skip_block_comment(&mut self) {
        if self.starts_with("/*") {
            self.bump();
            self.bump();
        }
        while self.index < self.text.len() {
            if self.starts_with("*/") {
                self.bump();
                self.bump();
                break;
            }
            self.bump();
        }
    }

    fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.text[self.index..].starts_with(prefix)
    }

    fn peek(&self) -> Option<char> {
        self.text[self.index..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.index += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.line_start = true;
        } else if !ch.is_whitespace() {
            self.line_start = false;
        }
        Some(ch)
    }
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_ascii_alphabetic()
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_ascii_alphanumeric()
}

fn is_test_keyword(ident: &str) -> bool {
    matches!(ident, "it" | "test" | "describe")
}

fn is_call_boundary(text: &str, index: usize) -> bool {
    if index == 0 {
        return true;
    }
    match text[..index].chars().next_back() {
        Some(ch) => !ch.is_ascii_alphanumeric() && ch != '_' && ch != '.',
        None => true,
    }
}
