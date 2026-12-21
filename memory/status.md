# Project status

One line per event, newest first. The orchestrator writes it; agents add their own line when they finish a task.

| Date and time | Who | What |
| --- | --- | --- |
| 2026-12-21 | antigravity | Branch `antigravity/dev-guide` (#8): Windows development guide in `docs/development.md` (C-13); checked prerequisites, `pnpm install --frozen-lockfile`, frontend build, `cargo fmt`, `cargo clippy`, `cargo test --workspace`, `pnpm lint`, and `pnpm test`. |
| 2026-12-21 | claude (worker) | Branch `claude/ci-windows` (#7): Windows CI workflow (C-11) and the AGENTS.md "Commands" section (C-12); stale root `Cargo.toml` comment removed. |
| 2026-12-21 | opencode | Branch `opencode/e2e-smoke` (#6): `@colmena/e2e` WebdriverIO + `tauri-driver` + msedgedriver smoke test (`c10_smoke`, C-10) green locally; root `pnpm-workspace.yaml` `allowBuilds` exception granted by the orchestrator. |
| 2026-12-20 | cursor | Branch `cursor/tauri-desktop-app` (#5): `@colmena/desktop` Tauri 2 shell with `app_info`, minimal capabilities, C-06 to C-09 green locally. |
| 2026-12-18 | claude (developer) | Branch `claude/workspace-skeleton` (#4): Cargo and pnpm workspaces, pinned toolchain, `colmena-contracts` with `AppInfo` and generated TS, `colmena-core::app_info()`. C-01 to C-05 green locally. `apps/*/src-tauri` member waits for T2 (Cargo rejects an empty glob). |
| 2026-12-18 | claude (worker) | CLAUDE.md: orchestrator plans and delegates; one AI and branch per task. |
| 2026-12-18 | claude (orchestrator) | v1 started: PRD, user profiles and stories, and spec 001 (Tauri skeleton, C-01 to C-13, tasks T1 to T5) on `claude/v1-prd-and-skeleton-spec`. |
| 2026-12-18 | claude (orchestrator) | Branch `claude/initial-structure`: subagents in `.claude/agents/`, module table and root/lockfile, tests, issues and security review rules in `AGENTS.md`, decisions 0001 and 0002. |
| 2026-12-18 | david | Repository docs and agent configuration translated to English; agents still reply to David in Spanish. |
| 2026-12-18 | claude (orchestrator) | Moved subagents from `agentes/claude/` to `.claude/agents/`. Sent David a proposed structure and improvements; no code yet. |
