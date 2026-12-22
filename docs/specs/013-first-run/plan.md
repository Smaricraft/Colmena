# Feature 013: plan

## Where the code goes

```
ui/office/src/components/
  FirstRunWizard.tsx    + CSS + test file   (C-127, T1)
  DisconnectDialog.tsx  + CSS + test file   (C-128, T1)
core/src/tasks/         TaskRegistry::forget (C-129, T2)
apps/desktop/src-tauri/ settings.json, six commands, dialog plugin from Rust (C-130, C-131, T3)
apps/desktop/src/       first-run flow, Projects menu (C-132, T3)
tests/e2e/              c133 (T4)
```

## Why `forget` is in the core

The task file and its backups belong to the registry (feature 007). Deleting them from the app would duplicate the registry's knowledge of where its files are and how its backups are named. A small core function keeps that knowledge in one place, and its refusal rules (read-only, active tasks) make it impossible for the app to forget a project while worktrees still exist.

## Order of a disconnect

```
stop agents ──► remove each Active task (no force)
                  ├─ any failed ──► keep the task file, report, project stays connected
                  └─ none left  ──► forget ──► remove from settings ──► close registry
```

With active tasks, the dialog only allows disconnecting when "remove worktrees" is checked, because `forget` refuses while tasks are active. Without active tasks, forget runs right away.

## The folder picker

Feature 006 kept a free text field and no native dialog, because a dialog adds a plugin and its permission. For a newcomer, typing a path is a real barrier, so 013 adds `tauri-plugin-dialog`, but calls it only from Rust, in a `pick_folder` command. The webview gets the command's permission, not the plugin's `dialog:allow-open`, which would let it open any kind of dialog. The picked path is still checked by `project_check`, exactly like a typed one.

## Assignments

- T1 goes to Grok Bot: it is presentational, and T3, which needs it, waits on features 006, 007 and 009 anyway. If Cursor is free first, it can take T1.
- T4 goes to OpenCode, because Copilot is skipped by David's instruction of 2026-12-21.
