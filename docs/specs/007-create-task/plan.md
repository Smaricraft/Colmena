# Feature 007: plan

## Layout

```
core/src/tasks/mod.rs                    TaskRegistry, TaskRecord, Lifecycle, TaskError (C-79 to C-83)
core/src/tasks/store.rs                  JSON file, atomic write, corrupt-file backup (C-79)
core/src/tasks/slug.rs                   slug from title, suffixes (C-80)
adapters/claude-hooks/launcher/          crate colmena-claude-launcher (C-84, C-85)
adapters/claude-hooks/src/settings.rs    hooks block, in a new library target of colmena-claude-hooks, shared by print-settings and the launcher
apps/desktop/src-tauri/                  registries, run state, task_* commands (C-86, C-87)
apps/desktop/src/                        tasks panel (C-88)
tests/e2e/                               c89_task_with_fake_agent (C-89)
```

## Technical choices

- **Registry in the core.** Tasks feed features 009, 010 and 011, and `src-tauri` must stay thin, so the registry belongs in the core. Its scope is kept narrow, to save Claude quota and keep the security review light:
  - records, slugs, the file, reconcile and events;
  - no processes. All git safety stays in feature 004's `WorktreeManager`.
- **Lifecycle, not run state, on disk.** Agents can outlive a crashed app (the known gap in feature 006), so a stored "running" could be false after a restart. The run state lives only in the app's memory.
- **Tombstones.** Removed tasks stay in the file, so a slug and its task id are never reused. Events stored later by feature 011 then always point to one task. At about 300 bytes per record, the 1 MiB cap holds thousands of tasks. Pruning tombstones can come later if it is ever needed.
- **`--settings`, not the user's files.** Claude Code 2.1 accepts `--settings <file-or-json>` (checked with `claude --help` on 2026-12-22). Colmena writes only its own file in app data. Whether hooks from `--settings` are merged with the user's hooks, or replace them, is part of the manual check C-90. The duplicate check in C-84 avoids double events in the common case either way.
- **`COLMENA_TASK` through the environment.** Hooks run as child processes of Claude Code and inherit its environment. That is more reliable than guessing the task from `cwd`, which C-46 says is not always the worktree root.
- **Launcher crate.** It is separate from the hook crate, so the hook keeps its small dependency list and its fast start. The launcher reuses the program lookup and the tree kill from `colmena-acp` instead of copying them.
- **Console window.** This is a stopgap until feature 014's terminal panel (moved there from 009 when spec 009 was written). The PRD's v1 gate ("no external terminal") is met only once 014 lands.

## Root and workspace

- **T1:** no root change. `core/` is already a member.
- **T2:** the T2 issue grants it one line in the root `Cargo.toml`, adding `"adapters/claude-hooks/launcher"` to `members`. This is the same kind of exception as features 005 and 006.

## Ownership and security

- **T1** is core code, owned by Claude (`critical_code`). Its PR gets the `security` label and Grok Bot's review, because it reads a file the user could edit and drives git through feature 004.
- **T2** is Grok Build's, on the `general_code` chain, skipping Cursor on a quota failure. Its PR needs the `security` label and Grok Bot's review, because it starts processes and reads the user's settings files.
- **T3** is Cursor's, on the `ui` chain. It runs after T2 rather than in parallel, because Grok Build and Cursor share the `x_subscription` pool. If Cursor is out of quota, OpenCode takes it.
- **T4** is OpenCode's. Copilot is skipped for e2e tests by David's instruction of 2026-12-21.
