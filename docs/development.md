# Windows Development Guide

This guide walks through setting up Colmena on Windows 10/11, running the desktop app, using every command in the repository, regenerating contract types, and resolving common setup issues.

Run all commands in **PowerShell** from the repository root unless a step says otherwise.

## 1. Prerequisites (Windows 10/11)

Install each prerequisite below and run its check command. After installing tools that update `PATH`, open a new PowerShell window before running the checks.

### Rust (MSVC toolchain)

Install `rustup`, then select the MSVC toolchain. Inside the repository, `rustup` automatically uses the exact Rust version and components (`rustfmt`, `clippy`) pinned in [`rust-toolchain.toml`](../rust-toolchain.toml).

```powershell
winget install --id Rustlang.Rustup -e
# Open a new PowerShell window, then:
rustup default stable-msvc
```

Check (from the repository root):

```powershell
rustup show active-toolchain
rustc --version
cargo --version
```

`rustup show active-toolchain` should report the `x86_64-pc-windows-msvc` target overridden by `rust-toolchain.toml`.

### Visual Studio 2022 Build Tools

Install the Build Tools with the **Desktop development with C++** workload (`Microsoft.VisualStudio.Workload.VCTools`).

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Check:

```powershell
& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
```

This should print the Visual Studio Build Tools install directory.

### WebView2 Runtime

Windows 11 already includes the Microsoft Edge WebView2 Runtime. On Windows 10 (or if it is missing), install it:

```powershell
winget install --id Microsoft.EdgeWebView2Runtime -e
```

Check:

```powershell
reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv
```

This should print the installed WebView2 version (`pv    REG_SZ    <version>`).

### Node.js 24 LTS

CI runs on Node.js 24. Use the `OpenJS.NodeJS.24` package (not `OpenJS.NodeJS.LTS`, which may point to a newer major release).

```powershell
winget install --id OpenJS.NodeJS.24 -e
```

Check:

```powershell
node --version
```

This should print a `v24.x.x` version. Keep Node.js 24 up to date so it satisfies every package's `engines` range during `pnpm install`.

### pnpm (through Corepack)

The pnpm version is pinned by the `packageManager` field in [`package.json`](../package.json).

```powershell
corepack enable pnpm
```

If `C:\Program Files\nodejs` is not writable (permission error), install the Corepack shims into your user npm directory instead (and ensure `%APPDATA%\npm` is on `PATH`):

```powershell
corepack enable pnpm --install-directory "$env:APPDATA\npm"
```

Check (from the repository root):

```powershell
pnpm --version
```

### Git

Install Git and enable long paths so deep `node_modules` and Cargo paths do not fail on Windows.

```powershell
winget install --id Git.Git -e
git config --global core.longpaths true
```

Check:

```powershell
git --version
git config --global core.longpaths
```

`core.longpaths` should print `true`.

### End-to-end test driver (`tauri-driver` and Edge WebDriver)

End-to-end tests (`@colmena/e2e`) are optional for day-to-day UI/Rust work, and required to run `pnpm --filter @colmena/e2e test:e2e`. Install `tauri-driver` once:

```powershell
cargo install tauri-driver --locked
```

Check:

```powershell
tauri-driver --help
```

`tauri-driver` does not accept `--version`; you can also run `cargo install --list` to confirm the installed version.

**Edge WebDriver (`msedgedriver.exe`):** You do not need to install it manually. Per [`tests/e2e/README.md`](../tests/e2e/README.md), the e2e script:

1. Reads the installed WebView2 version from the Windows registry (falling back to the WebView2 install folders).
2. Downloads the matching `msedgedriver.exe` from `https://msedgedriver.microsoft.com` the first time that WebView2 version is seen (network access is required).
3. Caches the binary under `%LOCALAPPDATA%\colmena-e2e\msedgedriver\<version>\` (never committed).

The script finds `tauri-driver` in `%USERPROFILE%\.cargo\bin` or on `PATH`.

## 2. First run

1. Clone the repository and enter it:

   ```powershell
   git clone https://github.com/Smaricraft/Colmena.git
   cd Colmena
   ```

2. Install JavaScript dependencies from the lockfile:

   ```powershell
   pnpm install --frozen-lockfile
   ```

3. Start the desktop app in development mode:

   ```powershell
   pnpm --filter @colmena/desktop tauri dev
   ```

The first Rust build downloads and compiles crates, so it takes a few minutes. When it finishes, a window titled **Colmena** opens. The home screen shows `Colmena v0.1.0` and two buttons:

- **Open the workspace** opens the early workspace, where agents run in terminals inside the app (feature 016, PR #104).
- **Preview the office and the 3D world (sample data)** opens a read-only showcase of the office and the 3D world filled with sample data (feature 015, PR #96). Nothing in the preview is live.

### Workspace

Press **Open the workspace**. The header has a **Project folder** field, **Open**, and **Back** (returns to the home screen). The note on the screen reads: `Early version: agents run in terminals here. Tasks, worktrees and the live office come later.`

1. Type an absolute folder path and press **Open**, or press Enter in the field. Surrounding spaces and one pair of double quotes (as in Explorer's **Copy as path**) are accepted. On success the field is replaced with the canonical path, and that path is filled in the next time you open the workspace. On failure the screen shows `Folder not found` or `Not a folder`.
2. Until a folder is open, the screen shows `Open a project folder to start agents.` After a successful open with no sessions yet, it shows `No agents yet. Use New agent.`
3. Press **New agent** and choose **Claude Code**, **Grok Build**, **OpenCode**, or **PowerShell**. Each choice starts that preset's program. Claude Code, Grok Build and OpenCode must be installed and found on `PATH`. PowerShell starts from the Windows system folder. If a program is missing, the screen shows `<Label> was not found on PATH. Install it, or start it from PowerShell.`
4. Select a session in the roster on the left to see its terminal on the right. Type in the terminal as in a normal console. Resizing the window resizes the terminal. An ended session keeps its output on screen.
5. **Stop** appears while the selected session is running. It ends the process and keeps the session in the roster as ended. **Remove** on a running session is replaced by **Confirm remove** and **Cancel**. On an ended session, **Remove** takes effect at once. Removing the selected session clears the terminal area.
6. **Back** returns to the home screen. Sessions keep running until you stop or remove them, or until you close the app. Closing the window shuts down remaining sessions.

Limits that the current code enforces:

- At most 16 terminals can run at once. A further start shows `Too many running terminals (16). Stop one first.`
- At most 16 ended sessions are kept. When a 17th session ends, the oldest ended session disappears from the roster.
- After you leave the workspace with **Back** and open it again, press **Open** before **New agent** is enabled. Existing sessions still appear in the roster.
- The workspace never writes to the project folder by itself.

The Windows manual check **C-179** (open a real folder, start PowerShell and Claude Code, type, resize, stop, remove, close the app, and confirm in Task Manager that no leftover process remains) has not been recorded as run.

### Preview

Press **Preview the office and the 3D world (sample data)**. The preview shows the banner `Preview with sample data. Nothing here is real yet.`, the tabs **Office** and **3D world**, and **Back** to the home screen. The preview does not start agents and does not open a project folder.

## 3. Commands

Run these commands in **PowerShell** from the repository root. Git Bash can break the `pnpm` path, so prefer PowerShell (or `pwsh`).

The list below matches the `Commands` section of [`AGENTS.md`](../AGENTS.md) and the CI order in [`.github/workflows/ci.yml`](../.github/workflows/ci.yml):

| Command | What it does |
| --- | --- |
| `pnpm install --frozen-lockfile` | Installs JavaScript workspace dependencies strictly from `pnpm-lock.yaml`. |
| `pnpm --filter @colmena/desktop build` | Type-checks and builds the desktop frontend into `apps/desktop/dist/` (required before Rust builds/tests of `colmena-desktop`). |
| `cargo fmt --all --check` | Checks that all Rust code follows `rustfmt` formatting without modifying files. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Runs Clippy on every Rust target and fails on any warning. |
| `cargo test --workspace` | Runs all Rust unit and integration tests, including contract drift and capability baseline checks. |
| `pnpm lint` | Runs ESLint and `tsc --noEmit` across every workspace package that defines a `lint` script. |
| `pnpm test` | Runs Vitest across every workspace package that defines a `test` script (does not run e2e tests). |
| `pnpm --filter @colmena/desktop tauri build --no-bundle` | Builds the release desktop executable (`target/release/colmena-desktop.exe`) without creating an installer bundle. |
| `cargo install tauri-driver --locked` | One-time installation of `tauri-driver` for Windows end-to-end tests. |
| `pnpm --filter @colmena/e2e test:e2e` | Runs the WebdriverIO smoke test (`c10_smoke`) against `target/release/colmena-desktop.exe` using `tauri-driver` and `msedgedriver`. |

Additional commands from [`AGENTS.md`](../AGENTS.md):

| Command | What it does |
| --- | --- |
| `cargo build --workspace` | Builds every Rust crate without the Tauri bundle step. |
| `pnpm --filter @colmena/desktop tauri dev` | Starts the desktop app in development mode with live reload. |
| `cargo run -p colmena-contracts --example export_ts` | Regenerates the TypeScript contract types in `contracts/generated/ts/` and the JSON Schema files in `contracts/schema/`. |

## 4. Regenerating contract types and JSON Schema

Shared contract types live in Rust inside `contracts/` (`colmena-contracts`), which is the single source of truth ([decision 0002](decisions/0002-contracts-generated-from-rust.md)). Only Claude modifies `contracts/`. TypeScript in `contracts/generated/ts/` and JSON Schema in `contracts/schema/` are generated from those types (PR #22).

Never edit files under `contracts/generated/ts/` or `contracts/schema/` by hand. After changing a contract type:

1. Regenerate the TypeScript files and the JSON Schema from the repository root:

   ```powershell
   cargo run -p colmena-contracts --example export_ts
   ```

   The same command writes both folders. If you add a new exported type, also register it in `render()` inside `contracts/src/ts_export.rs` (see [`contracts/README.md`](../contracts/README.md)).

2. Verify that the generated files match the Rust definitions:

   ```powershell
   cargo test -p colmena-contracts
   ```

   The tests `c04_generated_ts_is_up_to_date` and `c19_generated_schema_is_up_to_date` (also run by `cargo test --workspace`) fail if the committed files are out of date. `c18_no_orphan_ts_files` and `c19_generated_schema_is_up_to_date` also fail if a generated folder contains a file that no type produces.

3. Commit the regenerated files together with the Rust changes.

## 5. Troubleshooting

### `cargo` or `pnpm` not found (`PATH`)

- Close and reopen PowerShell after installing `rustup`, Node.js, or Corepack so `PATH` refreshes.
- Confirm both directories are on your user `PATH`:
  - `%USERPROFILE%\.cargo\bin` (for `cargo`, `rustc`, `rustup`, and `tauri-driver`).
  - `%APPDATA%\npm` (if you enabled Corepack with `--install-directory "$env:APPDATA\npm"`).
- Check which executable PowerShell resolves:

  ```powershell
  where.exe cargo
  where.exe pnpm
  ```

### `link.exe` missing

- Rust on MSVC requires the C++ linker from Visual Studio 2022 Build Tools. Install or modify Visual Studio 2022 Build Tools to include the **Desktop development with C++** workload (`Microsoft.VisualStudio.Workload.VCTools`) using the command in [Prerequisites](#visual-studio-2022-build-tools).
- Verify the workload is detected with the `vswhere.exe` check above.
- Confirm Rust is using the MSVC toolchain (`rustup show active-toolchain` should include `pc-windows-msvc`).

### Long paths

- Errors mentioning "Filename too long" or missing deeply nested files usually mean Windows path length limits were hit.
- Run `git config --global core.longpaths true`.
- If builds still hit path limits, clone the repository into a shorter directory (for example, `C:\src\Colmena`).

### e2e driver version mismatch

- When WebView2 updates, `msedgedriver.exe` must match the installed WebView2 version. Each version is cached separately under `%LOCALAPPDATA%\colmena-e2e\msedgedriver\<version>\`.
- If a download was interrupted or a cached driver fails with a version mismatch, delete `%LOCALAPPDATA%\colmena-e2e\msedgedriver\` and re-run `pnpm --filter @colmena/e2e test:e2e` with network access to `https://msedgedriver.microsoft.com`.
- Check the detected WebView2 version with the `reg query` command in [Prerequisites](#webview2-runtime). If `msedgedriver.microsoft.com` returns HTTP 404 for a brand-new or preview WebView2 build, wait for Microsoft to publish the matching driver.

### e2e test fails with `DevToolsActivePort file doesn't exist` in an elevated shell

- When WebView2 Runtime 150 or later runs from an elevated (administrator) shell, it ignores `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, the only channel `msedgedriver` uses to turn on remote debugging. `msedgedriver` cannot connect and `pnpm --filter @colmena/e2e test:e2e` fails with `DevToolsActivePort file doesn't exist`.
- Run the e2e test from a normal, non-elevated PowerShell window.
- If an elevated shell is unavoidable, set the same HKLM policy that CI sets, scoped to `colmena-desktop.exe`. Run this in an administrator PowerShell:

  ```powershell
  reg add "HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments" /v "colmena-desktop.exe" /t REG_SZ /d "--remote-debugging-port=0 --enable-automation" /f
  ```

- Remove the policy value when you no longer need it:

  ```powershell
  reg delete "HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments" /v "colmena-desktop.exe" /f
  ```
