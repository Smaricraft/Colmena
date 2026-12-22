# Feature 011: plan

## Layout

```
spec/Cargo.toml              crate colmena-spec; dependencies regex and quick-xml (already set)
spec/src/lib.rs              declares the modules; written by the orchestrator, not edited by T1 to T3 (T4 cleans it up)
spec/src/reader.rs           T1: Spec Kit reader (C-53 to C-56)
spec/src/links.rs            T2: test scanner and linker (C-57 to C-60)
spec/src/results.rs          T3: JUnit and libtest results, merge, traffic light (C-61 to C-64)
spec/src/main.rs             T4: `colmena-spec check` (C-65, C-66)
spec/tests/<module>.rs       integration tests per task
spec/tests/fixtures/<module>/  fixtures per task
```

## Technical choices

- **Plain text parsing with `regex`.** Spec Kit files are simple Markdown, and the rules in the spec are line-based. A full Markdown or Rust parser would add weight without making the rules clearer.
- **`quick-xml` for JUnit.** It is small and streaming, and it never expands external entities. On top of that, T3 rejects any `<!DOCTYPE`.
- **Independent modules.** T1, T2 and T3 share no types, so they can be built in parallel. They exchange only `String` ids and test names. T4 is the only place that combines them.
- **No processes.** The crate never runs `cargo`, `git` or the test runners. It only reads files.

## Ownership

- The PRD assigns the Specs module to OpenCode, on the `general_code` chain. These tasks are given to Grok Bot's Colmena Coder for its night shift, because they are closed, outside `core/` and `contracts/`, and independent.
- This is a one-off assignment by the orchestrator, and each issue says so. If Grok Bot has no quota, the tasks follow the `general_code` chain of `agents/team.yaml` (Cursor, then OpenCode, then the Claude developer subagent), as `agents/fallbacks.md` describes.
