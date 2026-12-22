# 0005: ConPTY through portable-pty, with a Job Object per session

- **Status:** Accepted
- **Date:** 2026-12-22
- **Owner:** Claude (orchestrator)

## Context

Feature 014 runs Claude Code and a plain shell inside the app. On Windows that needs a pseudoconsole (ConPTY). The core (decision 0001) owns processes and PTYs, and it is Claude-only critical code, so whatever we pick must be small to review and cheap in Claude's quota.

The options:

1. **Write our own ConPTY wrapper** over `windows-sys`: full control, but a lot of `unsafe` Win32 code in critical core, with pipe, attribute-list and handle lifetimes to get right.
2. **Use `portable-pty`** (from the WezTerm project, version 0.9): widely used, covers ConPTY and Unix PTYs, and is maintained. Its Windows `kill` only ends the direct child, though.
3. **Use a crate that also emulates the terminal** in Rust: more than we need, because xterm.js already does the emulation in the webview.

## Decision

- **Use `portable-pty`,** behind a small internal trait in `colmena_core::pty`, so it can be replaced without changing the module's public API.
- **Raw command lines:** on Windows, `PtySpec.raw_args` passes a command line tail verbatim, for `cmd.exe /d /s /c` (feature 014, C-135, C-142). If `portable-pty` cannot do that, the internal trait's Windows implementation creates that process itself.
- **Add our own Job Object** with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` for each session on Windows, so `kill` and app shutdown end the whole process tree. The small window before the child is assigned to the job is accepted and documented in the code.
- **Handle ConPTY's known quirks in our code,** with tests: keep draining output while the pseudoconsole closes, and wait on the process before closing so the last output is not lost (feature 014, C-138).
- **Use the ConPTY that ships with Windows.** Shipping a newer `conpty.dll` with the app, as WezTerm does, stays open if Windows 10's version proves too weak in the manual check (C-153).

## Consequences

- One more dependency in the core, plus `windows-sys` features for job objects. Each new dependency is listed in the PR, as AGENTS.md asks.
- Terminal emulation stays in the webview (xterm.js). The core moves bytes only and never parses them.
- Tests on Windows search the output for marker text, and never compare exact bytes, because ConPTY redraws and adds its own control sequences.
