//! Spec Kit reader (feature 011, T1).
//!
//! `read_specs` walks `<root>/docs/specs/<NNN-slug>/` and returns features,
//! criteria and task rows. It never runs tests or other programs. Input that
//! is too large, not UTF-8, missing or linked through a symlink becomes a
//! [`Problem`]; it does not panic.
//!
//! See `docs/specs/011-spec-traffic-light/spec.md`.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Largest Markdown file this crate will read. A larger file is [`ProblemKind::FileTooLarge`].
const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Folder walks stop at this depth and never follow symbolic links or junctions.
const MAX_WALK_DEPTH: usize = 32;

/// A criteria range with more ids than this is [`ProblemKind::RangeTooLarge`] and is not expanded.
const MAX_RANGE_LEN: u64 = 1000;

/// Digit cap for an id token in a criteria cell. Longer tokens are rejected as bad text.
const MAX_ID_DIGITS: usize = 9;

/// Everything `read_specs` found under a project root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadReport {
    /// Feature folders, sorted by [`Feature::id`].
    pub features: Vec<Feature>,
    /// Problems found while reading. Reading continues after each one.
    pub problems: Vec<Problem>,
}

/// One `<root>/docs/specs/<NNN-slug>/` feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    /// Three-digit id from the folder name, for example `"004"`.
    pub id: String,
    /// Slug from the folder name, for example `"worktrees"`.
    pub slug: String,
    /// First `# ` heading, without a leading `Feature NNN: ` prefix.
    pub title: String,
    /// Text of the `**Status:**` line, or of its first nested item.
    pub status: Option<String>,
    /// Criteria defined in `spec.md`, in file order. Duplicates are omitted.
    pub criteria: Vec<Criterion>,
    /// Body rows of the first matching table in `tasks.md`.
    pub tasks: Vec<TaskRow>,
}

/// One acceptance criterion defined by a Markdown list item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Criterion {
    /// Id exactly as written, for example `"C-07"`.
    pub id: String,
    /// The digits of [`Criterion::id`] as a number.
    pub number: u32,
    /// Bold title, without a final `.`. `None` for the plain `**C-NN:**` form.
    pub title: Option<String>,
    /// Rest of the definition line after the closing `**`, Markdown kept.
    pub text: String,
    /// Feature id this criterion belongs to.
    pub feature: String,
    /// 1-based line of the definition in `spec.md`.
    pub line: usize,
    /// Id of the first task row in this feature whose criteria contain [`Criterion::id`].
    pub task: Option<String>,
}

/// One body row of a feature's tasks table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRow {
    /// Leading `T<digits>`, for example `"T2"`.
    pub id: String,
    /// Issue number from an optional `(#N)` after the id. Placeholders are `None`.
    pub issue: Option<u32>,
    /// Text after the first `. ` in the task cell.
    pub title: String,
    /// Cell of the column whose header starts with `Primary agent`.
    pub agent: String,
    /// Cell of the column whose header starts with `Branch`, without surrounding backticks.
    pub branch: String,
    /// Cell of the column whose header starts with `Folders`.
    pub folders: String,
    /// Criterion ids from the `Criteria` cell, with ranges expanded.
    pub criteria: Vec<String>,
}

/// One problem found while reading. `line` is 0 when the problem concerns a whole file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Path relative to the project root, with `/` separators.
    pub file: String,
    /// 1-based line, or 0 for a whole-file problem.
    pub line: usize,
    /// What went wrong.
    pub kind: ProblemKind,
}

/// Why a file or a line was reported in [`ReadReport::problems`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    /// The file is larger than 1 MiB and was not read.
    FileTooLarge,
    /// The file is not valid UTF-8.
    NotUtf8,
    /// A feature folder has no readable `spec.md`.
    MissingSpec,
    /// A list item looks like a criterion, but the id has 1 digit or 5 or more.
    BadCriterionId(String),
    /// The same criterion id was defined again. `first` is the feature of the first definition.
    DuplicateCriterion { id: String, first: String },
    /// A criteria cell has a reversed range or some other text that is not an id.
    BadCriteriaCell(String),
    /// A criteria range has more than 1,000 ids and was not expanded.
    RangeTooLarge(String),
}

impl fmt::Display for ProblemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileTooLarge => write!(f, "file is larger than 1 MiB"),
            Self::NotUtf8 => write!(f, "file is not valid UTF-8"),
            Self::MissingSpec => write!(f, "spec.md is missing"),
            Self::BadCriterionId(id) => write!(f, "bad criterion id {id}"),
            Self::DuplicateCriterion { id, first } => {
                write!(
                    f,
                    "duplicate criterion {id}, first defined in feature {first}"
                )
            }
            Self::BadCriteriaCell(cell) => write!(f, "bad criteria cell: {cell}"),
            Self::RangeTooLarge(range) => {
                write!(f, "criteria range is larger than 1000: {range}")
            }
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}: {}", self.file, self.kind)
        } else {
            write!(f, "{}:{}: {}", self.file, self.line, self.kind)
        }
    }
}

/// Reads every feature under `<root>/docs/specs/<NNN-slug>/`.
///
/// Folder names count only when they are exactly three ASCII digits, a `-` and
/// a non-empty slug. Other folders are ignored. Features are sorted by id.
/// Symbolic links and junctions are not followed, and the walk stops at a depth
/// of 32. A file over 1 MiB or that is not valid UTF-8 is reported and not parsed.
pub fn read_specs(root: &Path) -> ReadReport {
    let mut problems = Vec::new();
    let mut defined: BTreeMap<String, String> = BTreeMap::new();
    let mut features = Vec::new();
    for folder in list_feature_dirs(root) {
        features.push(read_feature(&folder, &mut defined, &mut problems));
    }
    ReadReport { features, problems }
}

struct FeatureFolder {
    id: String,
    slug: String,
    path: PathBuf,
}

fn list_feature_dirs(root: &Path) -> Vec<FeatureFolder> {
    let docs = root.join("docs");
    if !enter_dir(&docs, 1) {
        return Vec::new();
    }
    let specs = docs.join("specs");
    if !enter_dir(&specs, 2) {
        return Vec::new();
    }
    read_feature_entries(&specs, 2)
}

/// `depth` is the depth of `path` relative to the project root. Depth 0 is the root itself.
fn enter_dir(path: &Path, depth: usize) -> bool {
    depth <= MAX_WALK_DEPTH && is_real_dir(path)
}

fn is_real_dir(path: &Path) -> bool {
    // `is_dir` alone is not enough: on Windows a junction can report both.
    fs::symlink_metadata(path).is_ok_and(|meta| {
        let file_type = meta.file_type();
        file_type.is_dir() && !file_type.is_symlink()
    })
}

fn read_feature_entries(specs: &Path, depth: usize) -> Vec<FeatureFolder> {
    let child_depth = depth.saturating_add(1);
    if child_depth > MAX_WALK_DEPTH {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(specs) else {
        return Vec::new();
    };
    let mut folders = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        if !is_real_dir(&path) {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Some((id, slug)) = split_feature_name(&name) else {
            continue;
        };
        folders.push(FeatureFolder { id, slug, path });
    }
    folders.sort_by(|a, b| a.id.cmp(&b.id).then(a.slug.cmp(&b.slug)));
    folders
}

/// A feature folder is exactly three ASCII digits, `-`, then a non-empty slug.
fn split_feature_name(name: &str) -> Option<(String, String)> {
    let bytes = name.as_bytes();
    if bytes.len() < 5
        || !bytes[0].is_ascii_digit()
        || !bytes[1].is_ascii_digit()
        || !bytes[2].is_ascii_digit()
        || bytes[3] != b'-'
    {
        return None;
    }
    let slug = &name[4..];
    if slug.is_empty() {
        return None;
    }
    Some((name[..3].to_string(), slug.to_string()))
}

fn read_feature(
    folder: &FeatureFolder,
    defined: &mut BTreeMap<String, String>,
    problems: &mut Vec<Problem>,
) -> Feature {
    let spec_rel = format!("docs/specs/{}-{}/spec.md", folder.id, folder.slug);
    let tasks_rel = format!("docs/specs/{}-{}/tasks.md", folder.id, folder.slug);
    let mut feature = Feature {
        id: folder.id.clone(),
        slug: folder.slug.clone(),
        title: String::new(),
        status: None,
        criteria: Vec::new(),
        tasks: Vec::new(),
    };

    match load_file(&folder.path.join("spec.md")) {
        Loaded::Text(text) => {
            parse_spec(
                &text,
                &folder.id,
                &spec_rel,
                defined,
                &mut feature,
                problems,
            );
        }
        Loaded::TooLarge => push_file_problem(problems, spec_rel, ProblemKind::FileTooLarge),
        Loaded::NotUtf8 => push_file_problem(problems, spec_rel, ProblemKind::NotUtf8),
        Loaded::Missing | Loaded::Unreadable => {
            push_file_problem(problems, spec_rel, ProblemKind::MissingSpec);
        }
    }

    match load_file(&folder.path.join("tasks.md")) {
        Loaded::Text(text) => {
            feature.tasks = parse_tasks(&text, &tasks_rel, problems);
        }
        Loaded::TooLarge => push_file_problem(problems, tasks_rel, ProblemKind::FileTooLarge),
        Loaded::NotUtf8 => push_file_problem(problems, tasks_rel, ProblemKind::NotUtf8),
        Loaded::Missing | Loaded::Unreadable => {}
    }

    assign_tasks(&mut feature);
    feature
}

fn push_file_problem(problems: &mut Vec<Problem>, file: String, kind: ProblemKind) {
    problems.push(Problem {
        file,
        line: 0,
        kind,
    });
}

enum Loaded {
    Text(String),
    Missing,
    TooLarge,
    NotUtf8,
    /// A symlink, or a node that could not be read. Symlinks are never followed.
    Unreadable,
}

fn load_file(path: &Path) -> Loaded {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Loaded::Missing,
        Err(_) => return Loaded::Unreadable,
    };
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        return Loaded::Unreadable;
    }
    if !file_type.is_file() {
        return Loaded::Missing;
    }
    if meta.len() > MAX_FILE_BYTES {
        return Loaded::TooLarge;
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => return Loaded::Unreadable,
    };
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Loaded::TooLarge;
    }
    match String::from_utf8(bytes) {
        Ok(text) => Loaded::Text(strip_bom(text)),
        Err(_) => Loaded::NotUtf8,
    }
}

fn strip_bom(text: String) -> String {
    match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    }
}

fn parse_spec(
    text: &str,
    feature_id: &str,
    file: &str,
    defined: &mut BTreeMap<String, String>,
    feature: &mut Feature,
    problems: &mut Vec<Problem>,
) {
    let lines: Vec<&str> = text.lines().collect();
    feature.title = title_from(&lines, feature_id);
    feature.status = status_from(&lines);

    let mut fence: Option<OpenFence> = None;
    for (idx, line) in lines.iter().enumerate() {
        if fence_hides_line(line, &mut fence) {
            continue;
        }
        let Some(item) = list_item_text(line) else {
            continue;
        };
        match criterion_match(item) {
            CriterionMatch::No => {}
            CriterionMatch::Bad(id) => problems.push(Problem {
                file: file.to_string(),
                line: idx + 1,
                kind: ProblemKind::BadCriterionId(id),
            }),
            CriterionMatch::Yes {
                id,
                number,
                title,
                text,
            } => {
                if let Some(first) = defined.get(&id) {
                    problems.push(Problem {
                        file: file.to_string(),
                        line: idx + 1,
                        kind: ProblemKind::DuplicateCriterion {
                            id,
                            first: first.clone(),
                        },
                    });
                    continue;
                }
                defined.insert(id.clone(), feature_id.to_string());
                feature.criteria.push(Criterion {
                    id,
                    number,
                    title,
                    text,
                    feature: feature_id.to_string(),
                    line: idx + 1,
                    task: None,
                });
            }
        }
    }
}

fn title_from(lines: &[&str], feature_id: &str) -> String {
    let prefix = format!("Feature {feature_id}: ");
    for line in lines {
        let Some(heading) = line.trim().strip_prefix("# ") else {
            continue;
        };
        let heading = heading.trim();
        let heading = heading.strip_prefix(&prefix).unwrap_or(heading).trim();
        return heading.to_string();
    }
    String::new()
}

fn status_from(lines: &[&str]) -> Option<String> {
    let (idx, line) = lines
        .iter()
        .enumerate()
        .find(|(_, line)| line.contains("**Status:**"))?;
    let marker = "**Status:**";
    let at = line.find(marker)?;
    let after = line[at + marker.len()..].trim();
    if !after.is_empty() {
        return Some(after.to_string());
    }
    let base = indent_width(line);
    for next in lines.iter().skip(idx + 1) {
        if next.trim().is_empty() {
            continue;
        }
        if indent_width(next) <= base {
            break;
        }
        if let Some(text) = list_item_text(next) {
            let text = text.trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
    }
    None
}

fn indent_width(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .fold(0, |width, ch| width + if ch == '\t' { 4 } else { 1 })
}

/// Text of a Markdown list item, after the marker. Accepts `-`, `*`, `+` and `1.` / `1)`.
fn list_item_text(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let bytes = rest.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    if matches!(bytes[0], b'-' | b'*' | b'+') {
        let after = &rest[1..];
        if after.starts_with([' ', '\t']) {
            return Some(after.trim_start());
        }
        return None;
    }
    let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digit_len == 0 {
        return None;
    }
    let after_digits = &rest[digit_len..];
    if let Some(after) = after_digits.strip_prefix(". ") {
        return Some(after.trim_start());
    }
    if let Some(after) = after_digits.strip_prefix(".\t") {
        return Some(after.trim_start());
    }
    if let Some(after) = after_digits.strip_prefix(") ") {
        return Some(after.trim_start());
    }
    if let Some(after) = after_digits.strip_prefix(")\t") {
        return Some(after.trim_start());
    }
    None
}

enum CriterionMatch {
    No,
    Bad(String),
    Yes {
        id: String,
        number: u32,
        title: Option<String>,
        text: String,
    },
}

/// A definition is a list item whose text starts with `**C-<digits>:**` or `**C-<digits>: <title>**`.
/// `<digits>` is 2 to 4 ASCII digits. One digit, or five or more, is [`CriterionMatch::Bad`].
fn criterion_match(item: &str) -> CriterionMatch {
    let Some(after_mark) = item.strip_prefix("**C-") else {
        return CriterionMatch::No;
    };
    let digit_len = after_mark.bytes().take_while(u8::is_ascii_digit).count();
    if digit_len == 0 {
        return CriterionMatch::No;
    }
    let digits = &after_mark[..digit_len];
    let rest = &after_mark[digit_len..];
    if !rest.starts_with(':') {
        return CriterionMatch::No;
    }
    if !(2..=4).contains(&digit_len) {
        return CriterionMatch::Bad(format!("C-{digits}"));
    }
    let Ok(number) = digits.parse::<u32>() else {
        return CriterionMatch::Bad(format!("C-{digits}"));
    };
    let id = format!("C-{digits}");
    if let Some(body) = rest.strip_prefix(":**") {
        return CriterionMatch::Yes {
            id,
            number,
            title: None,
            text: body.trim().to_string(),
        };
    }
    let Some(after_colon) = rest.strip_prefix(':') else {
        return CriterionMatch::No;
    };
    if !after_colon.starts_with([' ', '\t']) {
        return CriterionMatch::No;
    }
    let after_colon = after_colon.trim_start();
    let Some(end) = after_colon.find("**") else {
        return CriterionMatch::No;
    };
    let raw_title = after_colon[..end].trim();
    if raw_title.is_empty() {
        return CriterionMatch::No;
    }
    let title = raw_title.strip_suffix('.').unwrap_or(raw_title).trim();
    if title.is_empty() {
        return CriterionMatch::No;
    }
    CriterionMatch::Yes {
        id,
        number,
        title: Some(title.to_string()),
        text: after_colon[end + 2..].trim().to_string(),
    }
}

struct OpenFence {
    ch: u8,
    len: usize,
}

/// Returns true when `line` is a fence marker or sits inside an open fence.
fn fence_hides_line(line: &str, open: &mut Option<OpenFence>) -> bool {
    if let Some(current) = open.as_ref() {
        if closes_fence(line, current) {
            *open = None;
        }
        return true;
    }
    if let Some(opened) = open_fence(line) {
        *open = Some(opened);
        return true;
    }
    false
}

fn open_fence(line: &str) -> Option<OpenFence> {
    let (ch, len, rest) = fence_marker(line)?;
    if ch == b'`' && rest.contains('`') {
        return None;
    }
    Some(OpenFence { ch, len })
}

fn closes_fence(line: &str, open: &OpenFence) -> bool {
    let Some((ch, len, rest)) = fence_marker(line) else {
        return false;
    };
    ch == open.ch && len >= open.len && rest.trim().is_empty()
}

/// A fence marker is three or more `` ` `` or `~`, after any leading indent.
fn fence_marker(line: &str) -> Option<(u8, usize, &str)> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    let bytes = trimmed.as_bytes();
    if bytes.len() < 3 {
        return None;
    }
    let ch = bytes[0];
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let len = bytes.iter().take_while(|b| **b == ch).count();
    if len < 3 {
        return None;
    }
    Some((ch, len, &trimmed[len..]))
}

fn assign_tasks(feature: &mut Feature) {
    for criterion in &mut feature.criteria {
        criterion.task = feature
            .tasks
            .iter()
            .find(|task| task.criteria.iter().any(|id| id == &criterion.id))
            .map(|task| task.id.clone());
    }
}

struct TaskTable {
    body_start: usize,
    task_idx: usize,
    criteria_idx: usize,
    agent_idx: Option<usize>,
    branch_idx: Option<usize>,
    folders_idx: Option<usize>,
}

fn parse_tasks(text: &str, file: &str, problems: &mut Vec<Problem>) -> Vec<TaskRow> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(table) = find_task_table(&lines) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (idx, line) in lines.iter().enumerate().skip(table.body_start) {
        let Some(cells) = parse_table_row(line) else {
            break;
        };
        if is_delimiter(&cells) {
            continue;
        }
        let Some((id, issue, title)) = parse_task_cell(column(&cells, Some(table.task_idx))) else {
            continue;
        };
        let criteria = parse_criteria_cell(
            column(&cells, Some(table.criteria_idx)),
            file,
            idx + 1,
            problems,
        );
        rows.push(TaskRow {
            id,
            issue,
            title,
            agent: column(&cells, table.agent_idx).to_string(),
            branch: unquote_branch(column(&cells, table.branch_idx)),
            folders: column(&cells, table.folders_idx).to_string(),
            criteria,
        });
    }
    rows
}

fn find_task_table(lines: &[&str]) -> Option<TaskTable> {
    let mut index = 0;
    while index + 1 < lines.len() {
        let Some(header) = parse_table_row(lines[index]) else {
            index += 1;
            continue;
        };
        let Some(delimiter) = parse_table_row(lines[index + 1]) else {
            index += 1;
            continue;
        };
        if !is_delimiter(&delimiter) {
            index += 1;
            continue;
        }
        let task_idx = header.iter().position(|cell| cell.starts_with("Task"));
        let criteria_idx = header.iter().position(|cell| cell == "Criteria");
        if let (Some(task_idx), Some(criteria_idx)) = (task_idx, criteria_idx) {
            return Some(TaskTable {
                body_start: index + 2,
                task_idx,
                criteria_idx,
                agent_idx: header
                    .iter()
                    .position(|cell| cell.starts_with("Primary agent")),
                branch_idx: header.iter().position(|cell| cell.starts_with("Branch")),
                folders_idx: header.iter().position(|cell| cell.starts_with("Folders")),
            });
        }
        index += 2;
        while index < lines.len() && parse_table_row(lines[index]).is_some() {
            index += 1;
        }
    }
    None
}

fn parse_table_row(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    if !trimmed.starts_with('|') {
        return None;
    }
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    Some(
        inner
            .split('|')
            .map(|cell| cell.trim().to_string())
            .collect(),
    )
}

fn is_delimiter(cells: &[String]) -> bool {
    !cells.is_empty()
        && cells.iter().all(|cell| {
            let core = cell.trim_matches(':');
            !core.is_empty() && core.bytes().all(|byte| byte == b'-')
        })
}

fn column(cells: &[String], idx: Option<usize>) -> &str {
    idx.and_then(|index| cells.get(index))
        .map(String::as_str)
        .unwrap_or("")
}

fn unquote_branch(cell: &str) -> String {
    let trimmed = cell.trim();
    if let Some(inner) = trimmed
        .strip_prefix('`')
        .and_then(|value| value.strip_suffix('`'))
    {
        return inner.to_string();
    }
    trimmed.to_string()
}

/// Parses `T<digits>`, an optional `(#N)` and the title after the first `. `.
fn parse_task_cell(cell: &str) -> Option<(String, Option<u32>, String)> {
    let cell = cell.trim();
    let rest = cell.strip_prefix('T')?;
    let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digit_len == 0 {
        return None;
    }
    let id = format!("T{}", &rest[..digit_len]);
    let mut rest = rest[digit_len..].trim_start();
    let mut issue = None;
    if let Some(after_open) = rest.strip_prefix("(#") {
        if let Some(close) = after_open.find(')') {
            let inside = &after_open[..close];
            if !inside.is_empty() && inside.bytes().all(|byte| byte.is_ascii_digit()) {
                issue = inside.parse::<u32>().ok();
            }
            rest = after_open[close + 1..].trim_start();
        }
    }
    let title = match rest.find(". ") {
        Some(at) => rest[at + 2..].trim().to_string(),
        None => String::new(),
    };
    Some((id, issue, title))
}

fn parse_criteria_cell(
    cell: &str,
    file: &str,
    line: usize,
    problems: &mut Vec<Problem>,
) -> Vec<String> {
    let cell = cell.trim();
    if is_empty_criteria(cell) {
        return Vec::new();
    }
    let mut ids = Vec::new();
    let mut saw_item = false;
    for part in cell.replace(" and ", ",").split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        saw_item = true;
        match classify_criteria_item(part) {
            CriteriaItem::Id(id) => ids.push(id),
            CriteriaItem::Range(expanded) => ids.extend(expanded),
            CriteriaItem::TooLarge(range) => problems.push(Problem {
                file: file.to_string(),
                line,
                kind: ProblemKind::RangeTooLarge(range),
            }),
            CriteriaItem::Bad(text) => problems.push(Problem {
                file: file.to_string(),
                line,
                kind: ProblemKind::BadCriteriaCell(text),
            }),
        }
    }
    if !saw_item {
        problems.push(Problem {
            file: file.to_string(),
            line,
            kind: ProblemKind::BadCriteriaCell(cell.to_string()),
        });
    }
    ids
}

fn is_empty_criteria(cell: &str) -> bool {
    cell.is_empty() || cell == "—" || cell == "-" || cell.eq_ignore_ascii_case("n/a")
}

enum CriteriaItem {
    Id(String),
    Range(Vec<String>),
    TooLarge(String),
    Bad(String),
}

fn classify_criteria_item(part: &str) -> CriteriaItem {
    if let Some((start, end, width)) = split_range(part) {
        if end < start {
            return CriteriaItem::Bad(part.to_string());
        }
        let Some(count) = end.checked_sub(start).and_then(|diff| diff.checked_add(1)) else {
            return CriteriaItem::TooLarge(part.to_string());
        };
        if count > MAX_RANGE_LEN {
            return CriteriaItem::TooLarge(part.to_string());
        }
        let mut ids = Vec::new();
        for offset in 0..count {
            let Some(n) = start.checked_add(offset) else {
                return CriteriaItem::TooLarge(part.to_string());
            };
            ids.push(format!("C-{n:0width$}"));
        }
        return CriteriaItem::Range(ids);
    }
    if let Some(id) = single_id(part) {
        return CriteriaItem::Id(id);
    }
    CriteriaItem::Bad(part.to_string())
}

fn split_range(part: &str) -> Option<(u64, u64, usize)> {
    let (left, right) = part.split_once(" to ")?;
    let (start, width) = parse_id_number(left)?;
    let (end, _) = parse_id_number(right)?;
    Some((start, end, width))
}

fn single_id(part: &str) -> Option<String> {
    parse_id_number(part).map(|_| part.to_string())
}

fn parse_id_number(token: &str) -> Option<(u64, usize)> {
    let digits = token.strip_prefix("C-")?;
    if digits.is_empty()
        || digits.len() > MAX_ID_DIGITS
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let number = digits.parse::<u64>().ok()?;
    Some((number, digits.len()))
}
