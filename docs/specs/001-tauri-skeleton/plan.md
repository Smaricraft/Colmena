# Feature 001: plan

## Layout after this feature

```
Cargo.toml                 workspace: contracts, core (T1); apps/*/src-tauri (T2)
rust-toolchain.toml        pinned stable version, components rustfmt + clippy
package.json               private root, packageManager pnpm, scripts lint/test
pnpm-workspace.yaml        apps/*, ui/*, tests/*
.gitignore  .gitattributes  .editorconfig  LICENSE (MIT)  README.md
.github/workflows/ci.yml   windows-latest
contracts/                 crate colmena-contracts + generated/ts/AppInfo.ts
core/                      crate colmena-core
apps/desktop/              package @colmena/desktop (React + Vite + TS)
apps/desktop/src-tauri/    crate colmena-desktop (Tauri 2)
tests/e2e/                 WebdriverIO + tauri-driver smoke test
docs/development.md
```

## Technical choices

- **Rust:** edition 2021, one specific stable version pinned in `rust-toolchain.toml`. Workspace-level `[workspace.package]` version `0.1.0` shared by every crate.
- **TypeScript:** React 19, Vite, TypeScript strict, ESLint flat config, Vitest with jsdom. `@tauri-apps/api` v2 for `invoke`.
- **Contracts → TS:** `ts-rs` with `#[ts(export, export_to = ...)]`; the drift check is a Rust test that renders the type and compares with the committed file.
- **Tauri:** v2, one window, capabilities file under `src-tauri/capabilities/` with only what `app_info` needs. No plugins.
- **E2E:** `tauri-driver` with Microsoft Edge WebDriver matching the installed WebView2, run against the `--no-bundle` release build.
- **CI:** one Windows job is enough for v1. `Swatinem/rust-cache` for Cargo, pnpm store cache through `actions/setup-node`.

## Ownership (from `AGENTS.md`)

| Folder | Owner |
| --- | --- |
| Root files, `.github/` | Claude |
| `contracts/`, `core/` | Claude |
| `apps/desktop/` | Cursor |
| `tests/e2e/` | OpenCode (Copilot skipped for #6 by David's decision) |
| `docs/development.md` | Antigravity (docs chain) |

## Risks

- **Toolchain on the dev machine:** Rust, MSVC Build Tools and pnpm must be installed before any task can check its criteria locally.
- **WebView2 vs Edge WebDriver versions** can drift in CI; pin the driver to the runner's WebView2 version at run time.
- **Long paths:** worktrees plus `node_modules` and `target/` can exceed 260 characters; `core.longpaths` and short worktree paths are required.
