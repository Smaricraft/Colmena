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

  beforeAll(() => {
    eslint = new ESLint({ overrideConfigFile: configPath });
  }, 30_000);

  async function lintSnippet(code: string, filePath: string) {
    const results = await eslint.lintText(code, { filePath });
    return results[0]?.messages.filter((m) => m.severity === 2) ?? [];
  }

  it("rejects dangerouslySetInnerHTML", async () => {
    const errors = await lintSnippet(
      `export function Bad() { return <div dangerouslySetInnerHTML={{ __html: "x" }} />; }`,
      "snippet.tsx",
    );
    expect(errors.some((e) => e.ruleId === "react/no-danger")).toBe(true);
  });

  it("rejects innerHTML", async () => {
    const errors = await lintSnippet(
      `export function Bad(el: HTMLElement) { el.innerHTML = "x"; }`,
      "snippet.ts",
    );
    expect(errors.some((e) => e.ruleId === "no-restricted-properties")).toBe(
      true,
    );
  });

  it("rejects outerHTML", async () => {
    const errors = await lintSnippet(
      `export function Bad(el: HTMLElement) { return el.outerHTML; }`,
      "snippet.ts",
    );
    expect(errors.some((e) => e.ruleId === "no-restricted-properties")).toBe(
      true,
    );
  });
});