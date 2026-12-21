# Feature 011: Spec panel and criteria traffic light

- **Status:**
  - T1, T2 and T3 are ready, independent of each other and of the open core work.
  - T4 needs T1 to T3.
  - T5, the UI panel, is not ready: it is written when feature 009 (2D office) starts.
- **Stories:** US-09, US-10, US-11
- **Decisions:** none new. It follows the handoff: green when the linked test passes; yellow when work is in progress or there is no test; red when a test fails; grey when work has not started.

## Summary

Colmena reads the Spec Kit specs of a project, links every acceptance criterion (`C-XX`) to the tests that name it, and gives each criterion a traffic-light colour from the latest test results. This feature builds that engine as the Rust crate `colmena-spec` in `spec/`, plus a command-line check that this repository can run on itself.

The crate depends on nothing else in Colmena. It reads files and returns plain data, and it never runs tests or other programs.

## Shared rules for every task

- **Folders:** all code lives in `spec/`. The crate skeleton, its workspace entry and its dependencies (`regex`, `quick-xml`) already exist.
  - Each task owns one module file, `spec/src/<module>.rs`, and one test file, `spec/tests/<module>.rs`, with its fixtures under `spec/tests/fixtures/<module>/`.
  - Do not edit another task's files. `spec/src/lib.rs` already declares every module.
- **Dependencies:** none new, unless a criterion cannot be met without one. List it in the PR.
- **Errors:** errors are typed. No `unwrap`, `expect` or panics on input.
  - Every reader has a size limit: 1 MiB per Markdown or source file, and 32 MiB per results file.
  - A larger file is skipped and reported, never read.
- **Paths:** output paths are relative to the root, with `/` separators on every OS.
- **Tests:** every criterion has a test whose name starts with its id, for example `c53_reads_feature_header`.
- **Checks:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass.

## Acceptance criteria

### T1: Spec Kit reader (`spec/src/reader.rs`)

- **C-53: Features.** `reader::read_specs(root: &Path) -> ReadReport` reads every `<root>/docs/specs/<NNN-slug>/spec.md`.
  - **Folders:** `NNN` is exactly 3 ASCII digits. Other folders, such as `users/`, are ignored.
  - **Result:** `ReadReport { features: Vec<Feature>, problems: Vec<Problem> }`, with features sorted by id.
  - **`Feature`** has these fields:
    - `id`, for example `"004"`;
    - `slug`, for example `"worktrees"`;
    - `title`: the first `# ` heading, without a leading `Feature NNN:` prefix;
    - `status: Option<String>`: the text after `**Status:**` on the first status line. When the status is a nested list, as in this spec, it is the first nested item;
    - `criteria: Vec<Criterion>`;
    - `tasks: Vec<TaskRow>` (C-55).
  - Test `c53_reads_feature_header`, on fixtures.

- **C-54: Criteria.**
  - **Definitions:** a criterion is defined only by a Markdown list item, at any indent, that starts with `**C-<digits>:**` or `**C-<digits>: <title>**`. `<digits>` is 2 to 4 ASCII digits. A mention of `C-12` anywhere else, in prose, a table or code, is not a definition.
  - **`Criterion`** has these fields:
    - `id`, for example `"C-33"`;
    - `number: u32`;
    - `title: Option<String>`: the bold title, without its final `.`;
    - `text`: the rest of that first line, trimmed, with its Markdown kept;
    - `feature`, for example `"004"`;
    - `line`, 1-based;
    - `task: Option<String>`: the task id whose `tasks.md` row lists this criterion, for example `"T1"`.
  - **Problems:** each of these becomes a `Problem { file, line, kind }`, and reading continues:
    - a definition with 1 digit or more than 4 digits;
    - the same id defined twice, in the same feature or in two features;
    - a file over the size limit or not valid UTF-8.
  - Tests:
    - `c54_criterion_forms`: the plain form, the titled form and indented items;
    - `c54_prose_mentions_ignored`;
    - `c54_problems_reported`.

- **C-55: Tasks table.**
  - **Which table:** in `tasks.md`, the first Markdown table whose header has a cell starting with `Task` and a cell `Criteria`.
  - **`TaskRow`** has these fields:
    - `id`: the leading `T<n>` of the task cell, for example `"T2"`;
    - `issue: Option<u32>`: the number in an optional `(#N)` right after the id. A placeholder such as `(#ISSUE)` gives `None`;
    - `title`: the text after the first `. `, for example `Tauri desktop app` from `T2 (#5). Tauri desktop app`;
    - `agent`, `branch` and `folders`: the cell texts, trimmed, with surrounding backticks removed from `branch`;
    - `criteria: Vec<String>`.
  - **Expanding the Criteria cell:**
    - `C-23 to C-28` gives every id in the range, keeping the digit count of the first id;
    - commas and `and` separate items;
    - anything else is ignored and reported as a problem.
  - A missing `tasks.md` gives no rows and no problem.
  - Tests:
    - `c55_task_rows`;
    - `c55_ranges_and_lists`, which covers `C-32`, `C-23 to C-28`, `C-29 to C-31, C-40` and `C-08 and C-09`.

- **C-56: This repository.** Test `c56_reads_this_repo`, which runs on the real `docs/specs/` of this repository:
  - every feature from 001 to 005, plus this one, is read;
  - every id from C-01 to C-52 is defined exactly once;
  - every criterion of features 001 to 005 has a `task`;
  - there are no problems.

### T2: test scanner and linker (`spec/src/links.rs`)

- **C-57: Rust tests.** `links::scan_tests(root: &Path) -> ScanReport` walks `root`.
  - **Skipped folders:** `.git`, `target`, `node_modules`, `dist` and any folder named `generated`.
  - **Rust tests:** in every `.rs` file, a test is a `fn` preceded by an attribute that is `#[test]` or whose path ends in `::test`, such as `#[tokio::test]` or `#[tokio::test(flavor = "multi_thread")]`. Other attributes, such as `#[ignore]` and doc comments, may sit in between.
  - **`TestRef`** has these fields:
    - `name`: the function name;
    - `file`;
    - `line`;
    - `kind: TestKind::Rust`;
    - `ignored: bool`;
    - `criteria: Vec<String>` (C-59).
  - The scanner works on source text, with no Rust parser. A `#[test]` inside a string or a comment may be misread, and that is accepted. It must never panic.
  - Test `c57_rust_tests`, on fixtures that cover a doc comment, `#[ignore]`, `#[tokio::test(...)]`, a test inside `mod tests` and a normal non-test `fn`.

- **C-58: TypeScript tests.**
  - **Which files:** `.ts`, `.tsx`, `.js` and `.mjs` files whose name contains `.test.` or `.spec.`, or that sit under a folder named `tests` or `e2e`.
  - **What counts as a test:**
    - a call `it(`, `test(` or `describe(`, optionally followed by `.only`, `.skip` or `.each(...)`;
    - its first argument must be a string literal in `'…'`, `"…"` or `` `…` ``. A template literal with `${` is not a test.
  - **Fields:** `name` is the literal's text and `kind` is `TestKind::Ts`.
  - Test `c58_ts_tests`, on fixtures that cover all three quote styles, `.skip`, a template literal that is skipped, and a non-test file.

- **C-59: Criterion ids in tests.** The `criteria` of a test are, deduplicated and in order:
  - an id prefix in its name. The name, lowercased, starts with `c` followed by 2 to 4 digits and then `_`, or contains that after a non-alphanumeric character. So `c07_cannot_book_taken_slot` gives `C-07`, and `"c10_smoke shows version"` gives `C-10`;
  - every `C-<2 to 4 digits>` that appears in its name, or in the `///` or `//` comment lines directly above it.

  Test `c59_ids_from_names_and_comments`.

- **C-60: Linking.** `links::link(criteria: &[String], tests: &[TestRef]) -> LinkReport` returns:
  - `by_criterion`: for each id, its tests, in the order given;
  - `missing`: the criteria with no test;
  - `unknown`: the tests that cite an id that is not in `criteria`, each with that id.

  Tests:
  - `c60_link_report`;
  - `c60_finds_this_repo_tests`: scanning this repository finds `c04_generated_ts_is_up_to_date`, `c08_capabilities_minimal` and `c10_smoke`, each linked to its criterion.

### T3: test results and the traffic light (`spec/src/results.rs`)

- **C-61: JUnit XML.** `results::parse_junit(xml: &str) -> Result<Vec<TestResult>, ResultsError>`.
  - **`TestResult`** has these fields:
    - `name`: the `testcase` `name` attribute;
    - `path`: the `classname`, then `::`, then the name. When there is no `classname`, it is the name;
    - `outcome`: `Passed`, `Failed` (when the case has a `failure` or `error` child) or `Skipped` (when it has a `skipped` child).
  - **Nesting:** `testsuites` wrapping `testsuite` and a bare `testsuite` both work.
  - **Safety:** input with a `<!DOCTYPE` is rejected, so no entity is ever expanded. Malformed XML is an error, not a panic.
  - Tests:
    - `c61_junit_outcomes`;
    - `c61_rejects_doctype`, with a "billion laughs" style fixture;
    - `c61_malformed_is_error`.

- **C-62: libtest output.** `results::parse_libtest(text: &str) -> Vec<TestResult>` reads the plain output of `cargo test`.
  - It reads lines of the form `test <path> ... ok`, `... FAILED` and `... ignored`, including `... ignored, <reason>`.
  - `name` is the last `::` segment of `<path>`, and `path` is the whole path.
  - Other lines are ignored, and so are lines such as `test result:` and the `running N tests` banners.
  - Test `c62_libtest_lines`, on a captured fixture of real `cargo test` output.

- **C-63: Merging results.** `results::merge(lists: &[Vec<TestResult>]) -> Vec<TestResult>` merges results from several files.
  - Results are keyed by `path`.
  - When two results share a key, `Failed` wins over `Passed`, which wins over `Skipped`.
  - Test `c63_merge_precedence`.

- **C-64: Traffic light.** `results::light(linked: &[String], results: &[TestResult]) -> Light`. `linked` holds the names of the tests linked to one criterion.
  - **Matching:** a result matches a linked name `n` when any of these holds:
    - `result.name == n`;
    - `result.name` ends with `" " + n`;
    - `result.path` ends with `"::" + n`.
  - **`Light`** is:
    - `Grey` when `linked` is empty;
    - `Red` when any matching result is `Failed`;
    - `Green` when at least one matching result is `Passed` and none is `Failed`;
    - `Yellow` otherwise: linked tests with no result, or only `Skipped` ones.
  - Test `c64_light_table`, one case per colour, plus the three matching rules.

### T4: `colmena-spec check` (after T1 to T3)

- **C-65:** The binary `colmena-spec`, in `spec/src/main.rs`, runs as `colmena-spec check [--root <dir>] [--results <file>]...`.
  - It reads the specs (T1), scans the tests (T2) and reads every results file (T3). A `.xml` file is parsed as JUnit, and any other file as libtest output.
  - It prints one line per criterion: id, light, task and test names, grouped by feature.
  - **Exit codes:**
    - `0` normally;
    - `1` when a criterion has no test and is not in the manual list (C-66), when a linked test failed, or when T1 reported problems;
    - `2` on bad arguments.
  - Test `c65_check_exit_codes`, on a fixture repository.
- **C-66:** Criteria that a human checks, for example docs that the reviewer verifies, are listed in `docs/specs/manual-criteria.md`.
  - Each list item there is `- C-XX: <reason>`.
  - Those criteria do not cause exit code 1, and they are printed with the light `Manual`.
  - Test `c66_manual_criteria`.
  - The first version of that file, with C-12 and C-13, is part of T4.
  - Adding `colmena-spec check` to CI is a root change, which the orchestrator makes after T4.

### T5: spec panel in the UI (not ready)

T5 shows features, criteria and lights in the office UI. It is specified when feature 009 starts.

## Out of scope

- Running tests from Colmena. Results come from files that the test runners write.
- Writing to spec files.
- Detecting a "delivery without proof": feature 010 (alerts) uses this crate for that.
