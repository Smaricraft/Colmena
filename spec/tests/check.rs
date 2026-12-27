//! C-65 and C-66: `colmena-spec check` exit codes and manual criteria.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use colmena_spec::reader::read_specs;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_colmena-spec"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("check")
        .join(name)
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("spec crate lives in the repository")
        .to_path_buf()
}

fn run_check(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .unwrap_or_else(|err| panic!("run colmena-spec: {err}"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn root_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// C-65: exit codes 0, 1 and 2 on fixture repositories and bad input.
#[test]
fn c65_check_exit_codes() {
    let green = fixture("green");
    let pass_txt = fixture("results").join("pass.txt");
    let pass_xml = fixture("results").join("pass.xml");
    let fail_txt = fixture("results").join("fail.txt");
    let malformed = fixture("results").join("malformed.xml");

    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&green),
        "--results",
        &root_arg(&pass_txt),
    ]);
    assert_eq!(code(&output), 0, "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.contains("C-9101 Green T1 c9101_ok"),
        "green libtest output: {text}"
    );

    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&green),
        "--results",
        &root_arg(&pass_xml),
    ]);
    assert_eq!(code(&output), 0, "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("C-9101 Green T1 c9101_ok"),
        "green JUnit output: {}",
        stdout(&output)
    );

    let yellow = fixture("yellow");
    let output = run_check(&["check", "--root", &root_arg(&yellow)]);
    assert_eq!(code(&output), 0, "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("C-9102 Yellow T1 c9102_pending"),
        "yellow output: {}",
        stdout(&output)
    );

    let missing = fixture("missing");
    let output = run_check(&["check", "--root", &root_arg(&missing)]);
    assert_eq!(code(&output), 1, "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("C-9103 Grey T1 -"),
        "missing-test output: {}",
        stdout(&output)
    );

    let red = fixture("red");
    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&red),
        "--results",
        &root_arg(&fail_txt),
    ]);
    assert_eq!(code(&output), 1, "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("C-9104 Red T1 c9104_fails"),
        "red output: {}",
        stdout(&output)
    );

    let problems = fixture("problems");
    let output = run_check(&["check", "--root", &root_arg(&problems)]);
    assert_eq!(code(&output), 1, "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.contains("problem: docs/specs/001-broken/spec.md: spec.md is missing"),
        "T1 problem printed through Display: {text}"
    );

    let output = run_check(&["check", "--root", &root_arg(&green), "--results"]);
    assert_eq!(code(&output), 2, "missing --results value");

    let output = run_check(&[]);
    assert_eq!(code(&output), 2, "missing command");

    let output = run_check(&["scan"]);
    assert_eq!(code(&output), 2, "unknown command");

    let missing_results = fixture("results").join("does-not-exist.txt");
    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&green),
        "--results",
        &root_arg(&missing_results),
    ]);
    assert_eq!(code(&output), 2, "stderr: {}", stderr(&output));
    assert!(
        stderr(&output).contains("results file is missing:"),
        "missing results message: {}",
        stderr(&output)
    );

    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&green),
        "--results",
        &root_arg(&malformed),
    ]);
    assert_eq!(code(&output), 2, "stderr: {}", stderr(&output));
    let err = stderr(&output);
    assert!(
        err.contains("malformed test results:"),
        "ResultsError printed through Display: {err}"
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let huge = dir.path().join("huge.txt");
    {
        let file = fs::File::create(&huge).expect("create huge results");
        file.set_len(32 * 1024 * 1024 + 1)
            .expect("set huge results length");
    }
    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&green),
        "--results",
        &root_arg(&huge),
    ]);
    assert_eq!(code(&output), 2, "stderr: {}", stderr(&output));
    assert!(
        stderr(&output).contains("larger than 32 MiB"),
        "oversized results message: {}",
        stderr(&output)
    );

    let order = fixture("order");
    let order_results = fixture("results").join("order.txt");
    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&order),
        "--results",
        &root_arg(&order_results),
    ]);
    assert_eq!(code(&output), 0, "stderr: {}", stderr(&output));
    let text = stdout(&output);
    let early = text.find("001 early").expect("feature 001 header");
    let later = text.find("002 later").expect("feature 002 header");
    assert!(early < later, "features sorted by id: {text}");
    let c9110 = text.find("C-9110 ").expect("C-9110");
    let c9112 = text.find("C-9112 ").expect("C-9112");
    assert!(
        c9110 < c9112,
        "criteria sorted by number, not file order: {text}"
    );

    let merged_fail = dir.path().join("later-fail.txt");
    fs::write(&merged_fail, "test c9101_ok ... FAILED\n").expect("write merge fixture");
    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&green),
        "--results",
        &root_arg(&pass_txt),
        "--results",
        &root_arg(&merged_fail),
    ]);
    assert_eq!(code(&output), 1, "Failed wins the merge");
    assert!(
        stdout(&output).contains("C-9101 Red T1 c9101_ok"),
        "merged red: {}",
        stdout(&output)
    );

    let this_repo = repo_root();
    let output = run_check(&["check", "--root", &root_arg(&this_repo)]);
    assert!(
        output.status.code().is_some(),
        "check on this repository must not panic"
    );
}

/// C-66: manual criteria print as Manual and never cause exit code 1.
#[test]
fn c66_manual_criteria() {
    let manual_path = repo_root().join("docs/specs/manual-criteria.md");
    let text = fs::read_to_string(&manual_path)
        .unwrap_or_else(|err| panic!("read {}: {err}", manual_path.display()));
    let entries: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("- C-"))
        .collect();
    assert_eq!(
        entries,
        vec![
            "- C-11: the CI workflow",
            "- C-12: the commands section",
            "- C-13: the dev guide",
        ]
    );

    let report = read_specs(&repo_root());
    for id in ["C-11", "C-12", "C-13"] {
        assert!(
            report
                .features
                .iter()
                .any(|feature| feature.criteria.iter().any(|criterion| criterion.id == id)),
            "{id} is defined in this repository"
        );
    }

    let this_repo = repo_root();
    let output = run_check(&["check", "--root", &root_arg(&this_repo)]);
    let text = stdout(&output);
    for id in ["C-11", "C-12", "C-13"] {
        let line = text
            .lines()
            .find(|line| line.starts_with(&format!("{id} ")))
            .unwrap_or_else(|| panic!("{id} missing from check output:\n{text}"));
        assert!(
            line.contains(" Manual "),
            "{id} must print as Manual, got {line}"
        );
    }

    let manual = fixture("manual");
    let output = run_check(&["check", "--root", &root_arg(&manual)]);
    assert_eq!(
        code(&output),
        0,
        "manual criteria with no test must not exit 1; stderr: {}",
        stderr(&output)
    );
    let text = stdout(&output);
    assert!(
        text.contains("C-9105 Manual T1 -"),
        "manual with no test: {text}"
    );
    assert!(
        text.contains("C-9106 Manual T1 c9106_fails"),
        "manual still lists linked tests: {text}"
    );

    let fail = fixture("results").join("manual-fail.txt");
    let output = run_check(&[
        "check",
        "--root",
        &root_arg(&manual),
        "--results",
        &root_arg(&fail),
    ]);
    assert_eq!(
        code(&output),
        0,
        "a failing test on a manual criterion must not exit 1; stderr: {}",
        stderr(&output)
    );
    assert!(
        stdout(&output).contains("C-9106 Manual T1 c9106_fails"),
        "manual fail output: {}",
        stdout(&output)
    );

    let dir = tempfile::tempdir().expect("temp dir");
    copy_dir(&manual, dir.path());
    let manuals = dir.path().join("docs/specs/manual-criteria.md");
    let mut file = fs::File::create(&manuals).expect("rewrite manuals");
    file.write_all(b"- C-9106: still manual\n")
        .expect("write manuals");
    drop(file);
    let output = run_check(&["check", "--root", &root_arg(dir.path())]);
    assert_eq!(
        code(&output),
        1,
        "C-9105 is no longer manual and has no test; stderr: {}",
        stderr(&output)
    );
    assert!(
        stdout(&output).contains("C-9105 Grey T1 -"),
        "unlisted criterion is no longer Manual: {}",
        stdout(&output)
    );
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create dest");
    for entry in fs::read_dir(from).expect("read fixture") {
        let entry = entry.expect("dir entry");
        let dest = to.join(entry.file_name());
        let file_type = entry.file_type().expect("file type");
        if file_type.is_dir() {
            copy_dir(&entry.path(), &dest);
        } else if file_type.is_file() {
            fs::copy(entry.path(), dest).expect("copy file");
        }
    }
}
