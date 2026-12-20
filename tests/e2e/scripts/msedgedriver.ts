import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import path from "node:path";

const WEBVIEW2_CLIENT_KEY = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const MSEDGEDRIVER_BASE_URL = "https://msedgedriver.microsoft.com";
const VERSION_PATTERN = /^\d+\.\d+\.\d+\.\d+$/;

function runRegistryQuery(key: string): string | null {
  try {
    const output = execFileSync("reg.exe", ["query", key, "/v", "pv"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      windowsHide: true,
    });
    const match = output.match(/pv\s+REG_SZ\s+(\d+\.\d+\.\d+\.\d+)/i);
    return match?.[1] ?? null;
  } catch {
    return null;
  }
}

function compareVersions(a: string, b: string): number {
  const partsA = a.split(".").map(Number);
  const partsB = b.split(".").map(Number);
  for (let index = 0; index < Math.max(partsA.length, partsB.length); index += 1) {
    const diff = (partsA[index] ?? 0) - (partsB[index] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

function versionFromInstallDirectories(): string | null {
  const localAppData = process.env["LOCALAPPDATA"] ?? path.join(homedir(), "AppData", "Local");
  const roots = [
    path.join(process.env["ProgramFiles(x86)"] ?? "C:\\Program Files (x86)", "Microsoft", "EdgeWebView", "Application"),
    path.join(process.env["ProgramFiles"] ?? "C:\\Program Files", "Microsoft", "EdgeWebView", "Application"),
    path.join(localAppData, "Microsoft", "EdgeWebView", "Application"),
  ];
  const versions = new Set<string>();
  for (const root of roots) {
    if (!existsSync(root)) continue;
    for (const entry of readdirSync(root, { withFileTypes: true })) {
      if (entry.isDirectory() && VERSION_PATTERN.test(entry.name)) {
        versions.add(entry.name);
      }
    }
  }
  return [...versions].sort(compareVersions).at(-1) ?? null;
}

function getWebView2Version(): string {
  const clientKeys = [
    `HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\${WEBVIEW2_CLIENT_KEY}`,
    `HKLM\\SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\${WEBVIEW2_CLIENT_KEY}`,
    `HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\${WEBVIEW2_CLIENT_KEY}`,
  ];
  for (const key of clientKeys) {
    const version = runRegistryQuery(key);
    if (version) return version;
  }
  const fromDirectories = versionFromInstallDirectories();
  if (fromDirectories) return fromDirectories;
  throw new Error(
    "Could not detect the installed Microsoft Edge WebView2 version. " +
      "Install the WebView2 Evergreen Runtime and try again.",
  );
}

async function downloadDriver(version: string, cacheDir: string, driverPath: string): Promise<void> {
  const url = `${MSEDGEDRIVER_BASE_URL}/${version}/edgedriver_win64.zip`;
  console.log(`Downloading msedgedriver ${version} from ${url}`);
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`Failed to download msedgedriver ${version} from ${url}: HTTP ${response.status} ${response.statusText}`);
  }

  mkdirSync(cacheDir, { recursive: true });
  const zipPath = path.join(cacheDir, `edgedriver_win64-${version}-${process.pid}.zip`);
  const extractDir = path.join(cacheDir, `extract-${process.pid}`);
  mkdirSync(extractDir, { recursive: true });
  try {
    await writeFile(zipPath, Buffer.from(await response.arrayBuffer()));
    execFileSync("tar.exe", ["-xf", zipPath, "-C", extractDir], {
      stdio: "inherit",
      windowsHide: true,
    });
    const extractedDriver = path.join(extractDir, "msedgedriver.exe");
    if (!existsSync(extractedDriver)) {
      throw new Error(`The downloaded archive for msedgedriver ${version} did not contain msedgedriver.exe.`);
    }
    renameSync(extractedDriver, driverPath);
  } finally {
    rmSync(zipPath, { force: true });
    rmSync(extractDir, { recursive: true, force: true });
  }
}

export async function ensureMsEdgeDriver(): Promise<string> {
  if (process.platform !== "win32") {
    throw new Error("The Colmena e2e suite uses tauri-driver with Microsoft Edge WebDriver and runs on Windows only.");
  }

  const version = getWebView2Version();
  const cacheBase = process.env["LOCALAPPDATA"] ?? path.join(homedir(), "AppData", "Local");
  const cacheDir = path.join(cacheBase, "colmena-e2e", "msedgedriver", version);
  const driverPath = path.join(cacheDir, "msedgedriver.exe");
  if (existsSync(driverPath)) return driverPath;

  try {
    await downloadDriver(version, cacheDir, driverPath);
  } catch (error) {
    rmSync(cacheDir, { recursive: true, force: true });
    throw error;
  }
  return driverPath;
}
