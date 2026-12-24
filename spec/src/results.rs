//! JUnit XML and `cargo test` output, merged into a traffic light.
//!
//! See feature 011, criteria C-61 to C-64, in
//! `docs/specs/011-spec-traffic-light/spec.md`.

use std::collections::BTreeMap;
use std::fmt;

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use quick_xml::XmlVersion;

/// Deepest element nesting [`parse_junit`] accepts. One more level is [`ResultsError::TooDeep`].
const MAX_DEPTH: usize = 64;

/// Most `testcase` elements [`parse_junit`] returns. One more is [`ResultsError::TooManyResults`].
const MAX_RESULTS: usize = 200_000;

/// One test result from JUnit XML or libtest output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    /// Test name. For libtest this is the last `::` segment of [`Self::path`].
    pub name: String,
    /// Merge key. JUnit uses `classname::name`, or `name` when `classname` is absent.
    /// Libtest uses the full test path.
    pub path: String,
    /// Pass, fail, or skip.
    pub outcome: Outcome,
}

/// Outcome of one test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The test passed.
    Passed,
    /// The test failed, or JUnit reported an error.
    Failed,
    /// The test was skipped or ignored.
    Skipped,
}

/// Why [`parse_junit`] rejected a document.
///
/// Custom entities are never expanded. A document type declaration is rejected
/// before any entity reference in the body is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultsError {
    /// The XML is not well formed. The string is the parser's detail.
    Malformed(String),
    /// The document contains a `<!DOCTYPE …>` declaration.
    DoctypeNotAllowed,
    /// An element is nested more than 64 levels deep.
    TooDeep,
    /// The document contains more than 200,000 `testcase` elements.
    TooManyResults,
}

impl fmt::Display for ResultsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(detail) => write!(f, "malformed test results: {detail}"),
            Self::DoctypeNotAllowed => {
                write!(f, "document type declarations are not allowed")
            }
            Self::TooDeep => write!(f, "test results are nested too deeply"),
            Self::TooManyResults => write!(f, "too many test results"),
        }
    }
}

impl std::error::Error for ResultsError {}

/// Traffic light for the tests linked to one criterion.
///
/// [`light`] never returns [`Light::Manual`]. Task T4 uses that variant for
/// criteria a human checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// No test is linked to the criterion.
    Grey,
    /// Linked tests have no results, or only skipped ones.
    Yellow,
    /// A linked test failed.
    Red,
    /// A linked test passed, and none failed.
    Green,
    /// Reserved for manual criteria. Not produced by [`light`].
    Manual,
}

/// A `testcase` element that is still open.
struct OpenCase {
    depth: usize,
    name: String,
    classname: Option<String>,
    outcome: Outcome,
}

/// Parses JUnit XML into one [`TestResult`] per `testcase` element.
///
/// `testsuites` documents and a bare `testsuite` both work. A `failure` or
/// `error` child makes the case [`Outcome::Failed`], a `skipped` child makes
/// it [`Outcome::Skipped`], and anything else is [`Outcome::Passed`].
///
/// # Errors
///
/// Returns [`ResultsError`] for a document type declaration, for nesting
/// deeper than 64, for more than 200,000 cases, and for XML that is not well
/// formed. This function does not panic on input.
pub fn parse_junit(xml: &str) -> Result<Vec<TestResult>, ResultsError> {
    let mut reader = Reader::from_str(xml);
    // quick-xml does not expand custom entities. `expand_empty_elements` stays
    // off so a self-closing tag is one event, and end tags must match.
    let config = reader.config_mut();
    config.expand_empty_elements = false;
    config.check_end_names = true;

    let mut depth = 0usize;
    let mut open: Vec<OpenCase> = Vec::new();
    let mut results = Vec::new();

    loop {
        let event = match reader.read_event() {
            Ok(event) => event,
            Err(err) => {
                let position = reader.error_position();
                return Err(ResultsError::Malformed(format!(
                    "{err} at position {position}"
                )));
            }
        };
        match event {
            Event::Start(start) => open_element(&start, &mut depth, &mut open)?,
            Event::Empty(start) => {
                open_element(&start, &mut depth, &mut open)?;
                close_element(&mut depth, &mut open, &mut results)?;
            }
            Event::End(_) => close_element(&mut depth, &mut open, &mut results)?,
            Event::DocType(_) => return Err(ResultsError::DoctypeNotAllowed),
            Event::Eof => {
                if depth != 0 {
                    return Err(ResultsError::Malformed("unclosed element".to_owned()));
                }
                break;
            }
            // Text, CDATA, comments and references are not markup. A `<!DOCTYPE`
            // string inside them is not a `DocType` event, so it is left alone.
            _ => {}
        }
    }
    Ok(results)
}

/// Parses the plain text of `cargo test`.
///
/// Recognized lines are `test <path> ... ok`, `test <path> ... FAILED`, and
/// `test <path> ... ignored` with an optional `, <reason>`. Every other line
/// is ignored. This function does not panic on input.
pub fn parse_libtest(text: &str) -> Vec<TestResult> {
    let mut results = Vec::new();
    for line in text.lines() {
        let Some(result) = parse_libtest_line(line.trim_end()) else {
            continue;
        };
        results.push(result);
    }
    results
}

/// Merges result lists by [`TestResult::path`].
///
/// [`Outcome::Failed`] wins over [`Outcome::Passed`], and `Passed` wins over
/// [`Outcome::Skipped`]. The returned list is sorted by path.
pub fn merge(lists: &[Vec<TestResult>]) -> Vec<TestResult> {
    let mut by_path: BTreeMap<String, TestResult> = BTreeMap::new();
    for result in lists.iter().flatten() {
        let replace = match by_path.get(&result.path) {
            Some(existing) => outcome_rank(result.outcome) > outcome_rank(existing.outcome),
            None => true,
        };
        if replace {
            by_path.insert(result.path.clone(), result.clone());
        }
    }
    by_path.into_values().collect()
}

/// The traffic light for one criterion.
///
/// `linked` holds the names of the tests linked to that criterion. A result
/// matches a linked name `n` when `name` equals `n`, `name` ends with `" " + n`
/// or starts with `n + " "`, `path` ends with `"::" + n`, or `path` starts with
/// `n + "::"`.
///
/// Returns [`Light::Grey`] when `linked` is empty, [`Light::Red`] when any
/// match failed, [`Light::Green`] when a match passed, and [`Light::Yellow`]
/// when the linked tests have no results or only skipped ones.
pub fn light(linked: &[String], results: &[TestResult]) -> Light {
    if linked.is_empty() {
        return Light::Grey;
    }
    let mut saw_passed = false;
    for result in results {
        if !linked.iter().any(|name| result_matches(result, name)) {
            continue;
        }
        match result.outcome {
            Outcome::Failed => return Light::Red,
            Outcome::Passed => saw_passed = true,
            Outcome::Skipped => {}
        }
    }
    if saw_passed {
        Light::Green
    } else {
        Light::Yellow
    }
}

fn open_element(
    start: &BytesStart<'_>,
    depth: &mut usize,
    open: &mut Vec<OpenCase>,
) -> Result<(), ResultsError> {
    *depth += 1;
    if *depth > MAX_DEPTH {
        return Err(ResultsError::TooDeep);
    }
    if is_named(start, "testcase") {
        open.push(OpenCase {
            depth: *depth,
            name: attribute(start, "name")?.unwrap_or_default(),
            classname: attribute(start, "classname")?,
            outcome: Outcome::Passed,
        });
        return Ok(());
    }
    if let Some(parent) = open.last_mut() {
        if parent.depth + 1 == *depth {
            note_child(&mut parent.outcome, start);
        }
    }
    Ok(())
}

fn close_element(
    depth: &mut usize,
    open: &mut Vec<OpenCase>,
    results: &mut Vec<TestResult>,
) -> Result<(), ResultsError> {
    if *depth == 0 {
        return Err(ResultsError::Malformed("unexpected end element".to_owned()));
    }
    if let Some(case) = open.pop_if(|case| case.depth == *depth) {
        push_result(case, results)?;
    }
    *depth -= 1;
    Ok(())
}

fn push_result(case: OpenCase, results: &mut Vec<TestResult>) -> Result<(), ResultsError> {
    if results.len() >= MAX_RESULTS {
        return Err(ResultsError::TooManyResults);
    }
    let path = match &case.classname {
        Some(class) => format!("{class}::{}", case.name),
        None => case.name.clone(),
    };
    results.push(TestResult {
        name: case.name,
        path,
        outcome: case.outcome,
    });
    Ok(())
}

fn note_child(outcome: &mut Outcome, start: &BytesStart<'_>) {
    if is_named(start, "failure") || is_named(start, "error") {
        *outcome = Outcome::Failed;
        return;
    }
    if is_named(start, "skipped") && *outcome != Outcome::Failed {
        *outcome = Outcome::Skipped;
    }
}

fn is_named(start: &BytesStart<'_>, name: &str) -> bool {
    start.local_name().as_ref() == name
}

fn attribute(start: &BytesStart<'_>, key: &str) -> Result<Option<String>, ResultsError> {
    match start.try_get_attribute(key) {
        Ok(Some(attr)) => {
            let value = attr
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|err| ResultsError::Malformed(err.to_string()))?;
            Ok(Some(value.into_owned()))
        }
        Ok(None) => Ok(None),
        Err(err) => Err(ResultsError::Malformed(err.to_string())),
    }
}

fn parse_libtest_line(line: &str) -> Option<TestResult> {
    let rest = line.strip_prefix("test ")?;
    let (path, status) = rest.split_once(" ... ")?;
    let outcome = match status {
        "ok" => Outcome::Passed,
        "FAILED" => Outcome::Failed,
        "ignored" => Outcome::Skipped,
        other if other.starts_with("ignored,") => Outcome::Skipped,
        _ => return None,
    };
    let name = match path.rsplit_once("::") {
        Some((_, name)) => name,
        None => path,
    };
    Some(TestResult {
        name: name.to_owned(),
        path: path.to_owned(),
        outcome,
    })
}

fn result_matches(result: &TestResult, linked_name: &str) -> bool {
    result.name == linked_name
        || has_space_boundary(&result.name, linked_name)
        || has_path_boundary(&result.path, linked_name)
}

/// `name` ends with `" " + linked_name`, or starts with `linked_name + " "`.
fn has_space_boundary(name: &str, linked_name: &str) -> bool {
    matches!(name.strip_suffix(linked_name), Some(rest) if rest.ends_with(' '))
        || matches!(name.strip_prefix(linked_name), Some(rest) if rest.starts_with(' '))
}

/// `path` ends with `"::" + linked_name`, or starts with `linked_name + "::"`.
fn has_path_boundary(path: &str, linked_name: &str) -> bool {
    matches!(path.strip_suffix(linked_name), Some(rest) if rest.ends_with("::"))
        || matches!(path.strip_prefix(linked_name), Some(rest) if rest.starts_with("::"))
}

fn outcome_rank(outcome: Outcome) -> u8 {
    match outcome {
        Outcome::Skipped => 0,
        Outcome::Passed => 1,
        Outcome::Failed => 2,
    }
}
