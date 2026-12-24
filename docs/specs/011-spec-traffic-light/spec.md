# Feature 011: Spec panel and criteria traffic light

- **Status:**
  - T1, T2 and T3 are merged. T4 (#47) is open.
  - T5 needs T4. T6 needs feature 009 T1.
  - T7 needs T5, T6 and feature 009 T5. T8 needs T7.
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
    - `c60_finds_this_repo_tests`: scanning this repository's root, found as in C-56, finds `c04_generated_ts_is_up_to_date`, `c08_capabilities_minimal` and `c10_smoke` (a `describe` in `tests/e2e/test/specs/c10_smoke.spec.ts`), each with its criterion (`c04_generated_ts_is_up_to_date` links C-04 and C-18, see spec 002).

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

### T5 to T8: the spec panel in the app

The spec panel shows the features, criteria and lights of a repository in the office's Spec panel (feature 009). It reads the specs and tests with this crate, and test results from files that test runners write into `<repository>/.colmena/results/`. Colmena does not run tests itself.

#### T5: one report for the command and the app (`spec/src/report.rs`)

- **Exception to the shared rules:** T5 may edit `spec/src/main.rs` and `spec/src/lib.rs`, and may add one public function to `spec/src/results.rs`. It adds no dependencies.
- **C-115: The report.** `spec/src/report.rs` holds the logic that T4 wrote for `check`, so the command and the app share it:

  ```rust
  pub struct Report {
      pub features: Vec<FeatureReport>,
      pub problems: Vec<Problem>,          // from T1
      pub unknown: Vec<UnknownRef>,        // from T2
      pub skipped: Vec<SkippedFile>,       // from T2
      pub summary: Summary,
  }
  pub struct FeatureReport { pub id: String, pub slug: String, pub title: String, pub criteria: Vec<CriterionReport> }
  pub struct CriterionReport {
      pub id: String,
      pub title: Option<String>,
      pub task: Option<String>,
      pub manual_reason: Option<String>,   // set for criteria in manual-criteria.md (C-66)
      pub light: Light,
      pub tests: Vec<LinkedTest>,
  }
  pub struct LinkedTest { pub name: String, pub file: String, pub line: usize, pub ignored: bool, pub outcome: Option<Outcome> }
  pub struct Summary { pub green: usize, pub yellow: usize, pub red: usize, pub grey: usize, pub manual: usize }

  pub fn build_report(root: &Path, results: &[TestResult]) -> Report;
  pub fn exit_code(report: &Report) -> i32;   // 0 or 1, by the rules of C-65
  ```

  - **Where the logic comes from:** whatever T4 put in `main.rs` (or in modules it declared) to read the specs, scan, link, apply the manual criteria and decide the exit code moves into `report.rs`. The command's output stays byte for byte the same.
  - `build_report` reads the specs (T1), scans the tests (T2), links them, reads `docs/specs/manual-criteria.md` (C-66) and works out each light (T3). `results` is already merged.
  - **Manual criteria:** a criterion listed in `manual-criteria.md` has the light `Manual` and `manual_reason` set, whatever its tests say. Its linked tests are still listed in `tests`, with their outcomes, but they never change its light or `exit_code`. A missing `manual-criteria.md` means no manual criteria. An id in that file that no spec defines is ignored.
  - **Paths:** `LinkedTest.file` is relative to `root`, with `/` separators, as T2 gives it.
  - Features keep the reader's order, and criteria keep their order in the spec.
  - **Per-test outcome:** `results.rs` gains `pub fn outcome_for(name: &str, results: &[TestResult]) -> Option<Outcome>`. It uses the matching rules of C-64. When several results match, the worst wins: `Failed`, then `Passed`, then `Skipped`, as in C-63. `None` means no result matched.
  - `main.rs` keeps only argument parsing, reading the results files and printing. Its output and exit codes do not change.
  - Tests:
    - `c115_report_matches_check`, on its own fixture repository under `spec/tests/fixtures/report/` (criterion ids `C-9000` to `C-9999`, with a `manual-criteria.md`, one passing, one failing, one skipped and one unlinked criterion): the report's lights and `exit_code` agree with the output and exit code of running the `colmena-spec check` binary on the same fixture and results;
    - `c115_light_agrees_with_tests`: for every criterion, `light` equals `light(names of its tests, results)` for non-manual criteria, and each test's `outcome` equals `outcome_for`;
    - `c115_outcome_for_worst_wins`;
    - `c115_summary_counts`;
    - the tests T4 wrote for C-65 and C-66 keep passing with no change to their assertions.

#### T6: the spec panel component (`ui/office/`)

- **C-116: `SpecPanel`.** A presentational component in `@colmena/office` (feature 009), in `src/components/SpecPanel.tsx` and its own test file. Its view types, in `src/model/spec.ts`, mirror the JSON of C-117, with snake_case field names and lights as lowercase strings:

  ```ts
  export type SpecLight = "green" | "yellow" | "red" | "grey" | "manual";
  export type SpecOutcome = "passed" | "failed" | "skipped";
  export type SpecLinkedTest = { name: string; file: string; line: number; ignored: boolean; outcome: SpecOutcome | null };
  export type SpecCriterion = { id: string; title: string | null; task: string | null; manual_reason: string | null; light: SpecLight; tests: SpecLinkedTest[] };
  export type SpecFeature = { id: string; slug: string; title: string; criteria: SpecCriterion[] };
  export type SpecReportView = {
    root: string;
    features: SpecFeature[];
    problems: number; unknown: number; skipped: number;
    results_files: number;
    summary: { green: number; yellow: number; red: number; grey: number; manual: number };
  };
  ```

  - Props: `{ report?: SpecReportView, loading: boolean, error?: string, root: string, onRootChange(root: string), onLoad(), onRefresh() }`. `root` is the field's value. `report.root` is the canonical folder the report was made from, shown under the summary as "Folder: <report.root>".
  - **Exports:** `SpecPanel` and every type above are exported from `src/index.ts`, and added to `c91_package_exports`.
  - **Repository field:** a text field "Repository folder", `data-testid="spec-root"`, and a "Load" button, `data-testid="spec-load"`. Enter in the field also loads.
  - **States, in this order of precedence:** while `loading`, "Reading specs…" is shown and the Load and Refresh buttons are disabled (a report already shown stays visible under it); otherwise with `error`, the error text in `role="alert"`, above the last report if there is one; otherwise with no report, "Choose a repository folder to see its specs."
  - **Summary:** one line, `data-testid="spec-summary"`, exactly "<green> passing, <red> failing, <yellow> no result yet, <grey> no test, <manual> checked by hand".
  - **No results:** when `results_files` is 0, a note says "No test results yet. Put JUnit XML (.xml) or cargo test output (.txt) files in .colmena/results/ in the repository, then press Refresh." A "Refresh" button, `data-testid="spec-refresh"`, is always shown once a report is loaded.
  - **Features:** one `<details>` element per feature, open by default, `data-testid="spec-feature"` with `data-feature-id`. Its `<summary>` shows "<id> <title>" and the feature's own counts in the summary-line format. Under a filter, a feature with no matching criteria is hidden.
  - **Criteria:** one row per criterion, `data-testid="spec-criterion"` with `data-criterion-id` and `data-light`. Each row shows the id, the title, the task, and the light as a coloured dot (`aria-hidden="true"`) **and** a text label: "Passing", "No result yet", "Failing", "No test", "Checked by hand". A manual criterion also shows its reason.
  - **Tests of a criterion:** expanding a row (a button with `aria-expanded`) lists its linked tests, with the file and line, the outcome ("passed", "failed", "skipped", "no result") and "ignored" when set.
  - **Filters:** buttons "All", "Failing" (`red`), "No test" (`grey`), "No result yet" (`yellow`), "Passing" (`green`) and "Checked by hand" (`manual`), with `aria-pressed`. The default is "All".
  - **Problems:** when `problems`, `unknown` or `skipped` is above 0, a line, `data-testid="spec-problems"`, says exactly "<problems> spec problems, <unknown> unknown criterion ids in tests, <skipped> files skipped".
  - Text is plain, as in feature 009 (C-91's lint rules apply).
  - Tests: `c116_states`, `c116_rows_and_lights`, `c116_light_has_text_label`, `c116_no_results_note`, `c116_expand_tests`, `c116_filters`, `c116_load_and_refresh`, `c116_text_is_plain`.

#### T7: the command in the app (`apps/desktop/`)

- **C-117: `spec_report`.** A Tauri command `spec_report(root: String) -> Result<SpecReportView, String>` in `src-tauri`.
  - **Trust:** `root` comes from the webview and is untrusted. The command canonicalises it (with `dunce`, as feature 006 does), and it must be an existing directory that contains `docs/specs/`. Otherwise the error is "Not a folder with docs/specs".
  - **Results:** it reads the files directly inside `<root>/.colmena/results/` whose names end in `.xml` (JUnit) or `.txt` (libtest), sorted by name.
    - **Links:** `.colmena` and `results` must be real directories, and each file a real file, checked with `symlink_metadata`. A symbolic link, a junction or any other Windows reparse point is not followed: for the folders it means no results, and for a file it is skipped. Subfolders are not entered.
    - **Limits:** the first 16 matching files by name are considered; later ones are skipped. Each file is read with `take(4 MiB + 1)`, never trusting the size in its metadata, and a file over 4 MiB is skipped. Reading stops once 32 MiB in total have been read, which is the real cap (16 files of 4 MiB would be 64 MiB); the remaining files are skipped.
    - **Counting:** `results_files` is the number of files read **and** parsed. A file that is skipped or fails to parse counts in `results_skipped`, computed here, not in the crate.
    - A missing folder means no results.
  - **Scan size:** `read_specs` and `scan_tests` walk the whole root, which could be large. The command waits at most 20 seconds for the blocking thread (a `tokio::time::timeout` on its join handle) and then returns "This folder is too large to scan". The thread itself cannot be stopped and finishes on its own; the one-report guard below moves into the thread and is released only when it ends, so no second walk starts meanwhile; the crate's own limits (1 MiB per file, depth 32, skipped build folders) still apply. Showing the test names and spec text of any folder the user can read is accepted: Colmena is a local, single-user app.
  - It runs on a blocking thread (`tauri::async_runtime::spawn_blocking`), and at most one report runs at a time: a second call while one runs gets "A report is already running". The guard is an RAII value owned by the blocking thread, released when that thread ends on any path, including an error or a panic.
  - The serde view types live in `src-tauri` and produce exactly the JSON of C-116's types:
    - `Light` maps to `"green"`, `"yellow"`, `"red"`, `"grey"` and `"manual"`; `Outcome` to `"passed"`, `"failed"` and `"skipped"`; `None` to `null`;
    - `problems`, `unknown` are the lengths of those lists; `skipped` is `report.skipped.len() + results_skipped`;
    - every path uses `/` separators.
  - **Permissions:** a file `permissions/allow-spec-report.toml`, granted in `capabilities/default.json`. The C-08 allow-list grows by exactly `allow-spec-report`: it becomes the list in force when T7 starts (set by C-29, C-51, C-75, C-87 and any other merged feature) plus `allow-spec-report`, and the PR writes the full resulting list in `c08_capabilities_minimal`.
  - **The panel:** the office's Spec panel shows `SpecPanel`. The root field starts empty and is kept in `localStorage` under `colmena.specRoot`. Filling it from the repository open in feature 007's tasks panel is left for later.
  - **Golden file:** a Rust test builds the view from a fixture repository under `src-tauri/tests/fixtures/spec-repo/`, replaces `root` with the placeholder `"<root>"`, and compares the pretty-printed JSON byte for byte with `src-tauri/tests/fixtures/spec_report.json`. Running the test with `COLMENA_UPDATE_GOLDEN=1` rewrites the file instead.
  - **Type check:** an imported JSON file widens `"green"` to `string`, so it cannot be checked against `SpecLight` at compile time. Instead, `c117_json_fits_view_types` in `apps/desktop` imports the golden JSON, runs a type guard `isSpecReportView(value): value is SpecReportView` over it, and expects `true`; the guard checks every field and every allowed string value.
  - Tests: `c117_rejects_bad_root`, `c117_reads_results_with_limits` (per-file cap, total cap, 16-file cap, parse failure), `c117_skips_links` (a linked `results` folder and a linked file, where the test can create them), `c117_one_at_a_time`, `c117_guard_released_after_error`, `c117_golden_json` (Rust), `c117_json_fits_view_types` (TypeScript), and the updated `c08_capabilities_minimal`.

#### T8: end-to-end (`tests/e2e/`)

- **C-118: The spec panel shows this repository.** Test `c118_spec_panel_shows_criteria`: the app starts with a clean `localStorage`, or the test clears `spec-root` first; the test types the root of the Colmena checkout, worked out from the e2e package's own path (two folders up from `tests/e2e/`), into `spec-root` and presses `spec-load`. Within 10 seconds there is a `spec-criterion` with `data-criterion-id="C-01"`, and its `data-light` is one of `green`, `yellow`, `red`, `grey` and `manual`.

## Out of scope

- Running tests from Colmena: the results come from files that the test runners write.
- Watching files and updating the panel live: the user presses Refresh.
- The criteria panel on each room's wall in the 3D world (feature 012).
- Writing to spec files.
- Detecting a "delivery without proof": feature 010 (alerts) uses this crate for that.
- `.each` test tables.
