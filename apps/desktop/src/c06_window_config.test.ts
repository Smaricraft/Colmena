import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

// C-06: tauri.conf.json and index.html set title "Colmena" and minimum size 1024×640.
describe("c06_window_config", () => {
  it("sets the window title and minimum size", () => {
    const config = JSON.parse(
      readFileSync(path.join(ROOT, "src-tauri/tauri.conf.json"), "utf8"),
    ) as {
      app: { windows: Array<{ title: string; minWidth: number; minHeight: number }> };
    };

    const mainWindow = config.app.windows[0];
    expect(mainWindow.title).toBe("Colmena");
    expect(mainWindow.minWidth).toBe(1024);
    expect(mainWindow.minHeight).toBe(640);

    const html = readFileSync(path.join(ROOT, "index.html"), "utf8");
    expect(html).toMatch(/<title>\s*Colmena\s*<\/title>/);
  });
});