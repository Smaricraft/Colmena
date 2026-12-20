# Feature 001: Tauri 2 skeleton on Windows

- **Status:** Ready
- **Stories:** US-14
- **Decisions:** 0002 (contracts generated from Rust). Decision 0001 (local IPC channel) is not part of this feature.

## Summary

An empty Colmena desktop app that builds, lints, tests and opens on Windows, with the folder layout from `AGENTS.md` ("Code modules"). It proves the three paths every later feature needs:

- Rust core → Tauri command → React UI;
- Rust contract types → generated TypeScript;
- the built app under an end-to-end test in CI.

No product features: no event bus, no agents, no worktrees.

## User scenario

A contributor (human or AI) clones the repo on Windows 10 or 11 and installs the documented prerequisites. One command opens a window titled "Colmena" that shows "Colmena v0.1.0". The same checks run on every pull request in CI.

## Acceptance criteria

Each criterion belongs to exactly one task (see `tasks.md`). Every criterion needs a test or check whose name or comment contains its id. The only exception is C-13, which is documentation and is checked by the reviewer on a clean clone.

Every task must also leave the whole workspace green. Lint and tests of the code it touches must pass (definition of done in `AGENTS.md`).

### T1: workspace, contracts and core

- **C-01:** The root `Cargo.toml` defines a Cargo workspace with members `contracts` and `core` (Cargo rejects the member glob `apps/*/src-tauri` while it matches nothing), and a shared `[workspace.package]` version `0.1.0`. `rust-toolchain.toml` pins one specific stable Rust version with `rustfmt` and `clippy`. `cargo build -p colmena-contracts -p colmena-core` succeeds on Windows 10/11 x64 (MSVC).
- **C-02:** The root `package.json` (with `packageManager` pinning pnpm) and `pnpm-workspace.yaml` define a pnpm workspace with `apps/*`, `ui/*` and `tests/*`. The root scripts `lint` and `test` run the same script in every package (`pnpm -r`). `.gitattributes` forces `eol=lf` for text files, so generated files are byte-identical on Windows. `pnpm install --frozen-lockfile` succeeds on a clean clone.
- **C-03:** The crate `colmena-core` (`core/`) exposes `pub fn app_info() -> colmena_contracts::AppInfo`, returning the name `"Colmena"` and the workspace version. A unit test checks both values.
- **C-04:** The crate `colmena-contracts` (`contracts/`) defines `AppInfo { name: String, version: String }` with `serde`, and generates `contracts/generated/ts/AppInfo.ts` with `ts-rs` (decision 0002). A test regenerates the TypeScript and fails if the committed file differs. JSON Schema generation is deferred to feature 002 (contracts v1).
- **C-05:** `cargo fmt --all --check` and `cargo clippy -p colmena-contracts -p colmena-core --all-targets -- -D warnings` pass.

### T2: desktop app

- **C-06:** `apps/desktop/` is the pnpm package `@colmena/desktop` (React, Vite, strict TypeScript) and `apps/desktop/src-tauri/` is the crate `colmena-desktop` (Tauri 2). Both `tauri.conf.json` and `index.html` set the title to "Colmena". The window's minimum size is 1024×640. Windows icons, including `icons/icon.ico`, are present. T2 adds `"apps/*/src-tauri"` to the members of the root `Cargo.toml`, the one root change the orchestrator allows in this task. A Vitest test (`c06_…`) reads `tauri.conf.json` and `index.html` and checks title and minimum size. The PR includes a screenshot of `pnpm --filter @colmena/desktop tauri dev` on Windows.
- **C-07:** The Tauri command `app_info` returns `colmena_core::app_info()`. Its signature is fixed by Claude under decision 0002: `#[tauri::command] fn app_info() -> colmena_contracts::AppInfo`. T2 writes it exactly like that, and any other change to it needs Claude. The React UI calls it on start and shows `Colmena v<version>`, using the generated `AppInfo` type. Tests: a Rust unit test of the command, and a Vitest test of the component with a mocked `invoke`.
- **C-08:** Security baseline:
  - the capability file under `src-tauri/capabilities/` grants only `app_info` and the core window permissions it needs;
  - no shell, filesystem or HTTP plugin is enabled;
  - a restrictive Content Security Policy is set, with no remote scripts.

  A Rust test `c08_capabilities_minimal` parses the capability file and fails if it grants anything else.
- **C-09:** After the frontend is built (`pnpm --filter @colmena/desktop build`, so `frontendDist` exists), these pass on Windows:
  - `cargo build --workspace`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - `cargo test --workspace`;
  - `pnpm lint`, which runs ESLint and `tsc --noEmit`;
  - `pnpm test`, which runs Vitest;
  - `pnpm --filter @colmena/desktop tauri build --no-bundle`, which produces a release executable.

### T4: end-to-end

- **C-10:** `tests/e2e/` is the pnpm package `@colmena/e2e`, using WebdriverIO with `tauri-driver` on Windows. Its `test:e2e` script starts the release executable from C-09 and runs `c10_smoke`. That test checks that the document title is "Colmena" and that the text `Colmena v` followed by a version is visible, then closes the app.

### T3: CI and commands

- **C-11:** `.github/workflows/ci.yml` runs on `windows-latest` for every pull request to `master` and every push to it. It caches Cargo and the pnpm store, and runs in this order:
  1. `pnpm install --frozen-lockfile`;
  2. frontend build;
  3. `cargo fmt --check`;
  4. clippy;
  5. `cargo test --workspace`, which includes the C-04 drift test and C-08;
  6. `pnpm lint`;
  7. `pnpm test`;
  8. `tauri build --no-bundle`;
  9. `pnpm --filter @colmena/e2e test:e2e`.

  Evidence: a green run on the T3 pull request.
- **C-12:** The "Commands" section of `AGENTS.md` lists the exact commands from C-01 to C-11, in the order CI runs them.

### T5: development guide

- **C-13:** `docs/development.md` covers two things:
  - The Windows prerequisites:
    - Rust through `rustup` with the MSVC target;
    - Visual Studio Build Tools with "Desktop development with C++";
    - WebView2;
    - Node.js 24 LTS;
    - pnpm through Corepack;
    - `git config --global core.longpaths true`.
  - The commands from `AGENTS.md`, with what each one does.

  The root `README.md` links to it. The reviewer checks it by following it on a clean clone.

## Out of scope

- Event bus, IPC channel (decision 0001), agents, worktrees, MCP.
- Installers and code signing (`tauri build` with bundling).
- macOS and Linux CI.
- A shared Cargo target folder across worktrees (pending decision).
- JSON Schema generation (feature 002).
