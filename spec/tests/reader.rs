//! Integration tests for the Spec Kit reader (feature 011, T1, C-53 to C-56).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use colmena_spec::reader::{
    read_specs, Criterion, Feature, Problem, ProblemKind, ReadReport, TaskRow,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// C-53: feature folders, titles and status.
#[test]
fn c53_reads_feature_header() {
    let report = read_specs(&fixture("header"));
    let ids: Vec<&str> = report
        .features
        .iter()
        .map(|feature| feature.id.as_str())
        .collect();
    assert_eq!(ids, vec!["001", "002", "003", "004", "005", "006", "007"]);

    let alpha = feature(&report, "001");
    assert_eq!(alpha.slug, "alpha");
    assert_eq!(alpha.title, "Alpha title");
    assert_eq!(alpha.status.as_deref(), Some("Ready to read"));
    assert_eq!(criterion_ids(alpha), vec!["C-9601"]);

    let missing = feature(&report, "002");
    assert_eq!(missing.slug, "beta");
    assert_eq!(missing.title, "");
    assert_eq!(missing.status, None);
    assert!(missing.criteria.is_empty());
    assert!(missing.tasks.is_empty());

    let gamma = feature(&report, "003");
    assert_eq!(gamma.slug, "gamma");
    assert_eq!(gamma.title, "Gamma");
    assert_eq!(gamma.status, None);

    let delta = feature(&report, "004");
    assert_eq!(delta.title, "Delta");
    assert_eq!(delta.status.as_deref(), Some("First nested status item"));

    let plain = feature(&report, "005");
    assert_eq!(plain.slug, "plain");
    assert_eq!(plain.title, "Plain title");
    assert_eq!(plain.status.as_deref(), Some("Set"));

    let empty = feature(&report, "006");
    assert_eq!(empty.title, "");
    assert_eq!(empty.status, None);
    assert!(empty.criteria.is_empty());

    let mismatch = feature(&report, "007");
    assert_eq!(mismatch.title, "Feature 999: Wrong number");
    assert_eq!(mismatch.status.as_deref(), Some("Mismatch"));

    let ignored = ["C-9608", "C-9612", "C-9600", "C-9701", "C-9704", "C-9706"];
    for id in ignored {
        assert!(
            report
                .features
                .iter()
                .all(|feature| criterion_ids(feature).iter().all(|found| *found != id)),
            "{id} came from a folder that is not a feature"
        );
    }

    assert_eq!(
        report.problems,
        vec![Problem {
            file: "docs/specs/002-beta/spec.md".to_string(),
            line: 0,
            kind: ProblemKind::MissingSpec,
        }]
    );
    assert!(
        report.problems[0]
            .to_string()
            .contains("spec.md is missing"),
        "{}",
        report.problems[0]
    );
}

/// C-53: a file of exactly 1 MiB is read; a larger file or non-UTF-8 file is reported and not parsed.
#[test]
fn c53_file_limits() {
    let empty = TempRoot::new("empty");
    let empty_report = read_specs(empty.path());
    assert!(empty_report.features.is_empty());
    assert!(empty_report.problems.is_empty());

    let root = TempRoot::new("limits");
    let max = 1024 * 1024;
    write_sized(
        &root.path().join("docs/specs/001-exact/spec.md"),
        "# Feature 001: Exact\n\n- **Status:** Exact\n\n- **C-9101:** inside the limit\n",
        max,
    );
    write_sized(
        &root.path().join("docs/specs/002-big/spec.md"),
        "# Feature 002: Big\n\n- **C-9102:** must not be read\n",
        max + 1,
    );
    write_bytes(
        &root.path().join("docs/specs/003-badenc/spec.md"),
        b"# Feature 003: Bad\n\xff\xfe",
    );
    write_file(
        &root.path().join("docs/specs/004-badtasks/spec.md"),
        "# Feature 004: Bad tasks\n\n- **C-9104:** kept\n",
    );
    write_bytes(
        &root.path().join("docs/specs/004-badtasks/tasks.md"),
        b"| Task | Criteria |\n| --- | --- |\n| T1. Hidden | C-9104 |\xff",
    );
    write_file(
        &root.path().join("docs/specs/005-bigtasks/spec.md"),
        "# Feature 005: Big tasks\n\n- **C-9105:** kept\n",
    );
    write_sized(
        &root.path().join("docs/specs/005-bigtasks/tasks.md"),
        "| Task | Criteria |\n| --- | --- |\n| T1. Hidden | C-9105 |\n",
        max + 1,
    );

    let report = read_specs(root.path());
    assert_eq!(
        report
            .features
            .iter()
            .map(|feature| feature.id.as_str())
            .collect::<Vec<_>>(),
        vec!["001", "002", "003", "004", "005"]
    );
    assert_eq!(feature(&report, "001").title, "Exact");
    assert_eq!(feature(&report, "001").status.as_deref(), Some("Exact"));
    assert_eq!(criterion_ids(feature(&report, "001")), vec!["C-9101"]);
    assert!(criterion_ids(feature(&report, "002")).is_empty());
    assert!(criterion_ids(feature(&report, "003")).is_empty());
    assert_eq!(criterion_ids(feature(&report, "004")), vec!["C-9104"]);
    assert!(feature(&report, "004").tasks.is_empty());
    assert_eq!(feature(&report, "004").criteria[0].task, None);
    assert_eq!(criterion_ids(feature(&report, "005")), vec!["C-9105"]);
    assert!(feature(&report, "005").tasks.is_empty());
    assert!(report.features.iter().all(|feature| {
        feature
            .criteria
            .iter()
            .all(|criterion| criterion.id != "C-9102")
    }));

    assert_eq!(
        report.problems,
        vec![
            Problem {
                file: "docs/specs/002-big/spec.md".to_string(),
                line: 0,
                kind: ProblemKind::FileTooLarge,
            },
            Problem {
                file: "docs/specs/003-badenc/spec.md".to_string(),
                line: 0,
                kind: ProblemKind::NotUtf8,
            },
            Problem {
                file: "docs/specs/004-badtasks/tasks.md".to_string(),
                line: 0,
                kind: ProblemKind::NotUtf8,
            },
            Problem {
                file: "docs/specs/005-bigtasks/tasks.md".to_string(),
                line: 0,
                kind: ProblemKind::FileTooLarge,
            },
        ]
    );
    for problem in &report.problems {
        assert!(!problem.file.contains('\\'), "{}", problem.file);
        assert!(problem.file.contains('/'), "{}", problem.file);
    }
}

/// C-53: directory and file symlinks under `docs/specs` are not followed.
#[test]
fn c53_does_not_follow_symlinks() {
    let real = TempRoot::new("symlink-real");
    let via_docs = TempRoot::new("symlink-docs");
    let via_specs = TempRoot::new("symlink-specs");

    write_file(
        &real.path().join("docs/specs/001-real/spec.md"),
        "# Feature 001: Real\n\n- **Status:** Real\n\n- **C-9201:** only the real folder\n",
    );
    write_file(
        &real.path().join("docs/specs/004-task/spec.md"),
        "# Feature 004: Task link\n\n- **C-9204:** should stay unassigned\n",
    );
    write_file(
        &real.path().join("side-tasks.md"),
        "| Task (issue) | Criteria |\n| --- | --- |\n| T7 (#1). From the link target | C-9204 |\n",
    );
    fs::create_dir_all(real.path().join("docs/specs/003-file")).unwrap();

    if !try_symlink(
        real.path().join("docs/specs/001-real").as_path(),
        &real.path().join("docs/specs/002-link"),
        true,
    ) || !try_symlink(
        real.path().join("docs/specs/001-real/spec.md").as_path(),
        &real.path().join("docs/specs/003-file/spec.md"),
        false,
    ) || !try_symlink(
        real.path().join("side-tasks.md").as_path(),
        &real.path().join("docs/specs/004-task/tasks.md"),
        false,
    ) {
        return;
    }

    let report = read_specs(real.path());
    assert_eq!(
        report
            .features
            .iter()
            .map(|feature| feature.id.as_str())
            .collect::<Vec<_>>(),
        vec!["001", "003", "004"]
    );
    assert_eq!(criterion_ids(feature(&report, "001")), vec!["C-9201"]);
    assert!(feature(&report, "003").criteria.is_empty());
    assert_eq!(criterion_ids(feature(&report, "004")), vec!["C-9204"]);
    assert_eq!(feature(&report, "004").criteria[0].task, None);
    assert!(feature(&report, "004").tasks.is_empty());
    assert_eq!(
        report.problems,
        vec![Problem {
            file: "docs/specs/003-file/spec.md".to_string(),
            line: 0,
            kind: ProblemKind::MissingSpec,
        }]
    );

    fs::create_dir_all(via_docs.path()).unwrap();
    if !try_symlink(
        real.path().join("docs").as_path(),
        &via_docs.path().join("docs"),
        true,
    ) {
        return;
    }
    let linked_docs = read_specs(via_docs.path());
    assert!(linked_docs.features.is_empty(), "{linked_docs:?}");
    assert!(linked_docs.problems.is_empty(), "{linked_docs:?}");

    fs::create_dir_all(via_specs.path().join("docs")).unwrap();
    if !try_symlink(
        real.path().join("docs/specs").as_path(),
        &via_specs.path().join("docs/specs"),
        true,
    ) {
        return;
    }
    let linked_specs = read_specs(via_specs.path());
    assert!(linked_specs.features.is_empty(), "{linked_specs:?}");
    assert!(linked_specs.problems.is_empty(), "{linked_specs:?}");
}

/// C-54: plain, titled and indented criterion definitions.
#[test]
fn c54_criterion_forms() {
    let report = read_specs(&fixture("forms"));
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let forms = feature(&report, "001");
    assert_eq!(forms.title, "Forms");
    assert_eq!(
        criterion_ids(forms),
        vec!["C-9401", "C-9402", "C-9403", "C-9404", "C-9405", "C-9406", "C-9407", "C-9408"]
    );

    let plain = criterion(forms, "C-9401");
    assert_eq!(plain.number, 9401);
    assert_eq!(plain.title, None);
    assert_eq!(plain.text, "plain **kept** and `code`.");
    assert_eq!(plain.feature, "001");
    assert_eq!(plain.line, 5);
    assert_eq!(plain.task, None);

    let indented = criterion(forms, "C-9402");
    assert_eq!(indented.title.as_deref(), Some("Indented title"));
    assert_eq!(indented.text, "indented rest");
    assert_eq!(indented.line, 7);

    let star = criterion(forms, "C-9403");
    assert_eq!(star.title, None);
    assert_eq!(star.text, "star text");
    assert_eq!(star.line, 8);

    let plus = criterion(forms, "C-9404");
    assert_eq!(plus.title.as_deref(), Some("Plus title"));
    assert_eq!(plus.text, "plus text");

    let ordered = criterion(forms, "C-9405");
    assert_eq!(ordered.text, "ordered text");
    assert_eq!(ordered.line, 10);

    let tabbed = criterion(forms, "C-9406");
    assert_eq!(tabbed.text, "tab text");
    assert_eq!(tabbed.line, 11);

    let dotted = criterion(forms, "C-9407");
    assert_eq!(dotted.title.as_deref(), Some("End"));
    assert_eq!(dotted.text, "");

    let version = criterion(forms, "C-9408");
    assert_eq!(version.number, 9408);
    assert_eq!(version.title.as_deref(), Some("v1.2"));
    assert_eq!(version.text, "version text");
}

/// C-54: prose, tables and fenced code are not definitions.
#[test]
fn c54_prose_tables_and_code_ignored() {
    let report = read_specs(&fixture("ignored"));
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let real = feature(&report, "001");
    assert_eq!(real.title, "Real");
    assert_eq!(criterion_ids(real), vec!["C-9501", "C-9511"]);
    assert_eq!(criterion(real, "C-9501").text, "real one");
    assert_eq!(criterion(real, "C-9511").text, "the real second criterion");
}

/// C-54: a bad id or a duplicate is reported and reading continues.
#[test]
fn c54_problems_reported() {
    let report = read_specs(&fixture("problems"));
    assert_eq!(
        report
            .features
            .iter()
            .map(|feature| feature.id.as_str())
            .collect::<Vec<_>>(),
        vec!["001", "002"]
    );
    assert_eq!(criterion_ids(feature(&report, "001")), vec!["C-9301"]);
    let original = criterion(feature(&report, "001"), "C-9301");
    assert_eq!(original.line, 3);
    assert_eq!(original.text, "original");
    assert_eq!(original.number, 9301);

    let second = feature(&report, "002");
    assert_eq!(criterion_ids(second), vec!["C-9302"]);
    let titled = criterion(second, "C-9302");
    assert_eq!(titled.title.as_deref(), Some("Second title"));
    assert_eq!(titled.text, "more");
    assert_eq!(titled.feature, "002");

    assert_eq!(
        report.problems,
        vec![
            Problem {
                file: "docs/specs/001-first/spec.md".to_string(),
                line: 4,
                kind: ProblemKind::BadCriterionId("C-9".to_string()),
            },
            Problem {
                file: "docs/specs/001-first/spec.md".to_string(),
                line: 5,
                kind: ProblemKind::BadCriterionId("C-93000".to_string()),
            },
            Problem {
                file: "docs/specs/001-first/spec.md".to_string(),
                line: 6,
                kind: ProblemKind::DuplicateCriterion {
                    id: "C-9301".to_string(),
                    first: "001".to_string(),
                },
            },
            Problem {
                file: "docs/specs/002-second/spec.md".to_string(),
                line: 3,
                kind: ProblemKind::DuplicateCriterion {
                    id: "C-9301".to_string(),
                    first: "001".to_string(),
                },
            },
        ]
    );
    let rendered = report.problems[2].to_string();
    assert!(
        rendered.contains("duplicate criterion C-9301") && rendered.contains("feature 001"),
        "{rendered}"
    );
    assert!(report.problems[0]
        .to_string()
        .contains("bad criterion id C-9"));
}

/// C-55: task cells, issue numbers, backticks and a missing column.
#[test]
fn c55_task_rows() {
    let report = read_specs(&fixture("tasks"));
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(
        report
            .features
            .iter()
            .map(|feature| feature.id.as_str())
            .collect::<Vec<_>>(),
        vec!["001", "002", "003", "004"]
    );

    let rows = feature(&report, "001");
    assert_eq!(
        rows.tasks
            .iter()
            .map(|task| task.id.as_str())
            .collect::<Vec<_>>(),
        vec!["T1", "T2", "T3", "T4", "T5"]
    );

    let first = task(rows, "T1");
    assert_eq!(first.issue, Some(4));
    assert_eq!(first.title, "First task");
    assert_eq!(first.agent, "Claude (`critical_code`)");
    assert_eq!(first.branch, "claude/workspace-skeleton");
    assert_eq!(first.folders, "root files, `contracts/`");
    assert_eq!(
        first.criteria,
        vec!["C-9001".to_string(), "C-9002".to_string()]
    );

    let placeholder = task(rows, "T2");
    assert_eq!(placeholder.issue, None);
    assert_eq!(placeholder.title, "Placeholder issue");
    assert_eq!(placeholder.branch, "cursor/tauri-desktop-app");
    assert_eq!(placeholder.criteria, vec!["C-9003".to_string()]);

    let bare = task(rows, "T3");
    assert_eq!(bare.issue, None);
    assert_eq!(bare.title, "No issue");
    assert_eq!(bare.branch, "opencode/plain");
    assert_eq!(bare.agent, "OpenCode (`tests`)");
    assert_eq!(bare.criteria, vec!["C-9011".to_string()]);

    let later = task(rows, "T4");
    assert_eq!(later.issue, Some(8));
    assert_eq!(later.title, "Also lists an earlier id");
    assert_eq!(later.criteria, vec!["C-9002".to_string()]);

    let nothing = task(rows, "T5");
    assert_eq!(nothing.issue, None);
    assert_eq!(nothing.title, "Nothing to do");
    assert_eq!(nothing.branch, "cursor/nothing");
    assert!(nothing.criteria.is_empty());

    assert_eq!(criterion(rows, "C-9001").task.as_deref(), Some("T1"));
    assert_eq!(criterion(rows, "C-9002").task.as_deref(), Some("T1"));
    assert_eq!(criterion(rows, "C-9003").task.as_deref(), Some("T2"));
    assert_eq!(criterion(rows, "C-9010").task, None);

    let partial = feature(&report, "002");
    assert_eq!(partial.tasks.len(), 1);
    let only = &partial.tasks[0];
    assert_eq!(only.id, "T1");
    assert_eq!(only.issue, Some(15));
    assert_eq!(only.title, "Partial columns");
    assert_eq!(only.agent, "Antigravity");
    assert_eq!(only.branch, "");
    assert_eq!(only.folders, "");
    assert_eq!(only.criteria, vec!["C-9020".to_string()]);
    assert_eq!(criterion(partial, "C-9020").task.as_deref(), Some("T1"));

    let no_table = feature(&report, "003");
    assert!(no_table.tasks.is_empty());
    assert_eq!(criterion(no_table, "C-9030").task, None);

    let no_file = feature(&report, "004");
    assert!(no_file.tasks.is_empty());
    assert_eq!(criterion(no_file, "C-9040").task, None);
}

/// C-55: single ids, ranges, lists, empty cells, a reversed range and a range that is too large.
#[test]
fn c55_ranges_and_lists() {
    let root = TempRoot::new("ranges");
    write_file(
        &root.path().join("docs/specs/001-ranges/spec.md"),
        "# Feature 001: Ranges\n\n- **Status:** Ranges\n",
    );
    write_file(
        &root.path().join("docs/specs/001-ranges/tasks.md"),
        "\
# Tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. Single | A | `branch` | folder | C-32 | — |
| T2. Range | A | `branch` | folder | C-23 to C-28 | — |
| T3. Range and id | A | `branch` | folder | C-29 to C-31, C-40 | — |
| T4. And | A | `branch` | folder | C-08 and C-09 | — |
| T5. Em dash | A | `branch` | folder | — | — |
| T6. Hyphen | A | `branch` | folder | - | — |
| T7. Not applicable | A | `branch` | folder | n/a | — |
| T8. Blank | A | `branch` | folder |  | — |
| T9. Reversed | A | `branch` | folder | C-28 to C-23 | — |
| T10. Too large | A | `branch` | folder | C-01 to C-1001 | — |
| T11. One thousand | A | `branch` | folder | C-01 to C-1000 | — |
| T12. Padding | A | `branch` | folder | C-08 to C-11 | — |
| T13. Mixed | A | `branch` | folder | C-9008 and C-9009, C-9010 | — |
| T14. Wide too large | A | `branch` | folder | C-9000 to C-10000 | — |
",
    );

    let report = read_specs(root.path());
    let ranges = feature(&report, "001");
    assert_eq!(task(ranges, "T1").criteria, vec!["C-32".to_string()]);
    assert_eq!(
        task(ranges, "T2").criteria,
        vec!["C-23", "C-24", "C-25", "C-26", "C-27", "C-28"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        task(ranges, "T3").criteria,
        vec![
            "C-29".to_string(),
            "C-30".to_string(),
            "C-31".to_string(),
            "C-40".to_string()
        ]
    );
    assert_eq!(
        task(ranges, "T4").criteria,
        vec!["C-08".to_string(), "C-09".to_string()]
    );
    assert!(task(ranges, "T5").criteria.is_empty());
    assert!(task(ranges, "T6").criteria.is_empty());
    assert!(task(ranges, "T7").criteria.is_empty());
    assert!(task(ranges, "T8").criteria.is_empty());
    assert!(task(ranges, "T9").criteria.is_empty());
    assert!(task(ranges, "T10").criteria.is_empty());
    let thousand = &task(ranges, "T11").criteria;
    assert_eq!(thousand.len(), 1000);
    assert_eq!(thousand.first().map(String::as_str), Some("C-01"));
    assert_eq!(thousand.get(7).map(String::as_str), Some("C-08"));
    assert_eq!(thousand.get(8).map(String::as_str), Some("C-09"));
    assert_eq!(thousand.get(9).map(String::as_str), Some("C-10"));
    assert_eq!(thousand.last().map(String::as_str), Some("C-1000"));
    assert_eq!(
        task(ranges, "T12").criteria,
        vec![
            "C-08".to_string(),
            "C-09".to_string(),
            "C-10".to_string(),
            "C-11".to_string()
        ]
    );
    assert_eq!(
        task(ranges, "T13").criteria,
        vec![
            "C-9008".to_string(),
            "C-9009".to_string(),
            "C-9010".to_string()
        ]
    );
    assert!(task(ranges, "T14").criteria.is_empty());

    assert_eq!(
        report.problems,
        vec![
            Problem {
                file: "docs/specs/001-ranges/tasks.md".to_string(),
                line: 13,
                kind: ProblemKind::BadCriteriaCell("C-28 to C-23".to_string()),
            },
            Problem {
                file: "docs/specs/001-ranges/tasks.md".to_string(),
                line: 14,
                kind: ProblemKind::RangeTooLarge("C-01 to C-1001".to_string()),
            },
            Problem {
                file: "docs/specs/001-ranges/tasks.md".to_string(),
                line: 18,
                kind: ProblemKind::RangeTooLarge("C-9000 to C-10000".to_string()),
            },
        ]
    );
    assert!(report.problems[0].to_string().contains("bad criteria cell"));
    assert!(report.problems[1].to_string().contains("larger than 1000"));
}

/// C-56: this repository's own specs.
#[test]
fn c56_reads_this_repo() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate directory has a parent");
    let report = read_specs(root);

    assert!(
        report.problems.is_empty(),
        "{}",
        report
            .problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );

    let ids: Vec<&str> = report
        .features
        .iter()
        .map(|feature| feature.id.as_str())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "features are sorted by id");
    for id in ["001", "002", "003", "004", "005", "011"] {
        assert!(ids.contains(&id), "missing feature {id} in {ids:?}");
    }

    expect_feature(
        &report,
        "001",
        "tauri-skeleton",
        "Tauri 2 skeleton on Windows",
        Some("Ready"),
    );
    expect_feature(
        &report,
        "002",
        "contracts-v1",
        "Contracts v1, event and message formats",
        Some("Ready"),
    );
    expect_feature(
        &report,
        "003",
        "event-bus",
        "Event bus, channel to the UI and demo mode",
        Some("Ready, but its tasks start only after feature 002 (#19) is merged"),
    );
    expect_feature(
        &report,
        "004",
        "worktrees",
        "Worktree management in the core",
        Some("Ready once feature 002 (contracts) is merged, because it uses `AgentKind`."),
    );
    expect_feature(
        &report,
        "005",
        "claude-hooks",
        "Claude Code hooks and the local IPC channel",
        Some(
            "T1 and T2 are ready once feature 002 (contracts) and feature 003 T1 (event bus) are merged.",
        ),
    );
    expect_feature(
        &report,
        "011",
        "spec-traffic-light",
        "Spec panel and criteria traffic light",
        Some("T1, T2 and T3 are ready. They are independent of each other and of the open core work."),
    );

    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for feature in &report.features {
        for criterion in &feature.criteria {
            *counts.entry(criterion.id.clone()).or_default() += 1;
            assert_eq!(criterion.feature, feature.id);
            assert!(criterion.line > 0, "{}", criterion.id);
        }
    }
    for number in 1..=66 {
        let id = format!("C-{number:02}");
        assert_eq!(counts.get(&id).copied().unwrap_or(0), 1, "{id} count");
    }

    for feature in report.features.iter().filter(|feature| {
        matches!(
            feature.id.as_str(),
            "001" | "002" | "003" | "004" | "005" | "011"
        )
    }) {
        for criterion in &feature.criteria {
            assert!(
                criterion.task.is_some(),
                "{} {} has no task",
                feature.id,
                criterion.id
            );
        }
    }

    let c01 = repo_criterion(&report, "C-01");
    assert_eq!(c01.number, 1);
    assert_eq!(c01.title, None);
    assert!(
        c01.text.starts_with("The root `Cargo.toml`"),
        "{}",
        c01.text
    );
    assert_eq!(c01.task.as_deref(), Some("T1"));

    assert_eq!(repo_criterion(&report, "C-08").task.as_deref(), Some("T2"));
    assert_eq!(repo_criterion(&report, "C-10").task.as_deref(), Some("T4"));
    assert_eq!(repo_criterion(&report, "C-11").task.as_deref(), Some("T3"));
    assert_eq!(repo_criterion(&report, "C-13").task.as_deref(), Some("T5"));
    assert_eq!(repo_criterion(&report, "C-32").task.as_deref(), Some("T3"));
    assert_eq!(
        repo_criterion(&report, "C-33").title.as_deref(),
        Some("Create")
    );
    assert_eq!(repo_criterion(&report, "C-33").text, "");
    assert_eq!(
        repo_criterion(&report, "C-40").title.as_deref(),
        Some("Typed errors, no panics, timeouts")
    );
    assert_eq!(
        repo_criterion(&report, "C-42").title.as_deref(),
        Some("Pipe server")
    );
    assert_eq!(
        repo_criterion(&report, "C-49").title.as_deref(),
        Some("End to end")
    );
    assert_eq!(
        repo_criterion(&report, "C-50").title.as_deref(),
        Some("`colmena-hook print-settings [--events A,B,…]`")
    );
    assert_eq!(repo_criterion(&report, "C-53").task.as_deref(), Some("T1"));
    assert_eq!(
        repo_criterion(&report, "C-53").title.as_deref(),
        Some("Features")
    );
    assert_eq!(
        repo_criterion(&report, "C-54").title.as_deref(),
        Some("Criteria")
    );
    assert_eq!(repo_criterion(&report, "C-54").text, "");
    assert_eq!(repo_criterion(&report, "C-66").task.as_deref(), Some("T4"));

    let skeleton = feature(&report, "001");
    assert_eq!(
        skeleton
            .tasks
            .iter()
            .map(|task| task.id.as_str())
            .collect::<Vec<_>>(),
        vec!["T1", "T2", "T4", "T3", "T5"]
    );
    let desktop = task(skeleton, "T2");
    assert_eq!(desktop.issue, Some(5));
    assert_eq!(desktop.title, "Tauri desktop app");
    assert_eq!(desktop.branch, "cursor/tauri-desktop-app");
    assert_eq!(desktop.folders, "`apps/desktop/`");
    assert_eq!(
        desktop.criteria,
        vec![
            "C-06".to_string(),
            "C-07".to_string(),
            "C-08".to_string(),
            "C-09".to_string()
        ]
    );

    let reader = feature(&report, "011");
    let spec_reader = task(reader, "T1");
    assert_eq!(spec_reader.issue, None);
    assert_eq!(spec_reader.title, "Spec Kit reader");
    assert_eq!(spec_reader.branch, "grokbot/feat-spec-reader");
    assert_eq!(
        spec_reader.criteria,
        vec![
            "C-53".to_string(),
            "C-54".to_string(),
            "C-55".to_string(),
            "C-56".to_string()
        ]
    );
    let panel = task(reader, "T5");
    assert_eq!(panel.title, "Spec panel in the UI (not written yet)");
    assert_eq!(panel.branch, "—");
    assert!(panel.criteria.is_empty());
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/reader")
        .join(name)
}

fn feature<'a>(report: &'a ReadReport, id: &str) -> &'a Feature {
    report
        .features
        .iter()
        .find(|feature| feature.id == id)
        .unwrap_or_else(|| panic!("missing feature {id}"))
}

fn criterion<'a>(feature: &'a Feature, id: &str) -> &'a Criterion {
    feature
        .criteria
        .iter()
        .find(|criterion| criterion.id == id)
        .unwrap_or_else(|| panic!("missing criterion {id}"))
}

fn repo_criterion<'a>(report: &'a ReadReport, id: &str) -> &'a Criterion {
    report
        .features
        .iter()
        .flat_map(|feature| feature.criteria.iter())
        .find(|criterion| criterion.id == id)
        .unwrap_or_else(|| panic!("missing criterion {id}"))
}

fn task<'a>(feature: &'a Feature, id: &str) -> &'a TaskRow {
    feature
        .tasks
        .iter()
        .find(|task| task.id == id)
        .unwrap_or_else(|| panic!("missing task {id}"))
}

fn criterion_ids(feature: &Feature) -> Vec<&str> {
    feature
        .criteria
        .iter()
        .map(|criterion| criterion.id.as_str())
        .collect()
}

fn expect_feature(report: &ReadReport, id: &str, slug: &str, title: &str, status: Option<&str>) {
    let feature = feature(report, id);
    assert_eq!(feature.slug, slug);
    assert_eq!(feature.title, title);
    assert_eq!(feature.status.as_deref(), status);
}

struct TempRoot {
    path: PathBuf,
}

impl TempRoot {
    fn new(label: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "colmena-spec-reader-{label}-{}-{nanos}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_file(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn write_bytes(path: &Path, body: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn write_sized(path: &Path, header: &str, len: u64) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let mut file = fs::File::create(path).unwrap();
    file.write_all(header.as_bytes()).unwrap();
    file.set_len(len).unwrap();
}

fn try_symlink(target: &Path, link: &Path, directory: bool) -> bool {
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    match symlink_at(target, link, directory) {
        Ok(()) => true,
        Err(err) => {
            if cfg!(windows) {
                eprintln!("skipping symlink checks: {err}");
                false
            } else {
                panic!(
                    "could not create symlink {} -> {}: {err}",
                    link.display(),
                    target.display()
                );
            }
        }
    }
}

fn symlink_at(target: &Path, link: &Path, directory: bool) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let _ = directory;
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        if directory {
            std::os::windows::fs::symlink_dir(target, link)
        } else {
            std::os::windows::fs::symlink_file(target, link)
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, link, directory);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "symlinks are not supported here",
        ))
    }
}
