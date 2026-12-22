# Feature 014: plan

## Approach

1. **Core first.** T1 (terminals) and T2 (diff) are separate PRs in `core/`, both Claude-only and both with Grok Bot's security review. T1 is the riskier one, because ConPTY on Windows 10 has known quirks (decision 0005), so it lands first.
2. **The launcher builds a command instead of starting a window.** T3 is a small change to feature 007's launcher: the same rules, a new output. The console path keeps working through it.
3. **The UI parts are presentational.** T4 adds `TerminalView`, `ChatPanel`, the diff parser and view, and two more slots on `AgentPanel`. It needs nothing from the core, so it can run at once, in parallel with T1 and T2.
4. **The app wiring is split.** T5a wires terminals, which is what the v1 gate needs. T5b wires chat and diff afterwards.
5. **End-to-end last.** T6 drives the whole flow with fake agents.

## Key choices

- **`portable-pty` behind an internal trait,** plus our own Job Object per session for killing process trees. See decision 0005.
- **The buffer lives in the core,** so a reopened panel replays the scrollback without the webview keeping anything.
- **Raw bytes over the Tauri channel,** with a one-byte frame tag, so terminal output does not grow four times as a JSON array.
- **Overflow drops the subscriber, never data in the reader.** The UI recovers with a fresh replay.
- **Diff runs in the core,** because it runs git inside a repository whose config may be hostile, and feature 004's `WorktreeManager` already owns those rules.
- **Only Windows PowerShell from the system folder** as the shell. Nothing is resolved from `PATH`, so a planted `powershell.exe` in a worktree cannot be picked up.

## Risks

| Risk | Mitigation |
| --- | --- |
| `ClosePseudoConsole` hangs if output is not drained (older Windows 10) | C-138: the reader keeps draining while the console closes. |
| Last output lost when the child exits | C-138: wait on the process, close the console, then read until the pipe ends. Test `c138_last_output_not_lost`. |
| Grandchildren survive `kill` | C-135, C-138: Job Object with kill-on-close. Test `c138_kill_ends_grandchildren`. |
| A flood of output freezes the UI | C-137 batching and bounded queues; C-143 flow control with xterm's write callback. |
| Replay starts inside a line or a UTF-8 character | C-137 buffer cut rules. |
| `.cmd` shims and quoting | C-135 `raw_args` and C-142: `cmd.exe /d /s /c` from the system folder, with feature 007's `UnsafeArgument` check, tested with a real `.cmd` in a path with a space. |
| ConPTY stalls at start until its cursor query is answered | C-137: the core answers it while no screen is attached. |
| Replayed queries make xterm send stray input | C-143: input is dropped while a replay is written. |
| Hostile repo config runs programs during diff | C-140: fsmonitor off, no external diff, no text converters, with tests that would see the program run. Clean filters are an accepted gap (spec, "Trust model"). |
| Diff fights the agent for the index lock | C-140: `GIT_OPTIONAL_LOCKS=0`. |
| Behaviour change: Claude Code now ends with the app | Written in the spec summary. C-148 keeps a console fallback until C-153 passes. |
