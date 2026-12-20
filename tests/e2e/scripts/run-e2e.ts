import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { existsSync } from "node:fs";
import net from "node:net";
import { homedir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { ensureMsEdgeDriver } from "./msedgedriver.ts";

const packageDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = path.resolve(packageDir, "..", "..");
const appBinary = path.join(repoRoot, "target", "release", "colmena-desktop.exe");
const host = "127.0.0.1";
const port = 4444;

function resolveTauriDriver(): string {
  const override = process.env["TAURI_DRIVER"];
  if (override && existsSync(override)) return override;

  const executableNames =
    process.platform === "win32" ? ["tauri-driver.exe", "tauri-driver.cmd", "tauri-driver.bat"] : ["tauri-driver"];
  const cargoBin = path.join(homedir(), ".cargo", "bin");
  for (const name of executableNames) {
    const candidate = path.join(cargoBin, name);
    if (existsSync(candidate)) return candidate;
  }

  for (const dir of (process.env["PATH"] ?? "").split(path.delimiter)) {
    if (!dir) continue;
    for (const name of executableNames) {
      const candidate = path.join(dir, name);
      if (existsSync(candidate)) return candidate;
    }
  }

  throw new Error("tauri-driver was not found. Install it with: cargo install tauri-driver --locked");
}

function waitForPort(hostname: string, portNumber: number, driver: ChildProcess, timeoutMs = 30_000): Promise<void> {
  return new Promise((resolve, reject) => {
    const deadline = Date.now() + timeoutMs;
    let settled = false;

    const cleanup = () => {
      driver.removeListener("exit", onExit);
      driver.removeListener("error", onError);
    };
    const succeed = () => {
      if (settled) return;
      settled = true;
      cleanup();
      resolve();
    };
    const fail = (error: Error) => {
      if (settled) return;
      settled = true;
      cleanup();
      reject(error);
    };
    const onExit = (code: number | null, signal: NodeJS.Signals | null) => {
      fail(new Error(`tauri-driver exited before accepting connections (code ${String(code)}, signal ${String(signal)}).`));
    };
    const onError = (error: Error) => {
      fail(new Error(`Failed to start tauri-driver: ${error.message}`));
    };

    driver.once("exit", onExit);
    driver.once("error", onError);

    const attempt = () => {
      if (settled) return;
      if (driver.exitCode !== null) {
        onExit(driver.exitCode, null);
        return;
      }
      const socket = net.connect({ host: hostname, port: portNumber });
      socket.setTimeout(1_000);
      const retry = () => {
        socket.destroy();
        if (settled) return;
        if (Date.now() >= deadline) {
          fail(new Error(`Timed out waiting for tauri-driver on ${hostname}:${portNumber}.`));
          return;
        }
        setTimeout(attempt, 200);
      };
      socket.once("connect", () => {
        socket.destroy();
        succeed();
      });
      socket.once("timeout", retry);
      socket.once("error", retry);
    };

    attempt();
  });
}

function stopProcessTree(child: ChildProcess | null | undefined): void {
  if (!child || child.pid === undefined || child.exitCode !== null) return;
  if (process.platform === "win32") {
    spawnSync("taskkill.exe", ["/pid", String(child.pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true,
    });
  } else {
    child.kill("SIGTERM");
  }
}

function runWdio(): Promise<number> {
  return new Promise((resolve, reject) => {
    const wdioBin = path.join(packageDir, "node_modules", "@wdio", "cli", "bin", "wdio.js");
    const child = spawn(process.execPath, [wdioBin, "run", "wdio.conf.ts"], {
      cwd: packageDir,
      stdio: "inherit",
      windowsHide: true,
    });
    activeWdio = child;
    child.once("error", (error) => {
      activeWdio = null;
      reject(new Error(`Failed to start WebdriverIO: ${error.message}`));
    });
    child.once("exit", (code, signal) => {
      activeWdio = null;
      if (code !== null) {
        resolve(code);
        return;
      }
      reject(new Error(`WebdriverIO exited without a status code (signal ${String(signal)}).`));
    });
  });
}

let activeDriver: ChildProcess | null = null;
let activeWdio: ChildProcess | null = null;

function cleanup(): void {
  stopProcessTree(activeWdio);
  stopProcessTree(activeDriver);
  activeWdio = null;
  activeDriver = null;
}

async function main(): Promise<void> {
  if (process.platform !== "win32") {
    throw new Error("The Colmena e2e suite uses tauri-driver with Microsoft Edge WebDriver and runs on Windows only.");
  }
  if (!existsSync(appBinary)) {
    throw new Error(
      `Release executable not found at ${appBinary}. Build it first with ` +
        "`pnpm --filter @colmena/desktop build` and `pnpm --filter @colmena/desktop tauri build --no-bundle`.",
    );
  }

  const tauriDriverBin = resolveTauriDriver();
  const msEdgeDriver = await ensureMsEdgeDriver();
  console.log(`App binary: ${appBinary}`);
  console.log(`tauri-driver: ${tauriDriverBin}`);
  console.log(`msedgedriver: ${msEdgeDriver}`);

  process.once("exit", cleanup);
  for (const signal of ["SIGINT", "SIGTERM", "SIGBREAK"] as const) {
    process.on(signal, () => {
      cleanup();
      process.exit(1);
    });
  }

  let exitCode = 1;
  try {
    activeDriver = spawn(tauriDriverBin, ["--port", String(port), "--native-driver", msEdgeDriver], {
      stdio: ["ignore", "inherit", "inherit"],
      windowsHide: true,
    });
    await waitForPort(host, port, activeDriver);
    exitCode = await runWdio();
  } finally {
    cleanup();
  }

  if (exitCode !== 0) {
    process.exitCode = exitCode;
  }
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
