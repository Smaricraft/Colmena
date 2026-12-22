# Feature 011: Spec panel and criteria traffic light

- **Status:**
  - T1, T2 and T3 are ready. They are independent of each other and of the open core work.
  - T4 needs T1, T2 and T3.
  - T5, the UI panel, is not ready: it is written when feature 009 (2D office) starts.
- **Stories:** US-09, US-10, US-11
- **Decisions:** none new. The colours follow the handoff:
  - green when the linked test passes;
  - yellow when work is in progress or there is no result;
  - red when a test fails;
  - grey when no test exists yet.

## Summary

Colmena reads the Spec Kit specs of a project and links every acceptance criterion (`C-XX`) to the tests that name it. It then gives each criterion a traffic-light colour from the latest test results. This feature builds that engine as the Rust crate `colmena-spec`, in `spec/`, plus a command-line check that this repository can run on itself.

The crate depends on nothing else in Colmena. It reads files and returns plain data. It never runs tests or other programs.

## Shared rules for every task

- **Files:** all code lives in `spec/`. The crate skeleton, its workspace entry and its dependencies (`regex` and `quick-xml`) already exist.
  - Each task owns one module file, `spec/src/<module>.rs`, one test file, `spec/tests/<module>.rs`, and fixtures under `spec/tests/fixtures/<module>/`.
  - Do not edit another task's files, `spec/src/lib.rs`, `spec/Cargo.toml` or `Cargo.lock`.
- **Dependencies:** none can be added. If a criterion seems to need one, stop and say so in the PR.
- **Types:** the public types and signatures below are exact. Every public type derives `Debug`, `Clone` and `PartialEq`. Add more derives if you like.
- **Panics:** none on input. `unwrap`, `expect` and indexing that can fail are allowed only in tests.
- **Files read by the crate:**
  - At most 1 MiB per Markdown or source file. A larger file is not read; it is reported as `FileTooLarge`.
  - A file that is not valid UTF-8 is reported as `NotUtf8`.
  - Folder walks never follow symbolic links or junctions, and stop at a depth of 32.
- **Paths:** output paths are relative to the root, with `/` separators on every OS.
- **Fixtures:**
  - They use only the criterion ids `C-9000` to `C-9999`, so they can never match a real criterion.
  - The test scanner (T2) skips any folder named `fixtures`, unless it is the scan root itself.
- **Test names:** every criterion has a test whose name starts with its id, for example `c53_reads_feature_header`.
- **Checks:** these must pass:
  - `cargo fmt --all --check`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - `cargo test --workspace`.

## Acceptance criteria

### T1: Spec Kit reader (`spec/src/reader.rs`)

Public types:

```rust
pub struct ReadReport { pub features: Vec<Feature>, pub problems: Vec<Problem> }
pub struct Feature {
    pub id: String, pub slug: String, pub title: String, pub status: Option<String>,
    pub criteria: Vec<Criterion>, pub tasks: Vec<TaskRow>,
}
pub struct Criterion {
    pub id: String, pub number: u32, pub title: Option<String>, pub text: String,
    pub feature: String, pub line: usize, pub task: Option<String>,
}
pub struct TaskRow {
    pub id: String, pub issue: Option<u32>, pub title: String, pub agent: String,
    pub branch: String, pub folders: String, pub criteria: Vec<String>,
}
pub struct Problem { pub file: String, pub line: usize, pub kind: ProblemKind }
pub enum ProblemKind {
    FileTooLarge, NotUtf8, MissingSpec, BadCriterionId(String),
    DuplicateCriterion { id: String, first: String }, BadCriteriaCell(String), RangeTooLarge(String),
}
pub fn read_specs(root: &Path) -> ReadReport;
```

`line` is 1-based. `line` is 0 for problems that concern a whole file.

- **C-53: Features.** `read_specs` reads every `<root>/docs/specs/<NNN-slug>/spec.md`. Features are sorted by `id`.
  - **Folder names:** a folder counts only if its name is exactly 3 ASCII digits, then `-`, then a slug. Other folders, such as `users/`, are ignored.
  - **Missing spec:** a matching folder with no `spec.md` gives a `MissingSpec` problem.
  - **`id` and `slug`:** they come from the folder name, for example `"004"` and `"worktrees"`.
  - **`title`:** the first `# ` heading, without a leading `Feature NNN: ` prefix.
  - **`status`:** taken from the first line that contains `**Status:**`. It is the text after the marker, trimmed. If that is empty, the status is a nested list, as in this spec, and the value is the text of the first nested item, without its `- `. With no such line, `status` is `None`.
  - Test `c53_reads_feature_header`.
- **C-54: Criteria.**
  - **Definition:** a criterion is defined only by a Markdown list item, at any indent, whose text starts with `**C-<digits>:**` or `**C-<digits>: <title>**`. `<digits>` is 2 to 4 ASCII digits.
  - **Not definitions:** lines inside fenced code blocks (```` ``` ```` or `~~~`) are never definitions. Any other mention of an id, in prose, in a table or elsewhere, is not a definition either.
  - **Fields:**
    - `id` is `"C-" + <digits>`, exactly as written;
    - `number` is the parsed digits;
    - `title` is the bold title, trimmed, without a final `.`;
    - `text` is the rest of that first line after the closing `**`, trimmed, with its Markdown kept;
    - `task` is the `id` of the first task row in the same feature whose `criteria` contain this id.
  - **Problems:** each of these gives a problem, and reading continues:
    - a list item with a criterion-like bold start (`**C-` then digits then `:`) where the digits are 1 or 5 or more gives `BadCriterionId`;
    - the same id defined again, in the same feature or another one, gives `DuplicateCriterion`, where `first` is the feature of the first definition. The duplicate is not added.
  - Tests:
    - `c54_criterion_forms`: the plain form, the titled form and indented items;
    - `c54_prose_tables_and_code_ignored`;
    - `c54_problems_reported`.
- **C-55: Tasks table.** In `tasks.md`, the parser reads the first Markdown table whose header has a cell starting with `Task` and a cell equal to `Criteria`. Every body row is a `TaskRow`.
  - **Task cell:**
    - `id` is the leading `T<digits>`;
    - `issue` is the number in an optional `(#N)` right after the id. A placeholder such as `(#ISSUE)` gives `None`;
    - `title` is the text after the first `. `, for example `Tauri desktop app` from `T2 (#5). Tauri desktop app`.
    - A row whose task cell does not start with `T<digits>` is skipped.
  - **Other cells:** `agent`, `branch` and `folders` are the cell texts of the columns whose headers start with `Primary agent`, `Branch` and `Folders`, trimmed. `branch` also loses the backticks around it. A missing column gives `""`.
  - **Criteria cell:**
    - a single id, such as `C-32`, gives itself;
    - `C-23 to C-28` gives every id in the range, padded to the digit count of the first id;
    - `,` and ` and ` separate items;
    - a cell that is `—`, `-`, `n/a` or empty gives no criteria and no problem;
    - a range with the end before the start gives `BadCriteriaCell`, and so does any other text;
    - a range of more than 1,000 ids gives `RangeTooLarge` and is not expanded.
  - **No table:** a missing `tasks.md`, or one without such a table, gives no rows and no problem.
  - Tests:
    - `c55_task_rows`;
    - `c55_ranges_and_lists`, covering `C-32`, `C-23 to C-28`, `C-29 to C-31, C-40`, `C-08 and C-09`, `—`, a reversed range and a range that is too large.
- **C-56: This repository.** Test `c56_reads_this_repo` runs `read_specs` on this repository's root, found through `env!("CARGO_MANIFEST_DIR")` and its parent. It checks that:
  - features 001 to 005 and 011 are read;
  - every id from C-01 to C-66 is defined exactly once;
  - every criterion of features 001 to 005 and 011 has a `task`;
  - `problems` is empty.

### T2: test scanner and linker (`spec/src/links.rs`)

Public types:

```rust
pub struct ScanReport { pub tests: Vec<TestRef>, pub skipped: Vec<SkippedFile> }
pub struct TestRef {
    pub name: String, pub file: String, pub line: usize, pub kind: TestKind,
    pub ignored: bool, pub criteria: Vec<String>,
}
pub enum TestKind { Rust, Ts }
pub struct SkippedFile { pub file: String, pub reason: SkipReason }
pub enum SkipReason { FileTooLarge, NotUtf8 }
pub struct LinkReport {
    pub by_criterion: Vec<(String, Vec<TestRef>)>,
    pub missing: Vec<String>,
    pub unknown: Vec<UnknownRef>,
}
pub struct UnknownRef { pub test: TestRef, pub id: String }
pub fn scan_tests(root: &Path) -> ScanReport;
pub fn link(criteria: &[String], tests: &[TestRef]) -> LinkReport;
```

`tests` are sorted by `file`, then `line`.

- **C-57: Rust tests.** `scan_tests` walks `root`.
  - **Skipped folders:** `.git`, `target`, `node_modules`, `dist`, `generated` and `fixtures`. `fixtures` is skipped unless it is `root` itself.
  - **What counts as a test:** in every `.rs` file, a function preceded by an attribute that is `#[test]`, or whose path ends in `::test`, such as `#[tokio::test]` or `#[tokio::test(flavor = "multi_thread")]`.
    - The function may be `fn`, `async fn`, `pub fn` or `pub(crate) fn`.
    - Other attributes and doc comments may sit between the attribute and the function.
  - **Fields:**
    - `name` is the function name;
    - `line` is the line of the `fn` keyword;
    - `ignored` is true when an `#[ignore]` or `#[ignore = "…"]` attribute sits in the same block;
    - `kind` is `TestKind::Rust`.
  - **Text scan:** the scanner reads source text, with no Rust parser. A `#[test]` inside a string or a comment may be misread, and that is accepted. It must never panic.
  - Test `c57_rust_tests`. Its fixtures cover:
    - a doc comment;
    - `#[ignore]`;
    - `#[tokio::test(flavor = "multi_thread")]`;
    - `async fn`;
    - a test inside `mod tests`;
    - a normal function that is not a test.
- **C-58: TypeScript tests.**
  - **Which files:** `.ts`, `.tsx`, `.js` and `.mjs` files whose name contains `.test.` or `.spec.`, or that sit under a folder named `tests` or `e2e`.
  - **What counts as a test:** a call to `it`, `test` or `describe`, optionally followed by `.only` or `.skip`, whose first argument is a string literal in `'…'`, `"…"` or `` `…` ``.
    - A template literal that contains `${` is not a test.
    - `.each(...)` forms are not tests in v1.
  - **Fields:**
    - `name` is the literal's text;
    - `line` is the line of the call;
    - `ignored` is true for `.skip`;
    - `kind` is `TestKind::Ts`.
  - Test `c58_ts_tests`. Its fixtures cover:
    - the three quote styles;
    - `.skip`;
    - a template literal with `${`;
    - `.each`;
    - a non-test file.
- **C-59: Criterion ids in tests.** A test's `criteria` list collects, deduplicated, in order of first appearance:
  - **From the name:** the name is lowercased first. If it starts with `c` followed by 2 to 4 digits and then `_` or a space, or contains that sequence right after a character that is not a letter or digit, it gives `C-<digits>`. For example, `c07_cannot_book_taken_slot` gives `C-07`, and `"c10_smoke shows version"` gives `C-10`.
  - **From mentions:** every `C-<2 to 4 digits>` in the name, or in the comment block above the test. For Rust, that block is the `//` and `///` lines above the attribute block, and the attribute and comment lines inside the block also count. For TypeScript, it is the `//` lines directly above the call.

  Test `c59_ids_from_names_and_comments`.
- **C-60: Linking.**
  - **`by_criterion`:** one entry per id in `criteria`, in the same order, each with its tests.
  - **`missing`:** the ids with no tests.
  - **`unknown`:** one `UnknownRef` per test and per cited id that is not in `criteria`.
  - Tests:
    - `c60_link_report`;
    - `c60_finds_this_repo_tests`: scanning this repository's root, found as in C-56, finds `c04_generated_ts_is_up_to_date`, `c08_capabilities_minimal` and `c10_smoke` (a `describe` in `tests/e2e/test/specs/c10_smoke.spec.ts`), each with its criterion.

### T3: test results and the traffic light (`spec/src/results.rs`)

Public types:

```rust
pub struct TestResult { pub name: String, pub path: String, pub outcome: Outcome }
pub enum Outcome { Passed, Failed, Skipped }
pub enum ResultsError { Malformed(String), DoctypeNotAllowed, TooDeep, TooManyResults }
pub enum Light { Grey, Yellow, Red, Green, Manual }
pub fn parse_junit(xml: &str) -> Result<Vec<TestResult>, ResultsError>;
pub fn parse_libtest(text: &str) -> Vec<TestResult>;
pub fn merge(lists: &[Vec<TestResult>]) -> Vec<TestResult>;
pub fn light(linked: &[String], results: &[TestResult]) -> Light;
```

`Manual` is never returned by `light`. T4 uses it for the manual criteria (C-66).

- **C-61: JUnit XML.** `parse_junit` turns each `testcase` element into a `TestResult`:
  - `name` is its `name` attribute;
  - `path` is `classname + "::" + name`, or just `name` when there is no `classname`;
  - `outcome` is `Failed` when the element has a `failure` or `error` child, `Skipped` when it has a `skipped` child, and `Passed` otherwise.
  - **Nesting:** `testsuites` wrapping `testsuite` elements, and a bare `testsuite`, both work.
  - **Safety:**
    - a document type declaration (the parser's `DocType` event) gives `DoctypeNotAllowed`, so no entity is ever expanded. The text `<!DOCTYPE` inside CDATA or a failure message is fine;
    - elements nested more than 64 deep give `TooDeep`;
    - more than 200,000 test cases give `TooManyResults`;
    - malformed XML gives `Malformed`, never a panic.
  - Tests:
    - `c61_junit_outcomes`;
    - `c61_rejects_doctype`, using a "billion laughs" style fixture;
    - `c61_doctype_text_in_cdata_ok`;
    - `c61_malformed_and_limits`.
- **C-62: libtest output.** `parse_libtest` reads lines of the plain `cargo test` output:
  - `test <path> ... ok`;
  - `test <path> ... FAILED`;
  - `test <path> ... ignored`, also with `, <reason>` after it.

  The outcomes are `Passed`, `Failed` and `Skipped`. `name` is the last `::` segment of `<path>`, and `path` is `<path>`. Every other line is ignored, including `test result:` and `running N tests`.

  Test `c62_libtest_lines`, on a fixture that captures real `cargo test` output.
- **C-63: Merging.** `merge` keys results by `path`. When two results share a key, `Failed` wins over `Passed`, and `Passed` wins over `Skipped`. The output is sorted by `path`.

  Test `c63_merge_precedence`.
- **C-64: Traffic light.** `linked` holds the names of the tests linked to one criterion.
  - **Matching:** a result matches a linked name `n` when any of these holds:
    1. `result.name == n`;
    2. `result.name` ends with `" " + n`, or starts with `n + " "`;
    3. `result.path` ends with `"::" + n`;
    4. `result.path` starts with `n + "::"`.

    Rule 4 is how a `describe` name, such as `c10_smoke`, matches its JUnit cases, whose `classname` is the suite title.
  - **Light:**
    - `Grey` when `linked` is empty;
    - `Red` when any matching result is `Failed`;
    - `Green` when at least one matching result is `Passed`;
    - `Yellow` otherwise, that is, when the linked tests have no results or only `Skipped` ones.
  - Test `c64_light_table`: one case per light, and one per matching rule.

### T4: `colmena-spec check` (after T1 to T3)

- **C-65: The command.** The binary `colmena-spec` (`spec/src/main.rs`) runs as `colmena-spec check [--root <dir>] [--results <file>]...`.
  - **Reading:**
    - it reads the specs (T1) and scans the tests (T2);
    - it reads every results file, at most 32 MiB each, and a larger file is an error;
    - a `.xml` file is parsed as JUnit, and any other file as libtest output;
    - results are merged (T3).
  - **Output:** one line per criterion, grouped by feature: id, light, task and linked test names.
  - **Exit codes:**
    - `1` when a criterion that is not manual has no test, when any light is `Red`, or when T1 reported problems;
    - `2` on bad arguments or an unreadable results file;
    - `0` otherwise.
  - **Cleanup:** T4 removes the `use … as _;` lines from `spec/src/lib.rs` and declares the binary's modules there. `tempfile` may be added as a dev-dependency.
  - Test `c65_check_exit_codes`, on a fixture repository.
- **C-66: Manual criteria.** Criteria that a human checks, such as docs the reviewer verifies, are listed in `docs/specs/manual-criteria.md`.
  - Each entry is a list item: `- C-XX: <reason>`.
  - These criteria never cause exit code `1`, and they are printed with the light `Manual`.
  - Test `c66_manual_criteria`.
  - T4 creates the file. Its first version lists C-11 (the CI workflow), C-12 (the commands section) and C-13 (the dev guide).
  - Adding `colmena-spec check` to CI is a root change, which the orchestrator makes after T4.

### T5: spec panel in the UI (not ready)

T5 shows the features, criteria and lights in the office UI. It is specified when feature 009 starts.

## Out of scope

- Running tests from Colmena: the results come from files that the test runners write.
- Writing to spec files.
- Detecting a "delivery without proof": feature 010 (alerts) uses this crate for that.
- `.each` test tables.
