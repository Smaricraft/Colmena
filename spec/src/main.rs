//! `colmena-spec check`: read specs, scan tests, merge results and print a
//! traffic light for every criterion.
//!
//! See feature 011, criteria C-65 and C-66, in
//! `docs/specs/011-spec-traffic-light/spec.md`.

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use colmena_spec::links::{link, scan_tests, TestRef};
use colmena_spec::reader::{read_specs, Criterion};
use colmena_spec::results::{light, merge, parse_junit, parse_libtest, Light, TestResult};

/// Largest results file `check` will read. A larger file is an error (exit 2).
const MAX_RESULTS_BYTES: u64 = 32 * 1024 * 1024;

/// Largest Markdown file this command will read, matching the crate's 1 MiB cap.
const MAX_MARKDOWN_BYTES: u64 = 1024 * 1024;

const USAGE: &str = "usage: colmena-spec check [--root <dir>] [--results <file>]...";

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut stdout = io::stdout();
    let mut stderr = io::stderr();
    let code = run(&args, &mut stdout, &mut stderr);
    ExitCode::from(code)
}

/// Parsed `check` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CheckArgs {
    root: PathBuf,
    results: Vec<PathBuf>,
}

/// Why argument parsing failed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ArgError {
    MissingCommand,
    UnknownCommand(String),
    UnknownFlag(String),
    MissingValue(&'static str),
    DuplicateRoot,
    Unexpected(String),
}

impl std::fmt::Display for ArgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingCommand => write!(f, "missing command"),
            Self::UnknownCommand(name) => write!(f, "unknown command {name}"),
            Self::UnknownFlag(flag) => write!(f, "unknown flag {flag}"),
            Self::MissingValue(flag) => write!(f, "missing value for {flag}"),
            Self::DuplicateRoot => write!(f, "--root given more than once"),
            Self::Unexpected(arg) => write!(f, "unexpected argument {arg}"),
        }
    }
}

/// Why a results file could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ResultsFileError {
    Missing(String),
    Unreadable(String),
    TooLarge(String),
    NotUtf8(String),
    Parse {
        path: String,
        error: colmena_spec::results::ResultsError,
    },
}

impl std::fmt::Display for ResultsFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "results file is missing: {path}"),
            Self::Unreadable(path) => write!(f, "results file is unreadable: {path}"),
            Self::TooLarge(path) => {
                write!(f, "results file is larger than 32 MiB: {path}")
            }
            Self::NotUtf8(path) => write!(f, "results file is not valid UTF-8: {path}"),
            Self::Parse { path, error } => write!(f, "{path}: {error}"),
        }
    }
}

/// One criterion after linking, lights and the manual list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CriterionLine {
    id: String,
    light: Light,
    task: Option<String>,
    tests: Vec<String>,
    manual: bool,
}

fn run(args: &[OsString], stdout: &mut impl Write, stderr: &mut impl Write) -> u8 {
    let parsed = match parse_args(args) {
        Ok(parsed) => parsed,
        Err(err) => {
            let _ = writeln!(stderr, "{err}");
            let _ = writeln!(stderr, "{USAGE}");
            return 2;
        }
    };

    if !is_real_dir(&parsed.root) {
        let _ = writeln!(
            stderr,
            "root is not a directory: {}",
            slash_path(&parsed.root)
        );
        return 2;
    }

    let mut result_lists = Vec::new();
    for path in &parsed.results {
        match load_results(path) {
            Ok(list) => result_lists.push(list),
            Err(err) => {
                let _ = writeln!(stderr, "{err}");
                return 2;
            }
        }
    }
    let merged = merge(&result_lists);

    let report = read_specs(&parsed.root);
    let scan = scan_tests(&parsed.root);
    let manuals = match load_manual_criteria(&parsed.root) {
        Ok(manuals) => manuals,
        Err(err) => {
            let _ = writeln!(stderr, "{err}");
            return 2;
        }
    };

    let mut ids = Vec::new();
    for feature in &report.features {
        for criterion in &feature.criteria {
            ids.push(criterion.id.clone());
        }
    }
    let linked = link(&ids, &scan.tests);
    let tests_by_id: HashMap<&str, &[TestRef]> = linked
        .by_criterion
        .iter()
        .map(|(id, tests)| (id.as_str(), tests.as_slice()))
        .collect();

    let mut features = report.features.clone();
    features.sort_by(|left, right| left.id.cmp(&right.id).then(left.slug.cmp(&right.slug)));

    let mut any_red = false;
    let mut missing_non_manual = false;

    for problem in &report.problems {
        let _ = writeln!(stdout, "problem: {problem}");
    }
    for skipped in &scan.skipped {
        let _ = writeln!(stdout, "skipped: {skipped}");
    }
    for unknown in &linked.unknown {
        let _ = writeln!(stdout, "unknown: {unknown}");
    }

    for feature in &features {
        let _ = writeln!(stdout, "{} {} {}", feature.id, feature.slug, feature.title);
        let mut criteria = feature.criteria.clone();
        criteria.sort_by(|left, right| left.number.cmp(&right.number).then(left.id.cmp(&right.id)));
        for criterion in &criteria {
            let line = criterion_line(criterion, &tests_by_id, &manuals, &merged);
            if line.light == Light::Red {
                any_red = true;
            }
            if !line.manual && line.tests.is_empty() {
                missing_non_manual = true;
            }
            let _ = writeln!(stdout, "{}", format_criterion(&line));
        }
    }

    if !report.problems.is_empty() || any_red || missing_non_manual {
        1
    } else {
        0
    }
}

fn parse_args(args: &[OsString]) -> Result<CheckArgs, ArgError> {
    let mut iter = args.iter();
    let Some(command) = iter.next() else {
        return Err(ArgError::MissingCommand);
    };
    let command = command.to_string_lossy();
    if command != "check" {
        return Err(ArgError::UnknownCommand(command.into_owned()));
    }

    let mut root: Option<PathBuf> = None;
    let mut results = Vec::new();
    while let Some(arg) = iter.next() {
        let text = arg.to_string_lossy();
        if text == "--root" {
            if root.is_some() {
                return Err(ArgError::DuplicateRoot);
            }
            let Some(value) = iter.next() else {
                return Err(ArgError::MissingValue("--root"));
            };
            root = Some(PathBuf::from(value));
            continue;
        }
        if let Some(value) = text.strip_prefix("--root=") {
            if root.is_some() {
                return Err(ArgError::DuplicateRoot);
            }
            if value.is_empty() {
                return Err(ArgError::MissingValue("--root"));
            }
            root = Some(PathBuf::from(value));
            continue;
        }
        if text == "--results" {
            let Some(value) = iter.next() else {
                return Err(ArgError::MissingValue("--results"));
            };
            results.push(PathBuf::from(value));
            continue;
        }
        if let Some(value) = text.strip_prefix("--results=") {
            if value.is_empty() {
                return Err(ArgError::MissingValue("--results"));
            }
            results.push(PathBuf::from(value));
            continue;
        }
        if text.starts_with('-') {
            return Err(ArgError::UnknownFlag(text.into_owned()));
        }
        return Err(ArgError::Unexpected(text.into_owned()));
    }

    Ok(CheckArgs {
        root: root.unwrap_or_else(|| PathBuf::from(".")),
        results,
    })
}

fn load_results(path: &Path) -> Result<Vec<TestResult>, ResultsFileError> {
    let display = slash_path(path);
    let text = read_capped(path, MAX_RESULTS_BYTES).map_err(|err| match err {
        ReadCapError::Missing => ResultsFileError::Missing(display.clone()),
        ReadCapError::Unreadable => ResultsFileError::Unreadable(display.clone()),
        ReadCapError::TooLarge => ResultsFileError::TooLarge(display.clone()),
        ReadCapError::NotUtf8 => ResultsFileError::NotUtf8(display.clone()),
    })?;
    if is_xml_path(path) {
        parse_junit(&text).map_err(|error| ResultsFileError::Parse {
            path: display,
            error,
        })
    } else {
        Ok(parse_libtest(&text))
    }
}

fn load_manual_criteria(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let path = root.join("docs").join("specs").join("manual-criteria.md");
    match read_capped(&path, MAX_MARKDOWN_BYTES) {
        Ok(text) => Ok(parse_manual_criteria(&text)),
        Err(ReadCapError::Missing) => Ok(BTreeMap::new()),
        Err(ReadCapError::Unreadable) => Err(format!(
            "manual criteria file is unreadable: {}",
            slash_path(&path)
        )),
        Err(ReadCapError::TooLarge) => Err(format!(
            "manual criteria file is larger than 1 MiB: {}",
            slash_path(&path)
        )),
        Err(ReadCapError::NotUtf8) => Err(format!(
            "manual criteria file is not valid UTF-8: {}",
            slash_path(&path)
        )),
    }
}

/// Parse `- C-XX: <reason>` list items. Other lines are ignored.
fn parse_manual_criteria(text: &str) -> BTreeMap<String, String> {
    let mut manuals = BTreeMap::new();
    for line in text.lines() {
        if let Some((id, reason)) = parse_manual_line(line) {
            manuals.entry(id).or_insert(reason);
        }
    }
    manuals
}

fn parse_manual_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("- ")?;
    let rest = rest.strip_prefix("C-")?;
    let (digits, after) = split_digits(rest)?;
    if !(2..=4).contains(&digits.len()) {
        return None;
    }
    let reason = after.strip_prefix(':')?.trim();
    if reason.is_empty() {
        return None;
    }
    Some((format!("C-{digits}"), reason.to_string()))
}

fn split_digits(text: &str) -> Option<(&str, &str)> {
    let end = text
        .char_indices()
        .find(|(_, ch)| !ch.is_ascii_digit())
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    if end == 0 {
        return None;
    }
    Some((&text[..end], &text[end..]))
}

fn criterion_line(
    criterion: &Criterion,
    tests_by_id: &HashMap<&str, &[TestRef]>,
    manuals: &BTreeMap<String, String>,
    results: &[TestResult],
) -> CriterionLine {
    let tests = tests_by_id
        .get(criterion.id.as_str())
        .copied()
        .unwrap_or(&[]);
    let mut names: Vec<String> = tests.iter().map(|test| test.name.clone()).collect();
    names.sort();
    names.dedup();
    let manual = manuals.contains_key(&criterion.id);
    let light = if manual {
        Light::Manual
    } else {
        light(&names, results)
    };
    CriterionLine {
        id: criterion.id.clone(),
        light,
        task: criterion.task.clone(),
        tests: names,
        manual,
    }
}

fn format_criterion(line: &CriterionLine) -> String {
    let task = line.task.as_deref().unwrap_or("-");
    let tests = if line.tests.is_empty() {
        "-".to_string()
    } else {
        line.tests.join(", ")
    };
    format!("{} {} {} {}", line.id, light_name(line.light), task, tests)
}

fn light_name(light: Light) -> &'static str {
    match light {
        Light::Grey => "Grey",
        Light::Yellow => "Yellow",
        Light::Red => "Red",
        Light::Green => "Green",
        Light::Manual => "Manual",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadCapError {
    Missing,
    Unreadable,
    TooLarge,
    NotUtf8,
}

fn read_capped(path: &Path, max_bytes: u64) -> Result<String, ReadCapError> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Err(ReadCapError::Missing),
        Err(_) => return Err(ReadCapError::Unreadable),
    };
    let file_type = meta.file_type();
    if file_type.is_symlink() || !file_type.is_file() {
        return Err(ReadCapError::Unreadable);
    }
    if meta.len() > max_bytes {
        return Err(ReadCapError::TooLarge);
    }
    let file = File::open(path).map_err(|_| ReadCapError::Unreadable)?;
    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| ReadCapError::Unreadable)?;
    if bytes.len() as u64 > max_bytes {
        return Err(ReadCapError::TooLarge);
    }
    String::from_utf8(bytes).map_err(|_| ReadCapError::NotUtf8)
}

fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| {
        let file_type = meta.file_type();
        file_type.is_dir() && !file_type.is_symlink()
    })
}

fn is_xml_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
}

fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    /// C-65: argument parsing for `check`.
    #[test]
    fn c65_parse_args() {
        let parsed = parse_args(&os(&["check"])).expect("bare check");
        assert_eq!(parsed.root, PathBuf::from("."));
        assert!(parsed.results.is_empty());

        let parsed = parse_args(&os(&[
            "check",
            "--root",
            "repo",
            "--results",
            "a.txt",
            "--results",
            "b.xml",
        ]))
        .expect("flags");
        assert_eq!(parsed.root, PathBuf::from("repo"));
        assert_eq!(
            parsed.results,
            vec![PathBuf::from("a.txt"), PathBuf::from("b.xml")]
        );

        assert_eq!(parse_args(&os(&[])), Err(ArgError::MissingCommand));
        assert_eq!(
            parse_args(&os(&["scan"])),
            Err(ArgError::UnknownCommand("scan".to_string()))
        );
        assert_eq!(
            parse_args(&os(&["check", "--root"])),
            Err(ArgError::MissingValue("--root"))
        );
        assert_eq!(
            parse_args(&os(&["check", "--results"])),
            Err(ArgError::MissingValue("--results"))
        );
        assert_eq!(
            parse_args(&os(&["check", "--nope"])),
            Err(ArgError::UnknownFlag("--nope".to_string()))
        );
    }

    /// C-65: lights print as the variant names, and missing task or tests as `-`.
    #[test]
    fn c65_format_criterion() {
        let line = CriterionLine {
            id: "C-9101".to_string(),
            light: Light::Green,
            task: Some("T1".to_string()),
            tests: vec!["c9101_ok".to_string()],
            manual: false,
        };
        assert_eq!(format_criterion(&line), "C-9101 Green T1 c9101_ok");

        let line = CriterionLine {
            id: "C-9104".to_string(),
            light: Light::Grey,
            task: None,
            tests: Vec::new(),
            manual: false,
        };
        assert_eq!(format_criterion(&line), "C-9104 Grey - -");
    }

    /// C-66: manual list items, ignored lines, and first reason wins.
    #[test]
    fn c66_parse_manual_criteria() {
        let text = "\
# Manual criteria

- C-11: the CI workflow
- C-12: the commands section
not a list item
- C-13: the dev guide
- C-1: too short
- C-12345: too long
- C-11: ignored duplicate
";
        let manuals = parse_manual_criteria(text);
        assert_eq!(manuals.len(), 3);
        assert_eq!(
            manuals.get("C-11").map(String::as_str),
            Some("the CI workflow")
        );
        assert_eq!(
            manuals.get("C-12").map(String::as_str),
            Some("the commands section")
        );
        assert_eq!(
            manuals.get("C-13").map(String::as_str),
            Some("the dev guide")
        );
        assert!(!manuals.contains_key("C-1"));
    }

    /// C-66: a manual criterion is Manual even with no tests or a failing result.
    #[test]
    fn c66_manual_light_overrides() {
        let criterion = Criterion {
            id: "C-9105".to_string(),
            number: 9105,
            title: None,
            text: "manual".to_string(),
            feature: "001".to_string(),
            line: 1,
            task: Some("T1".to_string()),
        };
        let mut manuals = BTreeMap::new();
        manuals.insert("C-9105".to_string(), "checked by hand".to_string());
        let tests_by_id = HashMap::new();
        let line = criterion_line(&criterion, &tests_by_id, &manuals, &[]);
        assert_eq!(line.light, Light::Manual);
        assert!(line.manual);
        assert!(line.tests.is_empty());
    }

    #[test]
    fn c65_xml_extension() {
        assert!(is_xml_path(Path::new("out.xml")));
        assert!(is_xml_path(Path::new("out.XML")));
        assert!(!is_xml_path(Path::new("out.txt")));
        assert!(!is_xml_path(Path::new("xml")));
    }

    #[test]
    fn c65_slash_path_uses_forward_slashes() {
        assert_eq!(slash_path(Path::new("a/b/c")), "a/b/c");
    }
}
