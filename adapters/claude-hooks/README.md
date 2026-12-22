# colmena-claude-hooks

Claude Code runs `colmena-hook` on each hook. This crate maps the hook JSON to a contract `Event` (C-46, C-47) and prints the `hooks` block for `.claude/settings.json` (C-50).

The IPC send path is T2b. Until then, any invocation other than `print-settings` reads nothing, prints nothing and exits 0.

## print-settings

```text
colmena-hook print-settings
colmena-hook print-settings --events SessionStart,PreToolUse,Stop
```

The command is the absolute path of the running binary, with forward slashes, in double quotes, so it works in `cmd` and in Git Bash.

The block was checked against Claude Code **2.1.352**.
