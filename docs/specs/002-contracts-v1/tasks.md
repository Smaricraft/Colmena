# Feature 002: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#ISSUE). Event and message contracts v1 | Claude (`critical_code`) | `claude/contracts-v1` | `contracts/`, root `Cargo.toml` and `Cargo.lock` | C-14 to C-22 | Feature 001 merged |

## Notes

- One task, because every criterion lives in one crate with one owner. The PR gets the `security` label and needs Grok Bot's review before it can be merged.
- Grok Bot's three hardening notes from PR #11 are C-17 (malformed input), C-18 and C-19 (orphan files) and C-20 (safe paths). Decision 0003 explains why `deny_unknown_fields` is not used.
