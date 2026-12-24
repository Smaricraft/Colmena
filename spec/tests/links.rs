//! C-57 to C-60: test scanner and criterion linker.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use colmena_spec::links::{link, scan_tests, SkipReason, TestKind, TestRef};

fn fixture(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/links")
        .join(relative)
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the spec crate lives in the repository")
        .to_path_buf()
}

fn line_of(path: &Path, needle: &str) -> usize {
    let text =
        fs::read_to_string(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    text.lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("`{needle}` not found in {}", path.display()))
        + 1
}

fn ids(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn test_ref(name: &str, file: &str, line: usize, criteria: &[&str]) -> TestRef {
    TestRef {
        name: name.to_string(),
        file: file.to_string(),
        line,
        kind: TestKind::Rust,
        ignored: false,
        criteria: ids(criteria),
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before the unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "colmena-spec-links-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap_or_else(|err| panic!("create {}: {err}", path.display()));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_rust_test(dir: &Path, file: &str, name: &str) {
    fs::create_dir_all(dir).unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
    let path = dir.join(file);
    fs::write(&path, format!("#[test]\nfn {name}() {{}}\n"))
        .unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
}

fn symlink_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(target, link)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, link);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "symlinks are not supported on this platform",
        ))
    }
}

fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, link)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, link);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "symlinks are not supported on this platform",
        ))
    }
}

fn give_up_on_symlink(err: &std::io::Error) -> bool {
    if cfg!(windows) {
        eprintln!("skipping symlink checks: {err}");
        true
    } else {
        false
    }
}

#[test]
fn c57_rust_tests() {
    let root = fixture("rust");
    let source = root.join("rust_tests.rs");
    let report = scan_tests(&root);
    assert!(
        report.skipped.is_empty(),
        "fixture files are readable: {:?}",
        report.skipped
    );

    let expected = [
        ("with_doc_comment", false),
        ("doc_between_attribute_and_fn", false),
        ("ignored_test", true),
        ("ignored_with_reason", true),
        ("tokio_multi_thread", false),
        ("tokio_multiline", false),
        ("async_test", false),
        ("public_test", false),
        ("crate_test", false),
        ("crate_async_test", false),
        ("same_line_test", false),
        ("same_line_ignored", true),
        ("inside_mod_tests", false),
    ];
    let names: Vec<&str> = report.tests.iter().map(|test| test.name.as_str()).collect();
    let expected_names: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, expected_names);

    for test in &report.tests {
        let ignored = expected
            .iter()
            .find(|(name, _)| *name == test.name)
            .map(|(_, ignored)| *ignored)
            .expect("name is in the expected list");
        assert_eq!(test.file, "rust_tests.rs", "{}", test.name);
        assert_eq!(test.kind, TestKind::Rust, "{}", test.name);
        assert_eq!(test.kind.to_string(), "rust");
        assert_eq!(test.ignored, ignored, "{}", test.name);
        assert_eq!(
            test.line,
            line_of(&source, &format!("fn {}", test.name)),
            "{}",
            test.name
        );
        assert!(
            test.criteria.is_empty(),
            "{} picked up criteria {:?}",
            test.name,
            test.criteria
        );
        assert!(!test.file.contains('\\'), "{}", test.file);
    }

    let absent = [
        "normal_function",
        "cfg_only_not_a_test",
        "commented_attribute_not_a_test",
        "helper_inside_mod",
        "NOT_A_FUNCTION",
    ];
    for name in absent {
        assert!(!names.contains(&name), "{name} was scanned as a test");
    }

    let temp = TempDir::new("c57-skip");
    write_rust_test(temp.path(), "kept.rs", "kept_outside");
    write_rust_test(&temp.path().join("nested"), "also.rs", "nested_kept");
    for (dir, name) in [
        (".git", "hidden_git"),
        ("target", "hidden_target"),
        ("node_modules", "hidden_node_modules"),
        ("dist", "hidden_dist"),
        ("generated", "hidden_generated"),
        ("fixtures", "hidden_fixtures"),
    ] {
        write_rust_test(&temp.path().join(dir), "hidden.rs", name);
    }
    let skipped = scan_tests(temp.path());
    let skipped_names: Vec<&str> = skipped
        .tests
        .iter()
        .map(|test| test.name.as_str())
        .collect();
    assert_eq!(skipped_names, ["kept_outside", "nested_kept"]);

    let as_root = temp.path().join("as_root").join("fixtures");
    write_rust_test(&as_root, "seen.rs", "scanned_when_root_is_fixtures");
    write_rust_test(
        &as_root.join("fixtures"),
        "hidden.rs",
        "hidden_nested_fixtures",
    );
    let rooted = scan_tests(&as_root);
    let rooted_names: Vec<&str> = rooted.tests.iter().map(|test| test.name.as_str()).collect();
    assert_eq!(rooted_names, ["scanned_when_root_is_fixtures"]);
}

#[test]
fn c58_ts_tests() {
    let root = fixture("ts");
    let report = scan_tests(&root);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);

    let expected = [
        ("e2e/flow.mjs", "under e2e directory", true),
        ("quotes.test.ts", "double quotes", false),
        ("quotes.test.ts", "single quotes", false),
        ("quotes.test.ts", "template quotes", false),
        ("quotes.test.ts", "skipped case", true),
        ("quotes.test.ts", "focused case", false),
        ("quotes.test.ts", "skipped describe", true),
        ("sample.spec.ts", "spec suffix", false),
        ("tests/plain.js", "under tests directory", false),
        ("widget.test.tsx", "tsx case", false),
    ];
    let got: Vec<(&str, &str, bool)> = report
        .tests
        .iter()
        .map(|test| (test.file.as_str(), test.name.as_str(), test.ignored))
        .collect();
    assert_eq!(got, expected);

    for test in &report.tests {
        assert_eq!(test.kind, TestKind::Ts, "{}", test.name);
        assert_eq!(test.kind.to_string(), "typescript");
        assert_eq!(
            test.line,
            line_of(&root.join(&test.file), &test.name),
            "{} in {}",
            test.name,
            test.file
        );
        assert!(!test.file.contains('\\'), "{}", test.file);
    }

    let absent = [
        "from each",
        "from multiline each",
        "invisible test",
        "also invisible",
        "not collected because of the folder",
    ];
    for name in absent {
        assert!(
            report.tests.iter().all(|test| test.name != name),
            "{name} was scanned"
        );
    }
    assert!(
        report.tests.iter().all(|test| !test.name.contains("${")),
        "a template substitution was scanned: {report:?}"
    );
}

#[test]
fn c58_ts_quote_ends_at_newline() {
    let root = fixture("newline");
    let source = root.join("quote.test.tsx");
    let report = scan_tests(&root);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);

    let names: Vec<&str> = report.tests.iter().map(|test| test.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "c9401_after_jsx_apostrophe",
            "c9402_after_regex_apostrophe",
            "c9403_after_block_comment_apostrophe",
        ]
    );

    for test in &report.tests {
        assert_eq!(test.file, "quote.test.tsx", "{}", test.name);
        assert_eq!(test.kind, TestKind::Ts, "{}", test.name);
        assert!(!test.ignored, "{}", test.name);
        assert!(!test.file.contains('\\'), "{}", test.file);
    }

    assert_eq!(
        report.tests[0].line,
        line_of(&source, "c9401_after_jsx_apostrophe")
    );
    assert_eq!(
        report.tests[1].line,
        line_of(&source, "c9402_after_regex_apostrophe")
    );
    assert_eq!(
        report.tests[2].line,
        line_of(&source, "c9403_after_block_comment_apostrophe")
    );
    assert_eq!(report.tests[0].criteria, ids(&["C-9401"]));
    assert_eq!(report.tests[1].criteria, ids(&["C-9402"]));
    assert_eq!(report.tests[2].criteria, ids(&["C-9403"]));
}

#[test]
fn c59_ids_from_names_and_comments() {
    // Ids are collected in source order: comment lines from top to bottom,
    // then the test name from left to right. The first copy of an id is kept.
    let report = scan_tests(&fixture("ids"));
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);

    let expected = [
        (
            "ids.rs",
            "c9105_from_the_name",
            vec!["C-9100", "C-9101", "C-9102", "C-9103", "C-9104", "C-9105"],
        ),
        ("ids.rs", "c9201_after_comment", vec!["C-9200", "C-9201"]),
        ("ids.rs", "c9106_and_c9107_twice", vec!["C-9106", "C-9107"]),
        ("ids.rs", "plain_name", vec![]),
        (
            "ids.test.ts",
            "c9302_name mentions C-9303",
            vec!["C-9300", "C-9301", "C-9302", "C-9303"],
        ),
        ("ids.test.ts", "c9304_only_name", vec!["C-9304"]),
        (
            "ids.test.ts",
            "no prefix but C-9305",
            vec!["C-9306", "C-9305"],
        ),
        ("ids.test.ts", "myc9307_not_an_id", vec![]),
        ("ids.test.ts", "wraps c9308_inside", vec!["C-9308"]),
        ("ids.test.ts", "c9309 smoke", vec!["C-9309"]),
        ("ids.test.ts", "c9311_smoke shows version", vec!["C-9311"]),
        (
            "ids.test.ts",
            "c9312_and_c9313_both",
            vec!["C-9312", "C-9313"],
        ),
        (
            "ids.test.ts",
            "prefix C-9314 and c9315_later",
            vec!["C-9314", "C-9315"],
        ),
        ("ids.test.ts", "c12345_too_long", vec![]),
        ("ids.test.ts", "see C-12345 now", vec![]),
        ("ids.test.ts", "C-9310 four is C-9310", vec!["C-9310"]),
    ];

    assert_eq!(report.tests.len(), expected.len(), "{report:?}");
    for (test, (file, name, criteria)) in report.tests.iter().zip(expected) {
        assert_eq!(test.file, file);
        assert_eq!(test.name, name);
        assert_eq!(test.criteria, ids(&criteria), "{name}");
    }

    let temp = TempDir::new("c59-examples");
    let path = temp.path().join("examples.test.ts");
    fs::write(
        &path,
        "\
it(\"c07_cannot_book_taken_slot\", () => {});\n\
it(\"c10_smoke shows version\", () => {});\n\
it(\"c007_three\", () => {});\n\
it(\"c12_two\", () => {});\n\
it(\"c9_too_short\", () => {});\n\
it(\"abc07_no\", () => {});\n",
    )
    .unwrap();
    let examples = scan_tests(temp.path());
    let example_ids: Vec<(&str, Vec<&str>)> = examples
        .tests
        .iter()
        .map(|test| {
            (
                test.name.as_str(),
                test.criteria.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        example_ids,
        vec![
            ("c07_cannot_book_taken_slot", vec!["C-07"]),
            ("c10_smoke shows version", vec!["C-10"]),
            ("c007_three", vec!["C-007"]),
            ("c12_two", vec!["C-12"]),
            ("c9_too_short", vec![]),
            ("abc07_no", vec![]),
        ]
    );
}

#[test]
fn c60_link_report() {
    let tests = vec![
        test_ref("c9001_one", "a.rs", 10, &["C-9001", "C-9002"]),
        test_ref("c9002_two", "a.rs", 20, &["C-9002"]),
        test_ref("mentions_unknown", "b.rs", 1, &["C-9001", "C-9998"]),
        test_ref("only_unknown", "b.rs", 2, &["C-9997", "C-9998"]),
    ];
    let report = link(&ids(&["C-9001", "C-9003", "C-9002"]), &tests);

    assert_eq!(
        report
            .by_criterion
            .iter()
            .map(|(id, matched)| (id.as_str(), matched.len()))
            .collect::<Vec<_>>(),
        [("C-9001", 2), ("C-9003", 0), ("C-9002", 2)]
    );
    assert_eq!(
        report.by_criterion[0]
            .1
            .iter()
            .map(|test| test.name.as_str())
            .collect::<Vec<_>>(),
        ["c9001_one", "mentions_unknown"]
    );
    assert_eq!(
        report.by_criterion[2]
            .1
            .iter()
            .map(|test| test.name.as_str())
            .collect::<Vec<_>>(),
        ["c9001_one", "c9002_two"]
    );
    assert_eq!(report.by_criterion[0].1[0], tests[0]);
    assert_eq!(report.missing, ids(&["C-9003"]));

    assert_eq!(report.unknown.len(), 3);
    assert_eq!(report.unknown[0].test.name, "mentions_unknown");
    assert_eq!(report.unknown[0].id, "C-9998");
    assert_eq!(report.unknown[0].test, tests[2]);
    assert_eq!(report.unknown[1].test.name, "only_unknown");
    assert_eq!(report.unknown[1].id, "C-9997");
    assert_eq!(report.unknown[2].id, "C-9998");
    assert!(
        report.unknown[0].to_string().contains("C-9998"),
        "{}",
        report.unknown[0]
    );
}

#[test]
fn c60_finds_this_repo_tests() {
    let root = repo_root();
    let report = scan_tests(&root);

    let c04 = only_named(&report.tests, "c04_generated_ts_is_up_to_date");
    assert_eq!(c04.kind, TestKind::Rust);
    assert_eq!(c04.file, "contracts/tests/generated_ts.rs");
    assert_eq!(c04.criteria, ids(&["C-04", "C-18"]));
    assert!(!c04.ignored);
    assert_eq!(
        c04.line,
        line_of(
            &root.join("contracts/tests/generated_ts.rs"),
            "fn c04_generated_ts_is_up_to_date"
        )
    );

    let c08 = only_named(&report.tests, "c08_capabilities_minimal");
    assert_eq!(c08.kind, TestKind::Rust);
    assert_eq!(c08.file, "apps/desktop/src-tauri/src/lib.rs");
    assert_eq!(c08.criteria, ids(&["C-08"]));
    assert!(!c08.ignored);
    assert_eq!(
        c08.line,
        line_of(
            &root.join("apps/desktop/src-tauri/src/lib.rs"),
            "fn c08_capabilities_minimal"
        )
    );

    let c10 = only_named(&report.tests, "c10_smoke");
    assert_eq!(c10.kind, TestKind::Ts);
    assert_eq!(c10.file, "tests/e2e/test/specs/c10_smoke.spec.ts");
    assert_eq!(c10.criteria, ids(&["C-10"]));
    assert!(!c10.ignored);
    assert_eq!(
        c10.line,
        line_of(
            &root.join("tests/e2e/test/specs/c10_smoke.spec.ts"),
            "describe(\"c10_smoke\""
        )
    );

    for test in [&c04, &c08, &c10] {
        assert!(!test.file.contains('\\'), "{}", test.file);
    }
}

fn only_named<'a>(tests: &'a [TestRef], name: &str) -> &'a TestRef {
    let mut matches = tests.iter().filter(|test| test.name == name);
    let found = matches
        .next()
        .unwrap_or_else(|| panic!("missing test {name}"));
    assert!(matches.next().is_none(), "duplicate test {name}");
    found
}

#[test]
fn skips_large_and_non_utf8_files() {
    let temp = TempDir::new("limits");
    let max = 1024 * 1024;

    let mut exact = vec![b'\n'; max];
    let exact_header = b"#[test]\nfn exact_size_limit() {}\n";
    exact[..exact_header.len()].copy_from_slice(exact_header);
    fs::write(temp.path().join("exact.rs"), &exact).unwrap();

    let mut big = vec![b'\n'; max + 1];
    let big_header = b"#[test]\nfn over_size_limit() {}\n";
    big[..big_header.len()].copy_from_slice(big_header);
    fs::write(temp.path().join("big.rs"), &big).unwrap();

    fs::write(temp.path().join("bad.rs"), [0xFF, 0xFE, b'\n']).unwrap();
    fs::write(temp.path().join("weird.rs"), b"#[\nfn \n\"unterminated\n").unwrap();
    fs::write(
        temp.path().join("weird.test.ts"),
        b"it(`unterminated\nit(\"still here\", () => {});\n",
    )
    .unwrap();

    let report = scan_tests(temp.path());
    let names: Vec<&str> = report.tests.iter().map(|test| test.name.as_str()).collect();
    assert!(names.contains(&"exact_size_limit"), "{names:?}");
    assert!(!names.contains(&"over_size_limit"), "{names:?}");

    let big_skip = report
        .skipped
        .iter()
        .find(|skipped| skipped.file == "big.rs")
        .expect("big.rs is skipped");
    assert_eq!(big_skip.reason, SkipReason::FileTooLarge);
    assert_eq!(big_skip.reason.to_string(), "file is larger than 1 MiB");
    assert_eq!(big_skip.to_string(), "big.rs: file is larger than 1 MiB");

    let bad_skip = report
        .skipped
        .iter()
        .find(|skipped| skipped.file == "bad.rs")
        .expect("bad.rs is skipped");
    assert_eq!(bad_skip.reason, SkipReason::NotUtf8);
    assert_eq!(bad_skip.reason.to_string(), "file is not valid UTF-8");
    assert_eq!(bad_skip.to_string(), "bad.rs: file is not valid UTF-8");
}

#[test]
fn does_not_follow_symlinks() {
    let temp = TempDir::new("symlink");
    let real = temp.path().join("real");
    fs::create_dir(&real).unwrap();
    fs::write(real.join("found.rs"), "#[test]\nfn from_real_dir() {}\n").unwrap();
    let link = temp.path().join("linked_dir");
    if let Err(err) = symlink_dir(&real, &link) {
        if give_up_on_symlink(&err) {
            return;
        }
        panic!("create directory symlink: {err}");
    }

    let real_file = temp.path().join("found.rs");
    fs::write(&real_file, "#[test]\nfn from_real_file() {}\n").unwrap();
    let file_link = temp.path().join("linked.rs");
    if let Err(err) = symlink_file(&real_file, &file_link) {
        if give_up_on_symlink(&err) {
            return;
        }
        panic!("create file symlink: {err}");
    }

    let report = scan_tests(temp.path());
    let files: Vec<&str> = report.tests.iter().map(|test| test.file.as_str()).collect();
    assert!(files.contains(&"real/found.rs"), "{files:?}");
    assert!(files.contains(&"found.rs"), "{files:?}");
    assert!(
        files.iter().all(|file| !file.contains("linked")),
        "{files:?}"
    );
    assert_eq!(
        report
            .tests
            .iter()
            .filter(|test| test.name == "from_real_dir")
            .count(),
        1
    );
}

#[test]
fn stops_at_depth_32() {
    // The directory 32 levels below the root is read. The next level is not.
    let temp = TempDir::new("depth");
    let at_limit = deep_dir(temp.path(), 32);
    fs::write(
        at_limit.join("seen.rs"),
        "#[test]\nfn reaches_depth_32() {}\n",
    )
    .unwrap();
    let past_limit = deep_dir(temp.path(), 33);
    fs::write(
        past_limit.join("hidden.rs"),
        "#[test]\nfn past_depth_32() {}\n",
    )
    .unwrap();

    let report = scan_tests(temp.path());
    let names: Vec<&str> = report.tests.iter().map(|test| test.name.as_str()).collect();
    assert!(names.contains(&"reaches_depth_32"), "{names:?}");
    assert!(!names.contains(&"past_depth_32"), "{names:?}");
}

fn deep_dir(root: &Path, levels: usize) -> PathBuf {
    let mut dir = root.to_path_buf();
    for index in 0..levels {
        dir.push(format!("d{index}"));
    }
    fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
    dir
}
