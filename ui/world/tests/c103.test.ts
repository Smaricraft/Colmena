import { ESLint } from "eslint";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import * as world from "../src/index.ts";

const configPath = path.join(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
  "eslint.config.js",
);

describe("c103_package_exports", () => {
  const required = [
    "layoutBuilding",
    "envelopeFlights",
    "useSeenMessages",
    "makeSampleWorld",
    "hasWebGL",
    "usePrefersReducedMotion",
    "WorldView",
    "WorldScene",
    "Character",
    "Envelope",
    "AgentList",
    "WorldCard",
    "activityLabel",
    "agentKindLabel",
  ] as const;

  it("exports every public name of the package", () => {
    for (const name of required) {
      expect(world).toHaveProperty(name);
    }
  });
});

describe("c103_lint_rejects_raw_html", () => {
  let eslint: ESLint;

  // ESLint's first lintText loads typescript-eslint and can exceed Vitest's
  // default 5 s timeout on a cold or loaded Windows machine. Warm the shared
  // instance here; 30 s is a safety margin for that cold start, not a product change.
  const lintTimeoutMs = 30_000;

  beforeAll(async () => {
    eslint = new ESLint({
      overrideConfigFile: configPath,
      cwd: path.dirname(configPath),
    });
    await eslint.lintText("export {};\n", { filePath: "warmup.ts" });
  }, lintTimeoutMs);

  async function lintSnippet(code: string, filePath: string) {
    const results = await eslint.lintText(code, { filePath });
    return results[0]?.messages.filter((m) => m.severity === 2) ?? [];
  }

  it(
    "rejects dangerouslySetInnerHTML",
    async () => {
      const errors = await lintSnippet(
        `export function Bad() { return <div dangerouslySetInnerHTML={{ __html: "x" }} />; }`,
        "snippet.tsx",
      );
      expect(errors.some((e) => e.ruleId === "react/no-danger")).toBe(true);
    },
    lintTimeoutMs,
  );

  it(
    "rejects innerHTML",
    async () => {
      const errors = await lintSnippet(
        `export function Bad(el: HTMLElement) { el.innerHTML = "x"; }`,
        "snippet.ts",
      );
      expect(errors.some((e) => e.ruleId === "no-restricted-properties")).toBe(
        true,
      );
    },
    lintTimeoutMs,
  );

  it(
    "rejects outerHTML",
    async () => {
      const errors = await lintSnippet(
        `export function Bad(el: HTMLElement) { return el.outerHTML; }`,
        "snippet.ts",
      );
      expect(errors.some((e) => e.ruleId === "no-restricted-properties")).toBe(
        true,
      );
    },
    lintTimeoutMs,
  );
});
