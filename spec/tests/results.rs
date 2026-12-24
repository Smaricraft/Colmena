//! C-61 to C-64: JUnit and libtest results, merging and the traffic light.

use std::path::PathBuf;

use colmena_spec::results::{
    light, merge, parse_junit, parse_libtest, Light, Outcome, ResultsError, TestResult,
};

fn fixture(name: &str) -> String {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("results");
    path.push(name);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

fn result(name: &str, path: &str, outcome: Outcome) -> TestResult {
    TestResult {
        name: name.to_owned(),
        path: path.to_owned(),
        outcome,
    }
}

fn assert_is_error(err: &ResultsError) {
    let as_error: &dyn std::error::Error = err;
    assert!(!as_error.to_string().is_empty());
}

/// C-61: `testcase` outcomes, `classname::name` paths, nested suites and a bare suite.
#[test]
fn c61_junit_outcomes() {
    let nested = parse_junit(&fixture("junit_outcomes.xml")).expect("nested suites");
    assert_eq!(
        nested,
        vec![
            result("c9001_passed", "pkg::mod::c9001_passed", Outcome::Passed),
            result("c9002_failed", "pkg::mod::c9002_failed", Outcome::Failed),
            result("c9003_error", "c9003_error", Outcome::Failed),
            result("c9004_skipped", "pkg::mod::c9004_skipped", Outcome::Skipped),
            result(
                "c9005_failed_over_skipped",
                "pkg::mod::c9005_failed_over_skipped",
                Outcome::Failed,
            ),
            result(
                "c9008_nested_failure_is_not_a_child",
                "pkg::mod::c9008_nested_failure_is_not_a_child",
                Outcome::Passed,
            ),
        ]
    );

    let bare = parse_junit(&fixture("junit_bare_suite.xml")).expect("bare testsuite");
    assert_eq!(
        bare,
        vec![
            result("c9006_bare", "bare::c9006_bare", Outcome::Passed),
            result("c9007_no_class", "c9007_no_class", Outcome::Passed),
            result("c9013_a&b", "pkg::c9013_a&b", Outcome::Passed),
        ]
    );

    assert_eq!(
        parse_junit("<testsuite></testsuite>").expect("empty suite"),
        Vec::<TestResult>::new()
    );
}

/// C-61: a billion-laughs document type is rejected and its entities are not expanded.
#[test]
fn c61_rejects_doctype() {
    let xml = fixture("junit_billion_laughs.xml");
    assert!(
        xml.len() < 10_000,
        "the billion-laughs fixture must stay small; expanding it would be the bug"
    );
    assert!(xml.contains("<!DOCTYPE"));
    assert!(xml.contains("&lol9;"));

    let err = parse_junit(&xml).expect_err("doctype");
    assert_eq!(err, ResultsError::DoctypeNotAllowed);
    assert_is_error(&err);
}

/// C-61: the characters `<!DOCTYPE` inside CDATA or a failure message are text.
#[test]
fn c61_doctype_text_in_cdata_ok() {
    let parsed = parse_junit(&fixture("junit_doctype_text.xml")).expect("doctype text");
    assert_eq!(
        parsed,
        vec![
            result("c9009_cdata", "pkg::c9009_cdata", Outcome::Failed),
            result("c9010_text", "pkg::c9010_text", Outcome::Failed),
        ]
    );
}

/// C-61: malformed XML, nesting deeper than 64, and more than 200,000 cases.
#[test]
fn c61_malformed_and_limits() {
    for xml in [
        "<",
        "<testsuite><testcase name=\"c9011\"></testsuite>",
        "<testsuite><testcase name=\"c9011\">",
        "<testcase name=\"&#xZZ;\"/>",
        "</testsuite>",
    ] {
        let err = parse_junit(xml).expect_err(xml);
        assert!(
            matches!(err, ResultsError::Malformed(_)),
            "{xml:?} -> {err:?}"
        );
        assert_is_error(&err);
    }

    let at_limit = nested_testcase(64);
    assert_eq!(
        parse_junit(&at_limit).expect("depth 64"),
        vec![result("c9012_deep", "c9012_deep", Outcome::Passed)]
    );
    let err = parse_junit(&nested_testcase(65)).expect_err("depth 65");
    assert_eq!(err, ResultsError::TooDeep);
    assert_is_error(&err);

    let err = parse_junit(&junit_with_cases(MAX_CASES + 1)).expect_err("too many");
    assert_eq!(err, ResultsError::TooManyResults);
    assert_is_error(&err);
    assert_eq!(
        parse_junit(&junit_with_cases(MAX_CASES))
            .expect("200000 cases")
            .len(),
        MAX_CASES
    );
}

const MAX_CASES: usize = 200_000;

fn nested_testcase(depth: usize) -> String {
    let wrappers = depth - 1;
    let mut xml = String::with_capacity(wrappers * 7 + 32);
    for _ in 0..wrappers {
        xml.push_str("<w>");
    }
    xml.push_str(r#"<testcase name="c9012_deep"/>"#);
    for _ in 0..wrappers {
        xml.push_str("</w>");
    }
    xml
}

fn junit_with_cases(count: usize) -> String {
    let case = r#"<testcase name="t"/>"#;
    let mut xml = String::with_capacity(case.len() * count + 24);
    xml.push_str("<testsuite>");
    xml.push_str(&case.repeat(count));
    xml.push_str("</testsuite>");
    xml
}

/// C-62: real `cargo test` lines for ok, FAILED and ignored, and nothing else.
#[test]
fn c62_libtest_lines() {
    let text = fixture("libtest_output.txt");
    assert!(
        text.lines().any(|line| line.starts_with("running ")),
        "fixture should be real cargo test output"
    );
    assert!(
        text.lines().any(|line| line.starts_with("test result:")),
        "summary lines must be present so the parser can ignore them"
    );
    assert!(text.contains("fixture failure"));

    let results = parse_libtest(&text);
    assert_eq!(
        results,
        vec![
            result("fails", "fails", Outcome::Failed),
            result("c9001_nested", "nested::c9001_nested", Outcome::Passed),
            result("passes", "passes", Outcome::Passed),
            result("skipped", "skipped", Outcome::Skipped),
            result(
                "skipped_with_reason",
                "skipped_with_reason",
                Outcome::Skipped,
            ),
        ]
    );
}

/// C-63: Failed wins over Passed, Passed wins over Skipped, and the list is sorted by path.
#[test]
fn c63_merge_precedence() {
    let skipped = result("from-skip", "same", Outcome::Skipped);
    let passed = result("from-pass", "same", Outcome::Passed);
    let failed = result("from-fail", "same", Outcome::Failed);

    assert_eq!(
        merge(&[vec![passed.clone()], vec![failed.clone()]])[0].outcome,
        Outcome::Failed
    );
    assert_eq!(
        merge(&[vec![failed.clone()], vec![passed.clone()]])[0].outcome,
        Outcome::Failed
    );
    assert_eq!(
        merge(&[vec![skipped.clone()], vec![passed.clone()]])[0].outcome,
        Outcome::Passed
    );
    assert_eq!(
        merge(&[vec![passed.clone()], vec![skipped.clone()]])[0].outcome,
        Outcome::Passed
    );
    assert_eq!(
        merge(&[vec![skipped.clone()], vec![failed.clone()]])[0].outcome,
        Outcome::Failed
    );

    let winner = merge(&[
        vec![skipped.clone()],
        vec![passed.clone()],
        vec![failed.clone()],
    ]);
    assert_eq!(winner.len(), 1);
    assert_eq!(winner[0].name, "from-fail");
    assert_eq!(winner[0].outcome, Outcome::Failed);

    let tied = merge(&[
        vec![result("first", "same", Outcome::Passed)],
        vec![result("second", "same", Outcome::Passed)],
    ]);
    assert_eq!(tied, vec![result("first", "same", Outcome::Passed)]);

    let merged = merge(&[
        vec![
            result("b", "b", Outcome::Passed),
            result("m", "m::a", Outcome::Failed),
        ],
        vec![
            result("a", "a", Outcome::Skipped),
            result("z", "z", Outcome::Passed),
        ],
    ]);
    assert_eq!(
        merged,
        vec![
            result("a", "a", Outcome::Skipped),
            result("b", "b", Outcome::Passed),
            result("m", "m::a", Outcome::Failed),
            result("z", "z", Outcome::Passed),
        ]
    );
    assert!(merge(&[]).is_empty());
}

fn assert_light(linked: &[&str], results: &[(&str, &str, Outcome)], expected: Light) {
    let linked: Vec<String> = linked.iter().map(|name| (*name).to_owned()).collect();
    let results: Vec<TestResult> = results
        .iter()
        .map(|(name, path, outcome)| result(name, path, *outcome))
        .collect();
    assert_eq!(light(&linked, &results), expected, "{linked:?}");
}

/// C-64: one case per light, and one case per matching rule.
#[test]
fn c64_light_table() {
    // Grey: nothing is linked, even when results exist.
    assert_light(
        &[],
        &[("c9020_alone", "c9020_alone", Outcome::Failed)],
        Light::Grey,
    );

    // Red beats a pass. The failed result is second so both outcomes are seen.
    assert_light(
        &["c9021_pass", "c9022_fail"],
        &[
            ("c9021_pass", "c9021_pass", Outcome::Passed),
            ("c9022_fail", "c9022_fail", Outcome::Failed),
        ],
        Light::Red,
    );

    // Green: a linked test passed and none failed.
    assert_light(
        &["c9023_ok"],
        &[("c9023_ok", "c9023_ok", Outcome::Passed)],
        Light::Green,
    );

    // Yellow: linked tests have no results.
    assert_light(&["c9024_missing"], &[], Light::Yellow);

    // Yellow: the only match is skipped. An unrelated failure does not count.
    assert_light(
        &["c9025_skip"],
        &[
            ("c9026_other", "c9026_other", Outcome::Failed),
            ("c9025_skip", "c9025_skip", Outcome::Skipped),
        ],
        Light::Yellow,
    );

    // Rule 1: result.name == n.
    assert_light(
        &["c9027_exact"],
        &[("c9027_exact", "unrelated-path", Outcome::Passed)],
        Light::Green,
    );

    // Rule 2: result.name ends with " " + n.
    assert_light(
        &["c9028_tail"],
        &[("prefix c9028_tail", "unrelated-path", Outcome::Passed)],
        Light::Green,
    );

    // Rule 2: result.name starts with n + " ".
    assert_light(
        &["c9029_head"],
        &[("c9029_head suffix", "unrelated-path", Outcome::Passed)],
        Light::Green,
    );

    // Rule 3: result.path ends with "::" + n.
    assert_light(
        &["c9030_path_tail"],
        &[("different", "suite::c9030_path_tail", Outcome::Passed)],
        Light::Green,
    );

    // Rule 4: a describe name matches JUnit cases whose path starts with n + "::".
    assert_light(
        &["c9031_describe"],
        &[(
            "shows version",
            "c9031_describe::shows version",
            Outcome::Failed,
        )],
        Light::Red,
    );

    // Near misses share a prefix or suffix but not the required boundary.
    assert_light(
        &["c9032_miss"],
        &[
            ("c9032_miss_extra", "c9032_miss_extra", Outcome::Passed),
            ("xc9032_miss", "pkg::xc9032_miss", Outcome::Passed),
            ("nope", "c9032_miss_extra::child", Outcome::Passed),
            ("nope", "c9032_miss", Outcome::Passed),
        ],
        Light::Yellow,
    );

    assert_ne!(
        light(
            &["c9023_ok".to_owned()],
            &[result("c9023_ok", "c9023_ok", Outcome::Passed)]
        ),
        Light::Manual
    );
}
