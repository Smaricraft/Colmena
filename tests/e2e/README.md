# Colmena end-to-end tests

`@colmena/e2e` drives the Colmena desktop release executable with [WebdriverIO](https://webdriver.io/) through [`tauri-driver`](https://v2.tauri.app/develop/tests/webdriver/) and Microsoft Edge WebDriver (`msedgedriver`) on Windows. It is not part of `pnpm test`; run it with `test:e2e`.

## Prerequisites

- Windows 10/11 x64 with Microsoft Edge WebView2 Runtime installed.
- Rust with the MSVC toolchain and Visual Studio Build Tools (Desktop development with C++).
- Node.js 24 and pnpm through Corepack.
- `tauri-driver` installed and on `PATH` (the script also checks `%USERPROFILE%\.cargo\bin`):

  ```powershell
  cargo install tauri-driver --locked
  ```

- Network access to `https://msedgedriver.microsoft.com` the first time a WebView2 version is seen. The script reads the installed WebView2 version from the Windows registry (falling back to the WebView2 install folders) and downloads the matching `msedgedriver.exe`. The binary is cached under `%LOCALAPPDATA%\colmena-e2e\msedgedriver\<version>\` and is never committed.

## Commands

Build the frontend and the release executable first, then run the smoke test:

```powershell
pnpm install --frozen-lockfile
pnpm --filter @colmena/desktop build
pnpm --filter @colmena/desktop tauri build --no-bundle
pnpm --filter @colmena/e2e test:e2e
```

The test starts `tauri-driver` against `target/release/colmena-desktop.exe`, runs `c10_smoke` (title `Colmena`, visible `Colmena v<semver>` heading, then closes the app), and always stops `tauri-driver` when the test finishes or fails.

## CI notes for `windows-latest`

Run `cargo install tauri-driver --locked` once in the job before `pnpm --filter @colmena/e2e test:e2e` (cache the Cargo bin directory if desired). Keep the build steps above in the same order; `test:e2e` must remain its own step, not part of `pnpm test`.
