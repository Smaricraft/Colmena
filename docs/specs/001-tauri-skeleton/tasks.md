# Feature 001: tasks

Each task becomes a GitHub issue labelled with its agent. A task starts when the ones it depends on are merged. If David agrees, a task can instead start stacked on the branch of the task it depends on.

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#4). Workspace root, contracts and core crates | Claude (`critical_code`) | `claude/workspace-skeleton` | root files, `contracts/`, `core/` | C-01 to C-05 | — |
| T2 (#5). Tauri desktop app | Cursor (`general_code`) | `cursor/tauri-desktop-app` | `apps/desktop/` | C-06 to C-09 | T1 |
| T4 (#6). End-to-end smoke test | OpenCode (`tests` chain; Copilot skipped by David's decision) | `opencode/e2e-smoke` | `tests/e2e/` | C-10 | T2 |
| T3 (#7). Windows CI and commands | Claude (`critical_code`, root) | `claude/ci-windows` | `.github/`, `AGENTS.md` "Commands" | C-11, C-12 | T2, T4 |
| T5 (#8). Development guide | Antigravity (`docs`) | `antigravity/dev-guide` | `docs/development.md` | C-13 | T3 |

## Notes

- **T1** writes these root files, so later tasks do not need to touch the root (except the one `Cargo.toml` member T2 adds):
  - `Cargo.toml` with `members = ["contracts", "core"]`. Cargo rejects the member glob `apps/*/src-tauri` while it matches nothing, so T2 adds it (C-06);
  - `pnpm-workspace.yaml` with `apps/*`, `ui/*` and `tests/*`;
  - `LICENSE` (MIT), `.gitignore`, `.gitattributes`, `.editorconfig`;
  - a short `README.md` that links to `docs/development.md`.
- **T2** (#5, PR #12) is stacked on **T1** (#4, PR #11) by David's decision, with at most two stacked PRs. **T4** and **T3** start only after #11 and #12 are merged.
- **T1** touches `contracts/` and `core/`, so its PR gets the `security` label and needs Grok Bot's review.
- **T2** writes the `app_info` command exactly as fixed in C-07. Any other change to a command that uses contract types goes through Claude (decision 0002).
- **T4** delivers the e2e test and its command. **T3** wires that command into CI, because `.github/` is a root folder.
- **T5:** Antigravity is the primary agent, but it is nearly out of quota. The orchestrator applies the `docs` chain when the task starts.
